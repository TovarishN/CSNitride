class C { string F(int x) => $$"""
    {"x": {{x}}, "y": {{$"""{x:X}"""}}}
    """ + """a "" b"""; }
