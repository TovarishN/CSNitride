# C# profiles

Every named C# profile of [CSNitrogen](https://github.com/TovarishN/CSNitrogen),
copied as Nitride projects: `CSharp1` through `CSharp15`, `CSharp7_1` through
`CSharp7_3`, `CSharp1Safe` (CSharp1 without `unsafe`) and `CSharp3NoQueries`
(CSharp3 without query expressions). Each folder holds one
`.nproj` over the shared modules in [Grammars](Grammars), in CSNitrogen's order,
from `CSharp.CompilationUnits.CompilationUnit`. The extension is the profile name
in lower case (`.csharp1` … `.csharp15`, `.csharp7_1`, `.csharp1safe`,
`.csharp3noqueries`); the server reads `.cs` as the version its settings choose.

`CSharp11` and later parse raw string literals with
[lexical blocks](https://github.com/TovarishN/Nitride/blob/main/docs/guides/lexical-blocks.md).
The grammars name functions of CSNitrogen, such as
`InterpolatedStringBoundary.FindHoleEnd`. `crates/csnitride-natives` has them in
Rust, so the grammars load unchanged, in this program only.

```sh
target/release/csnitride parse 6 file.cs
```

These are syntax-only grammars, as CSNitrogen's raw compositions are. Conditional
compilation is in `crates/csnitride-natives`. CSNitrogen's historical Unicode
policies and its source checks after parsing are not here. Coverage of
CSharp6 and later is partial, as it is in CSNitrogen.

## Provenance

[provenance.json](provenance.json) records the CSNitrogen revision, each
profile's grammar list and the SHA-256 of every grammar. Grammars come from a
committed revision, never a working tree, and keep their bytes
(`.gitattributes`). To update or check them:

```sh
python3 scripts/vendor_csharp.py --source ../CSNitrogen [--commit REV]
python3 scripts/vendor_csharp.py --check
```

Parse parity with Nitrogen's generated parser for the same revision is measured
with CSNitrogen's `eng/nitride-parity` tool.

## Ambiguous `nameof`

CSharp6 and later make `nameof(x)` tie with the invocation `nameof(x)` where both
readings parse. As in Nitrogen, the parse succeeds with an Ambiguous node whose
children are both readings, and one error diagnostic (category `ambiguity`) per
Ambiguous node. `csnitride parse` lists both readings under the enclosing node and
reports the tie in `diagnostics`; the editor shows it as an error. CSNitrogen's
C# 6 policy sanctions this tie; CSNitride applies no source policy. CSNitrogen's
parity tool shows no differences on `nameof` samples in CSharp6 through CSharp14,
and every other measured file matches Nitrogen's tree.

[languages/csharp4](../csharp4) is a separate, older CSharp4 snapshot that the
benchmarks and the Roslyn/Nitrogen reference fixtures pin. The server reads
`.csharp4` with this folder's `CSharp4`.
