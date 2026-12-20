using System.Text;
using System.Text.Json;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;

internal static class Projector
{
    public static async Task<Projection> Expand(string source, WorkspaceSettings settings, string executable, string scratch, CancellationToken token)
    {
        string file = Path.Combine(scratch, $"{Guid.NewGuid():N}.cs");
        byte[] bytes = Encoding.UTF8.GetBytes(source);
        try
        {
            await File.WriteAllBytesAsync(file, bytes, token);
            string observation = await Commands.Output(executable, scratch, ["project-tokens", settings.Manifest, file], token, allowRejection: true);
            using var tree = JsonDocument.Parse(observation);
            var result = tree.RootElement;
            if (!result.GetProperty("ok").GetBoolean())
            {
                // Plain C# still belongs to the compiler when the composed
                // syntax-only parser has incomplete coverage of its syntax.
                if (!CSharpSyntaxTree.ParseText(source, new CSharpParseOptions(LanguageVersion.Preview))
                        .GetDiagnostics(token).Any(diagnostic => diagnostic.Severity == DiagnosticSeverity.Error))
                    return new Projection(source);
                throw new InvalidDataException($"{result.GetProperty("error")} at bytes {result.GetProperty("span")}");
            }
            return new Projection(bytes, result);
        }
        finally
        {
            File.Delete(file);
        }
    }
}
