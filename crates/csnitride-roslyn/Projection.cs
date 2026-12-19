using System.Text;
using System.Text.Json;
using Microsoft.CodeAnalysis.Text;

internal sealed class Projection
{
    private readonly List<Segment> segments = [];
    private readonly List<TextSpan> rewritten = [];
    private readonly record struct Segment(TextSpan Source, TextSpan Projected, bool Copied);

    public string Text { get; }
    public bool HasEdits => rewritten.Count != 0;

    public bool IsRewritten(int position, bool includeEnd) =>
        rewritten.Any(span => span.Contains(position)) &&
        !segments.Any(segment => segment.Copied &&
            (segment.Source.Contains(position) || includeEnd && segment.Source.End == position));

    public int ToProjected(int source) =>
        FindSource(source) is { } segment
            ? segment.Projected.Start + source - segment.Source.Start
            : HasEdits ? Text.Length : source;

    public TextSpan ToSource(TextSpan projected)
    {
        if (!HasEdits)
            return projected;
        if (TryMapCopied(projected, out var source))
            return source;
        // A result on generated syntax is anchored to the rewritten construct.
        var generated = segments.Find(segment => segment.Projected.Contains(projected.Start));
        return new TextSpan(generated.Source.Start, 0);
    }

    public bool TryMapCopied(TextSpan projected, out TextSpan source)
    {
        if (!HasEdits)
        {
            source = projected;
            return true;
        }
        foreach (var segment in segments)
        {
            if (segment.Copied && segment.Projected.Contains(projected))
            {
                source = new TextSpan(segment.Source.Start + projected.Start - segment.Projected.Start, projected.Length);
                return true;
            }
        }
        source = default;
        return false;
    }

    public Projection(string text) => Text = text;

    public Projection(byte[] source, JsonElement observation)
    {
        string original = Encoding.UTF8.GetString(source);
        if (!observation.TryGetProperty("nodes", out var nodes) || nodes.GetArrayLength() == 0)
        {
            Text = original;
            return;
        }

        // Decode each source boundary once. Holes can appear more than once
        // or in a different order in the projected document.
        var boundaries = new SortedSet<int> { 0, source.Length };
        foreach (var node in nodes.EnumerateArray())
        {
            AddBoundaries(node.GetProperty("span"));
            if (node.TryGetProperty("parts", out var parts))
                foreach (var part in parts.EnumerateArray())
                    if (part.TryGetProperty("span", out var span))
                        AddBoundaries(span);
        }
        var offsets = new Dictionary<int, int>(boundaries.Count);
        int previous = 0;
        int utf16 = 0;
        foreach (int boundary in boundaries)
        {
            utf16 += Encoding.UTF8.GetCharCount(source.AsSpan(previous, boundary - previous));
            offsets.Add(boundary, utf16);
            previous = boundary;
        }

        var output = new StringBuilder(original.Length);
        int end = 0;
        foreach (var node in nodes.EnumerateArray())
        {
            var replaced = ReadSpan(node.GetProperty("span"));
            Copy(TextSpan.FromBounds(end, replaced.Start));
            rewritten.Add(replaced);
            if (node.TryGetProperty("parts", out var parts))
            {
                foreach (var part in parts.EnumerateArray())
                {
                    if (part.TryGetProperty("span", out var span))
                        Copy(ReadSpan(span));
                    else
                        Generate(replaced, part.GetProperty("text").GetString()!);
                }
            }
            else
                Generate(replaced, node.GetProperty("replacement").GetString()!);
            end = replaced.End;
        }
        Copy(TextSpan.FromBounds(end, original.Length));
        Text = output.ToString();

        void AddBoundaries(JsonElement span)
        {
            boundaries.Add(span[0].GetInt32());
            boundaries.Add(span[1].GetInt32());
        }

        TextSpan ReadSpan(JsonElement span) => TextSpan.FromBounds(
            offsets[span[0].GetInt32()], offsets[span[1].GetInt32()]);

        void Copy(TextSpan span)
        {
            segments.Add(new(span, new TextSpan(output.Length, span.Length), Copied: true));
            output.Append(original, span.Start, span.Length);
        }

        void Generate(TextSpan replaced, string text)
        {
            segments.Add(new(replaced, new TextSpan(output.Length, text.Length), Copied: false));
            output.Append(text);
        }
    }

    private Segment? FindSource(int source)
    {
        Segment? atEnd = null;
        foreach (var segment in segments)
        {
            if (!segment.Copied)
                continue;
            if (segment.Source.Contains(source))
                return segment;
            if (segment.Source.End == source)
                atEnd ??= segment;
        }
        return atEnd;
    }
}
