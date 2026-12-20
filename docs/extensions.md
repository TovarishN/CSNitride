# The C# extensions

```sh
rustup target add wasm32-wasip2
rustup component add llvm-tools
python3 scripts/build_extensions.py
```

This builds both extensions for your machine and prints their paths. It also
needs npm. `--no-pgo` skips the training: quicker to build, slower to parse.

Both give syntax errors, outline, folding and selection for `.cs` files, read as
C# 14. Files named `.csharp1` to `.csharp15`, `.csharp7_1` and so on always use
that version. Syntax keyword completion and hover for documented grammar rules
are available. Workspaces with a Nitride manifest and a C# project can also
use Roslyn for C# hover, completion, and Go to Definition in files that use
custom syntax.

## Extended C# with Roslyn

Open the folder containing `nitride.nproj` and one `.csproj`. CSNitride finds
the project in that folder or its subfolders, skipping hidden folders and
`bin`, `obj`, `target`, `dist`, and `node_modules`.

When discovery is ambiguous, or when using a different manifest filename,
put a `csnitride.json` in the workspace root to select both paths explicitly.
CSNitride resolves relative paths against that file's directory.

```json
{
  "manifest": "nitride.nproj",
  "project": "Unless/Unless.csproj"
}
```

Use Nitride's `rewrites <[ ... ]>` clause on a grammar alternative to give its
C# expansion. The quote can splice labeled syntax fields into the generated C#.

```ngr
token UnlessKeyword = "unless";

extend syntax CSharp.Statements.EmbeddedStatement
{
  | UnlessStatement = UnlessKeyword "("
    Condition:CSharp.Expressions.Expression ")" Body:CSharp.Statements.Block
    rewrites <[ if (!($Condition)) $Body ]>
}
```

Nitride parses the quote in the category being extended. CSNitride maps
Roslyn's results in `$Condition` and `$Body` back to the original `.cs` buffer,
including unsaved edits. Syntax diagnostics and navigation on extension
tokens come from CSNitride.

With the Nitride grammar language installed, the CSNitride server also receives
open `.ngr` and `.nproj` buffers. Valid edits to the grammar or the rewrite
quote refresh open C# files and their Roslyn projections before you save. While a grammar edit is incomplete,
the editor can keep using the last valid grammar. A command-line build reads the
saved grammar.

Install the .NET 11 SDK for Roslyn features and `csnitride build`. CSNitride
loads Roslyn from the SDK's `dotnet-format` tools. The packages include the
CSNitride host, which can also be published beside a local native build:

```sh
cargo build --release
dotnet publish crates/csnitride-roslyn/CSNitride.Roslyn.csproj -c Release -o target/release/roslyn
```

Run `csnitride build` from the workspace or one of its subfolders. CSNitride
supplies its MSBuild target for that invocation and leaves the `.csproj` standard.
Additional `dotnet build` options, such as `-c Release`, pass through.

## VS Code

```sh
code --install-extension dist/vscode/csnitride-darwin-arm64-0.1.1.vsix
```

The server is inside. `csnitride.languageVersion` selects another version for
`.cs`, such as `CSharp7_3`, and takes effect at once. `csnitride.server.path`
starts your own build.

With Microsoft's C# extension also on, some errors and outline entries appear
twice. Turn either one off, for the workspace if you like, in the Extensions
view. With only this one, VS Code still colours the files.

## Zed

Run `zed: install dev extension` and choose `dist/zed`. Zed compiles the
extension itself, so it needs Rust from rustup. The server is not inside: put
`csnitride` on PATH (`cargo install --path crates/csnitride`), or name it in
Zed's settings:

```json
{
  "lsp": {
    "csnitride": {
      "binary": { "path": "/path/to/CSNitride/target/pgo/release/csnitride" },
      "initialization_options": { "languageVersion": "CSharp14" }
    }
  }
}
```

With Zed's C# extension also on, its `CSharp` language keeps `.cs` files and this
server runs there beside its own. To keep only this one:

```json
{ "languages": { "CSharp": { "language_servers": ["csnitride", "!roslyn", "!omnisharp", "!csharp-ls"] } } }
```

With Zed's C# extension off, the files are called `C# (Nitride)`.

## Change them

`editors/extension.json` describes both extensions; Nitride's
[generator](https://github.com/TovarishN/Nitride/blob/main/docs/guides/extensions.md)
writes them. `editors/queries` holds Zed's colours and outline.

### Develop with the latest local server

On macOS or Linux, point Zed at the development launcher in your CSNitride
checkout. Use an absolute path in your Zed user settings.

```json
{
  "lsp": {
    "csnitride": {
      "binary": { "path": "/path/to/CSNitride/scripts/dev-server.sh" }
    }
  }
}
```

The launcher builds the checkout and publishes its Roslyn host before each
server start. Run `editor: restart language server` in Zed after changing or pulling
server code. The running session has its own copy of both artifacts.

Run `./scripts/dev-server.sh status` from the CSNitride checkout to compare
each session launched by this script against a fresh build. The report shows its
PID and working directory and marks it current or stale. It also reports when
there are no running sessions started by this launcher. The command checks
your working checkout through Cargo and .NET. Update the checkout separately
if you want changes from GitHub.

VS Code can use the same launcher through `csnitride.server.path`. Use a normal
bundled server for projects that do not need a development build.
