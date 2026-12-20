using System.Text.Json;

internal sealed class WorkspaceSettings
{
    public required string Manifest { get; set; }
    public required string Project { get; set; }
    public static WorkspaceSettings Read(string path)
    {
        string directory = Path.GetDirectoryName(Path.GetFullPath(path))!;
        var settings = JsonSerializer.Deserialize<WorkspaceSettings>(File.ReadAllText(path), new JsonSerializerOptions(JsonSerializerDefaults.Web))
            ?? throw new InvalidDataException($"{path} does not contain a workspace configuration");
        settings.Manifest = Path.GetFullPath(settings.Manifest, directory);
        settings.Project = Path.GetFullPath(settings.Project, directory);
        return settings;
    }
}
