internal static class TaskStatus
{
    internal static string Describe(string task)
    {
        unless (task.Length == 0)
        {
            return "There is still work to do.";
        }

        return "There is no work to do.";
    }
}
