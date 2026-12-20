using System.Collections.Concurrent;
using System.Diagnostics;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.CodeAnalysis.Text;

if (args is ["expand-build"])
    return await BuildSupport.Expand();
if (args is not [("serve" or "build") and var action, string root, string manifest,
                string project, string executable, .. var options])
{
    Console.Error.WriteLine("Usage: CSNitride.Roslyn serve|build <workspace> <manifest> <project> <csnitride> [options]");
    return 2;
}

var settings = new WorkspaceSettings(manifest, project);
executable = Path.GetFullPath(executable);
if (action == "build")
    return await BuildSupport.Run(settings, executable, options);

var sourceFiles = new ProjectSources(Path.GetDirectoryName(settings.Project)!);
string? trace = options.FirstOrDefault();
using var lifetime = new CancellationTokenSource();
using var nitride = Process.Start(new ProcessStartInfo(executable)
{
    WorkingDirectory = root,
    ArgumentList = { "syntax-lsp" },
    UseShellExecute = false,
    RedirectStandardInput = true,
    RedirectStandardOutput = true,
})!;
string scratch = Directory.CreateTempSubdirectory("csnitride-lsp-").FullName;

var editor = new Rpc(Console.OpenStandardInput(), Console.OpenStandardOutput());
var backend = new Rpc(nitride.StandardOutput.BaseStream, nitride.StandardInput.BaseStream);
var open = new Dictionary<string, Snapshot>();
var closedSources = new ConcurrentDictionary<string, Snapshot>();
var projections = new ConcurrentDictionary<string, TaskCompletionSource<JsonElement>>();
const string projectionRequestPrefix = "csnitride-projection:";
long diskGrammarVersion = 0;
long appliedDiskGrammarVersion = 0;
var revision = new CancellationTokenSource();
var requests = new Dictionary<string, CancellationTokenSource>();
var tasks = new List<Task>();
var workspace = new Lazy<Task<RoslynSupport>>(() => RoslynSupport.Load(settings.Project, lifetime.Token));
var traceLock = new object();
var pump = Task.Run(() =>
{
    while (backend.Read() is { } message)
    {
        if (message.TryGetProperty("id", out var id) && id.ValueKind == JsonValueKind.String &&
            id.GetString() is { } key && key.StartsWith(projectionRequestPrefix, StringComparison.Ordinal))
        {
            if (projections.TryRemove(key, out var projection))
                projection.TrySetResult(message.TryGetProperty("result", out var result) ? result : default);
        }
        else
            editor.Send(message);
    }
});
using var grammarWatcher = new FileSystemWatcher(root) { IncludeSubdirectories = true };
grammarWatcher.Filters.Add("*.ngr");
grammarWatcher.Filters.Add("*.nproj");
grammarWatcher.Changed += (_, change) => DiskGrammarChanged(change.FullPath, 2);
grammarWatcher.Created += (_, change) => DiskGrammarChanged(change.FullPath, 1);
grammarWatcher.Deleted += (_, change) => DiskGrammarChanged(change.FullPath, 3);
grammarWatcher.Renamed += (_, change) =>
{
    DiskGrammarChanged(change.OldFullPath, 3);
    DiskGrammarChanged(change.FullPath, 1);
};
grammarWatcher.EnableRaisingEvents = true;

try
{
    while (editor.Read() is { } message)
    {
        string? method = message.TryGetProperty("method", out var name) ? name.GetString() : null;
        if (method == "initialize")
        {
            var initialize = JsonNode.Parse(message.GetRawText())!.AsObject();
            var parameters = initialize["params"]!.AsObject();
            if (parameters["initializationOptions"] is not JsonObject initializationOptions)
            {
                initializationOptions = new JsonObject();
                parameters["initializationOptions"] = initializationOptions;
            }
            initializationOptions["workspaceManifestUri"] = new Uri(Path.GetFullPath(settings.Manifest)).AbsoluteUri;
            backend.Send(initialize);
            continue;
        }
        if (method == "exit")
        {
            backend.Send(message);
            break;
        }
        if (method == "$/cancelRequest")
        {
            string key = message.GetProperty("params").GetProperty("id").GetRawText();
            lock (requests)
                if (requests.TryGetValue(key, out var pending))
                    pending.Cancel();
        }
        long diskVersion = Interlocked.Read(ref diskGrammarVersion);
        if (diskVersion != appliedDiskGrammarVersion)
        {
            InvalidateProjections();
            appliedDiskGrammarVersion = diskVersion;
        }
        if (method == "workspace/didChangeWatchedFiles" &&
            message.GetProperty("params").GetProperty("changes").EnumerateArray().Any(change => GrammarInput(change.GetProperty("uri").GetString())))
            InvalidateProjections();

        if (message.TryGetProperty("params", out var data) && data.ValueKind == JsonValueKind.Object &&
            data.TryGetProperty("textDocument", out var document) && document.TryGetProperty("uri", out var address) &&
            address.GetString() is { } uri && Uri.TryCreate(uri, UriKind.Absolute, out var documentUri) && documentUri.IsFile)
        {
            if (method is "textDocument/didOpen" or "textDocument/didChange" or "textDocument/didClose" && GrammarInput(uri))
                InvalidateProjections();
            string path = documentUri.LocalPath;
            if (!sourceFiles.Contains(path))
            {
                backend.Send(message);
                continue;
            }
            if (method == "textDocument/didOpen")
                SetSnapshot(path, SourceText.From(document.GetProperty("text").GetString()!, Encoding.UTF8));
            else if (method == "textDocument/didChange" && open.TryGetValue(path, out var previous))
                SetSnapshot(path, ApplyChanges(previous.Text, data.GetProperty("contentChanges")));
            else if (method == "textDocument/didClose" && open.Remove(path, out var closed))
            {
                InvalidateRequests();
                closed.Cancel();
            }
            else if (method is "textDocument/hover" or "textDocument/completion" or "textDocument/definition" &&
                message.TryGetProperty("id", out var id) && open.ContainsKey(path))
            {
                tasks.RemoveAll(task => task.IsCompleted);
                tasks.Add(Answer(message, id, method, path, new Dictionary<string, Snapshot>(open), data.GetProperty("position"), revision.Token));
                continue;
            }
        }
        backend.Send(message);
    }
}
finally
{
    grammarWatcher.EnableRaisingEvents = false;
    lifetime.Cancel();
    revision.Dispose();
    foreach (var snapshot in open.Values)
        snapshot.Cancel();
    await Task.WhenAll(tasks);
    if (!nitride.HasExited && !nitride.WaitForExit(1000))
        nitride.Kill(entireProcessTree: true);
    await pump;
    // Definition targets can be opened as editor tabs after a response. Keep
    // metadata views with other per-workspace build artifacts instead of here.
    Directory.Delete(scratch, recursive: true);
}
return 0;

void InvalidateRequests()
{
    revision.Cancel();
    revision.Dispose();
    revision = new CancellationTokenSource();
}

void InvalidateProjections()
{
    InvalidateRequests();
    closedSources.Clear();
    foreach (string path in open.Keys.ToArray())
    {
        var old = open[path];
        old.Cancel();
        open[path] = MakeSnapshot(path, old.Text);
    }
}

static bool GrammarInput(string? uri) => Uri.TryCreate(uri, UriKind.Absolute, out var address) && address.IsFile &&
    Path.GetExtension(address.LocalPath) is ".ngr" or ".nproj" or ".nbind" or ".ncatalog";

void DiskGrammarChanged(string path, int type)
{
    string uri = new Uri(path).AbsoluteUri;
    if (!GrammarInput(uri) || lifetime.IsCancellationRequested)
        return;
    try
    {
        backend.Send(new { jsonrpc = "2.0", method = "workspace/didChangeWatchedFiles", @params = new { changes = new[] { new { uri, type } } } });
        Interlocked.Increment(ref diskGrammarVersion);
    }
    catch (IOException)
    {
        // The native server may be closing while an event is delivered.
    }
}

void SetSnapshot(string path, SourceText text)
{
    InvalidateRequests();
    if (open.TryGetValue(path, out var previous))
        previous.Cancel();
    open[path] = MakeSnapshot(path, text);
}

Snapshot MakeSnapshot(string path, SourceText text, CancellationToken? lifetime = null) =>
    new(text, (contents, token) => Recover(path, contents, token), lifetime);

async Task<Projection> Recover(string path, SourceText text, CancellationToken token)
{
    string source = text.ToString();
    string id = projectionRequestPrefix + Guid.NewGuid().ToString("N");
    var pending = new TaskCompletionSource<JsonElement>(TaskCreationOptions.RunContinuationsAsynchronously);
    projections[id] = pending;
    try
    {
        backend.Send(new { jsonrpc = "2.0", id, method = "nitride/syntaxTokens", @params = new
        {
            textDocument = new { uri = new Uri(path).AbsoluteUri },
            text = source,
        } });
        var observation = await pending.Task.WaitAsync(token);
        if (observation.ValueKind == JsonValueKind.Object)
            return new Projection(Encoding.UTF8.GetBytes(source), observation);
        throw new InvalidDataException($"Nitride could not project {path}");
    }
    finally
    {
        projections.TryRemove(id, out _);
    }
}

async Task<ProjectedSource[]> ProjectFiles(Dictionary<string, Snapshot> snapshots, CancellationToken token)
{
    foreach (string path in sourceFiles.OnDisk())
    {
        if (snapshots.ContainsKey(path))
            continue;
        try
        {
            var text = SourceText.From(await File.ReadAllTextAsync(path, token), Encoding.UTF8);
            snapshots[path] = closedSources.AddOrUpdate(path,
                _ => MakeSnapshot(path, text, lifetime.Token),
                (_, old) => old.Text.ContentEquals(text) ? old : MakeSnapshot(path, text, lifetime.Token));
        }
        catch (IOException error) when (error is FileNotFoundException or DirectoryNotFoundException)
        {
            // The file was removed after enumeration.
        }
    }
    token.ThrowIfCancellationRequested();
    return await Task.WhenAll(snapshots.Select(async pair =>
        new ProjectedSource(pair.Key, pair.Value.Text, await pair.Value.Projection)));
}

async Task Answer(JsonElement message, JsonElement id, string method, string path, Dictionary<string, Snapshot> snapshots, JsonElement position, CancellationToken revisionToken)
{
    string key = id.GetRawText();
    using var cancellation = CancellationTokenSource.CreateLinkedTokenSource(lifetime.Token, revisionToken);
    lock (requests)
        requests[key] = cancellation;
    var token = cancellation.Token;
    try
    {
        var snapshot = snapshots[path];
        int offset = RoslynSupport.Offset(snapshot.Text, position);
        var projection = await snapshot.Projection;
        token.ThrowIfCancellationRequested();
        if (projection.IsRewritten(offset, includeEnd: method == "textDocument/completion"))
        {
            Log(method, "CSNitride");
            backend.Send(message);
            return;
        }

        var support = await workspace.Value.WaitAsync(token);
        var sources = await ProjectFiles(snapshots, token);
        token.ThrowIfCancellationRequested();
        object? result = await support.Answer(method, path, sources, offset, token);
        token.ThrowIfCancellationRequested();
        if (result is null)
        {
            Log(method, "CSNitride fallback");
            backend.Send(message);
        }
        else
        {
            Log(method, "Roslyn");
            editor.Send(new { jsonrpc = "2.0", id, result });
        }
    }
    catch (OperationCanceledException)
    {
        editor.Send(new { jsonrpc = "2.0", id, error = new { code = -32800, message = "Request cancelled" } });
    }
    catch (Exception error)
    {
        Console.Error.WriteLine($"Roslyn bridge {method}: {error}");
        backend.Send(message);
    }
    finally
    {
        lock (requests)
            requests.Remove(key);
    }
}

void Log(string method, string provider)
{
    if (trace is not null)
        lock (traceLock)
            File.AppendAllText(trace, $"{method} {provider}\n");
}

static SourceText ApplyChanges(SourceText text, JsonElement changes)
{
    foreach (var change in changes.EnumerateArray())
    {
        string newText = change.GetProperty("text").GetString()!;
        if (change.TryGetProperty("range", out var range))
        {
            int start = RoslynSupport.Offset(text, range.GetProperty("start"));
            int end = RoslynSupport.Offset(text, range.GetProperty("end"));
            text = text.WithChanges(new TextChange(TextSpan.FromBounds(start, end), newText));
        }
        else
            text = SourceText.From(newText, Encoding.UTF8);
    }
    return text;
}

internal sealed class Snapshot
{
    private readonly CancellationTokenSource? cancellation;
    private readonly Lazy<Task<Projection>> projection;
    public SourceText Text { get; }
    public Task<Projection> Projection => projection.Value;

    public Snapshot(SourceText text, Func<SourceText, CancellationToken, Task<Projection>> project, CancellationToken? lifetime = null)
    {
        Text = text;
        cancellation = lifetime is null ? new CancellationTokenSource() : null;
        var token = lifetime ?? cancellation!.Token;
        projection = new Lazy<Task<Projection>>(() => project(text, token));
    }
    public void Cancel()
    {
        cancellation?.Cancel();
        cancellation?.Dispose();
    }
}

internal sealed record ProjectedSource(string Path, SourceText Text, Projection Projection);
