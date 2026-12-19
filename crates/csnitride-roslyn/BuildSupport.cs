using System.Diagnostics;

internal static class BuildSupport
{
    public static async Task<int> Run(string configuration, string executable, string[] arguments)
    {
        configuration = Path.GetFullPath(configuration);
        var settings = WorkspaceSettings.Read(configuration);
        var info = new ProcessStartInfo("dotnet") { UseShellExecute = false };
        info.Environment["CSNitrideProject"] = settings.Project;
        info.Environment["CSNitrideConfiguration"] = configuration;
        info.Environment["CSNitrideExecutable"] = Path.GetFullPath(executable);
        info.Environment["CSNitrideRoslynHost"] = typeof(BuildSupport).Assembly.Location;
        info.Environment["CSNitridePreviousTargets"] = Environment.GetEnvironmentVariable("CustomAfterMicrosoftCommonTargets") ?? "";
        info.ArgumentList.Add("build");
        info.ArgumentList.Add(settings.Project);
        info.ArgumentList.Add($"-p:CustomAfterMicrosoftCommonTargets={Path.Combine(AppContext.BaseDirectory, "CSNitride.targets")}");
        foreach (string argument in arguments)
            info.ArgumentList.Add(argument);
        using var build = Process.Start(info)!;
        await build.WaitForExitAsync();
        return build.ExitCode;
    }

    public static async Task<int> Expand()
    {
        var settings = WorkspaceSettings.Read(Variable("CSNitrideConfiguration"));
        string executable = Variable("CSNitrideExecutable");
        string intermediate = Variable("CSNitrideIntermediate");
        string projectDirectory = Path.GetDirectoryName(settings.Project)!;
        var sources = new ProjectSources(projectDirectory);
        var originals = new List<string>();
        var generated = new List<string>();
        foreach (string source in File.ReadLines(Path.Combine(intermediate, "inputs.txt")).Where(sources.Contains))
        {
            try
            {
                string text = await File.ReadAllTextAsync(source);
                var projection = await Projector.Expand(text, settings, executable, intermediate, CancellationToken.None);
                if (!projection.HasEdits)
                    continue;

                string relative = Path.GetRelativePath(projectDirectory, source);
                string output = Path.Combine(intermediate, "sources", Path.ChangeExtension(relative, ".g.cs"));
                Directory.CreateDirectory(Path.GetDirectoryName(output)!);
                await File.WriteAllTextAsync(output, projection.Text);
                originals.Add(source);
                generated.Add(output);
            }
            catch (Exception error) when (error is IOException or InvalidDataException or InvalidOperationException or System.Text.Json.JsonException)
            {
                Console.Error.WriteLine($"{source}: {error.Message}");
                return 1;
            }
        }
        await File.WriteAllLinesAsync(Path.Combine(intermediate, "originals.txt"), originals);
        await File.WriteAllLinesAsync(Path.Combine(intermediate, "generated.txt"), generated);
        return 0;
    }

    private static string Variable(string name) => Environment.GetEnvironmentVariable(name)
        ?? throw new InvalidOperationException($"Missing MSBuild environment variable {name}");
}
