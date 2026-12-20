# CSNitride examples

[Program.cs](Unless/Program.cs) calls [TaskStatus.cs](Unless/Tasks/TaskStatus.cs).
Both use `unless (condition) { ... }` in ordinary `.cs` files. The [workspace grammar](nitride.nproj)
extends CSNitride's existing C# 15 project with [Unless.ngr](Unless/Unless.ngr).
The inline `rewrites` clause in [Unless.ngr](Unless/Unless.ngr) expands the statement to
`if (!(condition)) { ... }` for Roslyn. CSNitride discovers the root
`nitride.nproj` and the single project, `Unless/Unless.csproj`.

From the CSNitride repository root, build the server and publish its Roslyn
host with the .NET 11 SDK.

```sh
cargo build --release
dotnet publish crates/csnitride-roslyn/CSNitride.Roslyn.csproj -c Release -o target/release/roslyn
cd CSNitrideExamples
../target/release/csnitride build
dotnet Unless/bin/Debug/net8.0/Unless.dll
```

Running the program prints `There is still work to do.` The example has a
standard `.csproj`. CSNitride supplies its MSBuild target during `csnitride build`.

Open `CSNitrideExamples` in Zed with the Nitride and CSNitride extensions. Its workspace
settings attach CSNitride to the C# and grammar buffers. Put the rebuilt
`csnitride` on PATH for Zed or set `lsp.csnitride.binary.path` to its absolute
path in your user settings. In VS Code, use the bundled server or set
`csnitride.server.path` to your local build.

Use Go to Definition on `TaskStatus.Describe(task)` in `Program.cs` to see
cross-file Roslyn navigation. In `TaskStatus.cs`, hover over `task.Length`, try
completion after an unsaved `task.`, or hover over `unless` for CSNitride's
explanation of the extension.

Keep `Program.cs` open and edit either the token spelling or the
`rewrites <[ ... ]>` quote in `Unless.ngr`. CSNitride and Roslyn use the valid unsaved grammar
for the open C# files. Closing the grammar tab and discarding the change
restores the saved grammar.
