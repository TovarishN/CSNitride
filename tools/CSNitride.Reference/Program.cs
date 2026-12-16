using System.Text.Json;
using CSNitride.Reference;

try
{
    object result = args switch
    {
        ["observe", var source, var prepared] => SyntaxOracle.Observe(File.ReadAllText(source), File.ReadAllText(prepared)),
        ["bench", var source, var runs] => SyntaxOracle.Bench(File.ReadAllText(source), int.Parse(runs)),
        _ => throw new ArgumentException("usage: observe <source> <prepared.json> | bench <source> <runs>"),
    };
    Console.WriteLine(JsonSerializer.Serialize(result));
}
catch (Exception error)
{
    Console.Error.WriteLine(error.Message);
    Environment.ExitCode = 1;
}
