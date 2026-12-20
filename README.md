# CSNitride

C# for [Nitride](https://github.com/TovarishN/Nitride): a parser, a language
server, and editor extensions for VS Code and Zed.

- The grammars come from [CSNitrogen](https://github.com/TovarishN/CSNitrogen),
  copied byte for byte into `languages/csharp` with their commit and hashes in
  `provenance.json`. Change a grammar there, then run
  `python3 scripts/vendor_csharp.py --source ../CSNitrogen`.
- The functions the grammars name (finding a lambda's arrow, a raw string's end,
  `#if` sections) are Rust, in `crates/csnitride-natives`.
- The engine is Nitride, pinned to one commit in `Cargo.toml`.

## Use

```sh
cargo build --release
target/release/csnitride parse 14 File.cs
target/release/csnitride recover CSharp7_3 File.cs
target/release/csnitride lsp
```

`parse` and `recover` print one JSON observation per file. The first argument is
a C# version (`1` to `15`, `7.1` to `7.3`, `CSharp1Safe`, `CSharp3NoQueries`) or
a `.nproj` whose grammars name the C# functions. Exit code 1 means a file was
rejected, 2 that nothing could run.

`csnitride prepare CSharp5 [--output file.json]` writes the prepared grammar, as
`nitride prepare` does; CSNitrogen's `eng/nitride-parity` takes either program.

The server reads `.cs` files as C# 14. The `languageVersion` initialization
option chooses another version (`CSharp7_3`, `7.3`), and `.csharp8` or similar suffixes always select
theirs. It serves diagnostics, highlighting, outline, folding and selection.
Workspaces that declare C# syntax extensions in `csnitride.json` can use Roslyn
for hover, completion, and definition navigation. See the
[extension guide](docs/extensions.md#extended-c-with-roslyn) for configuration
and the `csnitride build` entry point. The [Unless example](CSNitrideExamples)
demonstrates a composed C# 15 grammar and an inline rewrite.

To edit CSNitrogen's grammars with Nitride's extension, set
`nitride.server.path` to the `csnitride` program: plain `nitride` does not have
the C# functions.

## Editor extensions

`python3 scripts/build_extensions.py` builds the VS Code and Zed extensions. See
[docs/extensions.md](docs/extensions.md) for installing and settings.

## Work on it with a Nitride checkout

Cargo can take Nitride from a folder in place of the pinned commit. Create
`.cargo/config.toml`, which Git ignores, with all of these lines, even if you
change one crate:

```toml
[patch."https://github.com/TovarishN/Nitride"]
nitride = { path = "../Nitride/crates/nitride" }
nitride-cli = { path = "../Nitride/crates/nitride-cli" }
nitride-codegen = { path = "../Nitride/crates/nitride-codegen" }
nitride-core = { path = "../Nitride/crates/nitride-core" }
nitride-extension = { path = "../Nitride/crates/nitride-extension" }
nitride-lsp = { path = "../Nitride/crates/nitride-lsp" }
nitride-prepare = { path = "../Nitride/crates/nitride-prepare" }
```

## Check it

```sh
cargo test --workspace
python3 scripts/vendor_csharp.py --check
python3 scripts/compare_baseline.py check --program target/release/csnitride --csnitrogen ../CSNitrogen
```

The last command compares the trees of every version with those Nitride built
before this parser left it.

`python3 scripts/pgo.py` builds the optimized program the extensions ship.

More comparisons, each described in its script: `compare_parser_builds.py` and
`compare_parser_edits.py` time two builds, `recovery_quality.py` compares
recovery with Roslyn's, and `csharp4_reference.py` compares trees with live
Nitrogen (its tool needs a checkout: `dotnet build tools/CSNitride.Reference
-p:NitrogenRoot=PATH`).

`languages/csharp4` is an older snapshot of the C# 4 grammar that benchmarks and
reference trees pin. Its corpus is from Mono and keeps its own licences.
