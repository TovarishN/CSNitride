#define TRACE
#nullable enable
#region Outer
using System;
#if DEBUG && !TRACE
class Hidden { this is not C# é
#elif TRACE // chosen
class Shown { string s = "#if not a directive"; string t = @"
#endif not one either"; }
#else
class AlsoHidden { }
#endif
#endregion
class After
{
    #pragma warning disable 1591
    void F() { Func<int, int> g = (a) => a < 2 ? a : -a; (int, string) t = (1, "x"); var h = async (x, y) => { await x; }; }
    partial void G(params int[] xs); unsafe fixed int buffer[4];
    void L() { int Local(int n) => n; case1: switch (1) { case A: break; case > 2 and < 5: goto case1; } }
}
