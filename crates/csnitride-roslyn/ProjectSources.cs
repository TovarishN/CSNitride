internal sealed class ProjectSources(string directory)
{
    public bool Contains(string path)
    {
        if (!Path.GetExtension(path).Equals(".cs", StringComparison.OrdinalIgnoreCase))
            return false;
        string relative = Path.GetRelativePath(directory, path);
        var segments = relative.Split(Path.DirectorySeparatorChar);
        return !Path.IsPathRooted(relative) &&
            !segments.SkipLast(1).Any(part => part.StartsWith('.') || part is "bin" or "obj");
    }

    public IEnumerable<string> OnDisk() => Directory.EnumerateFiles(directory, "*", new EnumerationOptions
    {
        RecurseSubdirectories = true,
        AttributesToSkip = FileAttributes.ReparsePoint,
    }).Where(Contains);
}
