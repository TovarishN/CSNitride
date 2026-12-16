class C { int F(object o) { int? q = null; q ??= 1; return o switch { int i when i > 1 => i, _ => 0 }; } }
