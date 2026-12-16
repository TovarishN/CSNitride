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
that version. There is no type checking, completion, navigation or formatting.

## VS Code

```sh
code --install-extension dist/vscode/csnitride-darwin-arm64-0.1.0.vsix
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
