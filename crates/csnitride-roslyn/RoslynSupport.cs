using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Completion;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.FindSymbols;
using Microsoft.CodeAnalysis.Host.Mef;
using Microsoft.CodeAnalysis.QuickInfo;
using Microsoft.CodeAnalysis.Text;

internal sealed class RoslynSupport(Project project, string metadataDirectory)
{
    private readonly object metadataLock = new();

    public static async Task<RoslynSupport> Load(string projectPath, CancellationToken token)
    {
        string root = Path.GetDirectoryName(projectPath)!;
        if (!File.Exists(Path.Combine(root, "obj/project.assets.json")))
            await Commands.Output("dotnet", root, ["restore", projectPath, "--ignore-failed-sources"], token);
        string properties = await Commands.Output("dotnet", root,
            ["msbuild", projectPath, "-nologo", "-target:ResolveReferences", "-getItem:ReferencePath", "-getProperty:LangVersion,OutputType"], token);
        using var evaluated = JsonDocument.Parse(properties);
        var items = evaluated.RootElement.GetProperty("Items");
        var options = evaluated.RootElement.GetProperty("Properties");
        LanguageVersionFacts.TryParse(options.GetProperty("LangVersion").GetString(), out var version);
        var outputKind = options.GetProperty("OutputType").GetString() == "Library" ? OutputKind.DynamicallyLinkedLibrary : OutputKind.ConsoleApplication;
        var references = items.GetProperty("ReferencePath").EnumerateArray()
            .Select(item => item.GetProperty("FullPath").GetString()!)
            .Distinct(StringComparer.Ordinal)
            .Select(path => MetadataReference.CreateFromFile(path, documentation: XmlDocumentation(path)));

        var assemblies = MefHostServices.DefaultAssemblies.Concat(new[]
        {
            Assembly.Load("Microsoft.CodeAnalysis.Features"),
            Assembly.Load("Microsoft.CodeAnalysis.CSharp.Features"),
        }).Distinct();
        var workspace = new AdhocWorkspace(MefHostServices.Create(assemblies));
        var project = workspace.AddProject(Path.GetFileNameWithoutExtension(projectPath), LanguageNames.CSharp)
            .WithParseOptions(new CSharpParseOptions(version))
            .WithCompilationOptions(new CSharpCompilationOptions(outputKind))
            .AddMetadataReferences(references);
        return new RoslynSupport(project, Path.Combine(Path.GetDirectoryName(projectPath)!, "obj/editor-metadata"));
    }

    private static DocumentationProvider? XmlDocumentation(string reference)
    {
        string path = Path.ChangeExtension(reference, ".xml");
        return File.Exists(path) ? XmlDocumentationProvider.CreateFromFile(path) : null;
    }

    public async Task<object?> Answer(string method, string path, ProjectedSource[] sources, int offset, CancellationToken token)
    {
        var current = project;
        DocumentId? active = null;
        var originals = sources.ToDictionary(source => source.Path);
        foreach (var source in sources)
        {
            var file = current.AddDocument(Path.GetFileName(source.Path),
                SourceText.From(source.Projection.Text, Encoding.UTF8), filePath: source.Path);
            current = file.Project;
            if (source.Path == path)
                active = file.Id;
        }
        var document = current.GetDocument(active!)!;
        var original = originals[path];
        int position = original.Projection.ToProjected(offset);
        return method switch
        {
            "textDocument/hover" => await Hover(document, position, original.Text, original.Projection, token),
            "textDocument/completion" => await Complete(document, position, original.Text, await document.GetTextAsync(token), original.Projection, token),
            "textDocument/definition" => await Definition(document, position, originals, token),
            _ => null,
        };
    }

    private static async Task<object?> Hover(Document document, int position, SourceText source, Projection projection, CancellationToken token)
    {
        var info = await QuickInfoService.GetService(document)!.GetQuickInfoAsync(document, position, token);
        if (info is null)
            return null;
        var sections = info.Sections.Select(section =>
        {
            string content = string.Concat(section.TaggedParts.Select(part => part.Text));
            return section.Kind == QuickInfoSectionKinds.Description ? $"```csharp\n{content}\n```" : content;
        });
        return new { contents = new { kind = "markdown", value = string.Join("\n\n", sections) }, range = Range(source, info.Span, projection) };
    }

    private static async Task<object?> Complete(Document document, int position, SourceText source, SourceText projected, Projection projection, CancellationToken token)
    {
        var service = CompletionService.GetService(document)!;
        var list = await service.GetCompletionsAsync(document, position, cancellationToken: token);
        if (list is null)
            return null;

        string filter = projected.ToString(TextSpan.FromBounds(Math.Min(list.Span.Start, position), position));
        var matches = list.ItemsList.Where(item => item.FilterText.StartsWith(filter, StringComparison.OrdinalIgnoreCase)).ToArray();
        if (matches.Length == 0)
            return null;

        var items = new List<object>();
        foreach (var item in matches.Take(100))
        {
            var change = await service.GetChangeAsync(document, item, cancellationToken: token);
            var changes = change.TextChanges;
            var primary = changes.Length == 0 ? change.TextChange : changes.FirstOrDefault(c => c.Span.IntersectsWith(list.Span));
            if (primary.NewText is null || !projection.TryMapCopied(primary.Span, out var primarySource))
                continue;
            var additional = new List<object>();
            bool allMapped = true;
            foreach (var edit in changes.Where(edit => edit != primary))
            {
                if (!projection.TryMapCopied(edit.Span, out var editSource))
                {
                    allMapped = false;
                    break;
                }
                additional.Add(new { range = Range(source, editSource, null), newText = edit.NewText });
            }
            if (!allMapped)
                continue;
            items.Add(new
            {
                label = item.DisplayTextPrefix + item.DisplayText + item.DisplayTextSuffix,
                sortText = item.SortText,
                filterText = item.FilterText,
                kind = Kind(item.Tags),
                textEdit = new { range = Range(source, primarySource, null), newText = primary.NewText },
                additionalTextEdits = additional,
            });
        }
        return items.Count == 0 ? null : new { isIncomplete = matches.Length > 100, items };
    }

    private async Task<object?> Definition(Document document, int position, Dictionary<string, ProjectedSource> originals, CancellationToken token)
    {
        var symbol = await SymbolFinder.FindSymbolAtPositionAsync(document, position, token);
        if (symbol is null)
            return null;
        var locations = new List<object>();
        foreach (var location in symbol.Locations.Where(location => location.IsInSource))
        {
            var tree = location.SourceTree!;
            originals.TryGetValue(tree.FilePath, out var original);
            locations.Add(new
            {
                uri = new Uri(tree.FilePath).AbsoluteUri,
                range = Range(original?.Text ?? await tree.GetTextAsync(token), location.SourceSpan, original?.Projection),
            });
        }
        if (locations.Count == 0 && symbol.Locations.Any(location => location.IsInMetadata))
            locations.Add(MetadataSignature(symbol, token));
        return locations.Count == 0 ? null : locations;
    }

    private object MetadataSignature(ISymbol symbol, CancellationToken token)
    {
        string signature = symbol.ToDisplayString(SymbolDisplayFormat.CSharpErrorMessageFormat);
        string assembly = symbol.ContainingAssembly?.Identity.ToString() ?? "metadata";
        string text = $"// Signature from {assembly}\n// {signature}\n";
        string id = Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(text)))[..16];
        string path = Path.Combine(metadataDirectory, $"{id}.cs");
        lock (metadataLock)
        {
            token.ThrowIfCancellationRequested();
            Directory.CreateDirectory(metadataDirectory);
            if (!File.Exists(path))
                File.WriteAllText(path, text);
        }
        var source = SourceText.From(text);
        return new { uri = new Uri(path).AbsoluteUri, range = Range(source, new TextSpan(source.Lines[1].Start + 3, signature.Length), null) };
    }

    private static int Kind(IEnumerable<string> tags)
    {
        foreach (string tag in tags)
        {
            int kind = tag switch
            {
                "Method" or "ExtensionMethod" => 2,
                "Property" => 10,
                "Field" => 5,
                "Local" or "Parameter" => 6,
                "Class" => 7,
                "Interface" => 8,
                "Namespace" => 9,
                "Keyword" => 14,
                "Enum" => 13,
                "EnumMember" => 20,
                "Struct" => 22,
                _ => 0,
            };
            if (kind != 0)
                return kind;
        }
        return 1;
    }

    public static int Offset(SourceText text, JsonElement position)
    {
        var line = text.Lines[position.GetProperty("line").GetInt32()];
        return Math.Clamp(line.Start + position.GetProperty("character").GetInt32(), line.Start, line.End);
    }

    private static object Range(SourceText text, TextSpan span, Projection? projection)
    {
        span = projection?.ToSource(span) ?? span;
        var start = text.Lines.GetLinePosition(span.Start);
        var end = text.Lines.GetLinePosition(span.End);
        return new { start = new { line = start.Line, character = start.Character }, end = new { line = end.Line, character = end.Character } };
    }
}
