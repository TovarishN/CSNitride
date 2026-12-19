using System.Diagnostics;

internal static class Commands
{
    public static async Task<string> Output(string executable, string directory, string[] arguments, CancellationToken token, bool allowRejection = false)
    {
        var info = new ProcessStartInfo(executable)
        {
            WorkingDirectory = directory,
            UseShellExecute = false,
            RedirectStandardOutput = true,
        };
        foreach (string argument in arguments)
            info.ArgumentList.Add(argument);
        using var process = Process.Start(info)!;
        try
        {
            string output = await process.StandardOutput.ReadToEndAsync(token);
            await process.WaitForExitAsync(token);
            if (process.ExitCode != 0 && !(allowRejection && process.ExitCode == 1))
                throw new InvalidOperationException($"{executable} exited with code {process.ExitCode}\n{output}");
            return output;
        }
        catch (OperationCanceledException)
        {
            if (!process.HasExited)
                process.Kill(entireProcessTree: true);
            await process.WaitForExitAsync();
            throw;
        }
    }
}
