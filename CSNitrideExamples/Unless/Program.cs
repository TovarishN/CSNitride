using System;

class Program
{
    static void Main()
    {
        search: foreach (string task in new[] { "", "Review" })
        {
            unless (task.Length == 0)
            {
                Console.WriteLine(TaskStatus.Describe(task));
                break search;
            }
        }
    }
}
