using System.Diagnostics;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.Loader;

internal static class SdkRoslyn
{
    private static readonly Lazy<string> Tools = new(FindTools);

    // Register before the entry point is compiled. No SDK assemblies are
    // copied beside the managed host.
    [ModuleInitializer]
    internal static void Register() => AssemblyLoadContext.Default.Resolving += Resolve;

    private static Assembly? Resolve(AssemblyLoadContext context, AssemblyName assembly)
    {
        if (assembly.Name is not { } name || Path.GetFileName(name) != name)
            return null;

        string path = Path.Combine(Tools.Value, name + ".dll");
        if (!string.IsNullOrEmpty(assembly.CultureName))
            path = Path.Combine(Tools.Value, assembly.CultureName, name + ".dll");
        return File.Exists(path) ? context.LoadFromAssemblyPath(path) : null;
    }

    private static string FindTools()
    {
        var start = new ProcessStartInfo(Environment.ProcessPath ?? "dotnet")
        {
            ArgumentList = { "--list-sdks" },
            RedirectStandardOutput = true,
            UseShellExecute = false,
        };
        using var dotnet = Process.Start(start)!;
        var installed = new List<(Version Version, bool Stable, string Tools)>();
        while (dotnet.StandardOutput.ReadLine() is { } line)
        {
            int pathStart = line.IndexOf(" [", StringComparison.Ordinal);
            if (pathStart < 0 || !line.EndsWith(']'))
                continue;
            string name = line[..pathStart];
            int suffix = name.IndexOf('-');
            if (!Version.TryParse(suffix < 0 ? name : name[..suffix], out var version) ||
                version.Major != 11)
                continue;
            string tools = Path.Combine(line[(pathStart + 2)..^1], name, "DotnetTools", "dotnet-format");
            if (File.Exists(Path.Combine(tools, "Microsoft.CodeAnalysis.CSharp.Features.dll")))
                installed.Add((version, suffix < 0, tools));
        }
        dotnet.WaitForExit();

        return installed.OrderByDescending(sdk => sdk.Stable)
            .ThenByDescending(sdk => sdk.Version)
            .Select(sdk => sdk.Tools)
            .FirstOrDefault() ??
            throw new InvalidOperationException("Install the .NET 11 SDK, including its dotnet-format tools, for CSNitride's Roslyn features.");
    }
}
