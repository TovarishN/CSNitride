using System.Text;
using System.Text.Json;

internal sealed class Rpc(Stream input, Stream output)
{
    private readonly BufferedStream input = new(input);
    private readonly object writeLock = new();

    public JsonElement? Read()
    {
        int length = -1;
        while (true)
        {
            var line = new StringBuilder();
            int next;
            while ((next = input.ReadByte()) != '\n' && next != -1)
                line.Append((char)next);
            if (next == -1)
                return null;
            string header = line.ToString().TrimEnd('\r');
            if (header.Length == 0)
                break;
            if (header.StartsWith("Content-Length:", StringComparison.OrdinalIgnoreCase))
                length = int.Parse(header["Content-Length:".Length..].Trim());
        }
        if (length is < 0 or > 32 * 1024 * 1024)
            throw new InvalidDataException("Invalid LSP message length");
        var body = new byte[length];
        input.ReadExactly(body);
        using var document = JsonDocument.Parse(body);
        return document.RootElement.Clone();
    }

    public void Send<T>(T message)
    {
        byte[] body = JsonSerializer.SerializeToUtf8Bytes(message);
        byte[] header = Encoding.ASCII.GetBytes($"Content-Length: {body.Length}\r\n\r\n");
        lock (writeLock)
        {
            output.Write(header);
            output.Write(body);
            output.Flush();
        }
    }
}
