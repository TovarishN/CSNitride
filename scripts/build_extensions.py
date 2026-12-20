#!/usr/bin/env python3
"""Build the C# extensions for VS Code and Zed, for this machine.

    python3 scripts/build_extensions.py [--no-pgo] [--out dist]

The VSIX contains the server; Zed's extension finds it on PATH or in the
settings (docs/extensions.md). Without --no-pgo the server is trained on C#
first, which takes a few minutes and makes it about a third faster. Needs npm,
and Rust from rustup with the wasm32-wasip2 target and, for training,
llvm-tools. The last two lines printed are the VSIX and the Zed folder.
"""
import argparse
import json
import os
from pathlib import Path
import platform as machine
import shutil
import subprocess
import sys
import tomllib

from pgo import PROGRAM, optimize

ROOT = Path(__file__).resolve().parents[1]
DESCRIPTION = ROOT / 'editors/extension.json'
ROSLYN_HOST = ROOT / 'crates/csnitride-roslyn/CSNitride.Roslyn.csproj'


def platform():
    """This machine, as VS Code names it."""
    system = {'darwin': 'darwin', 'linux': 'linux', 'win32': 'win32'}[sys.platform]
    processor = {'arm64': 'arm64', 'aarch64': 'arm64', 'x86_64': 'x64', 'amd64': 'x64'}[machine.machine().lower()]
    return f'{system}-{processor}'


def run(*command, cwd=ROOT):
    """Progress goes to stderr, so stdout holds only the results."""
    program = shutil.which(str(command[0]))
    if not program:
        raise SystemExit(f'{command[0]} is not on PATH')
    subprocess.run([program, *command[1:]], cwd=cwd, stdout=sys.stderr, check=True)


def check_version():
    cargo = tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['package']['version']
    described = json.loads(DESCRIPTION.read_text())['version']
    if cargo != described:
        raise SystemExit(f'Cargo.toml is version {cargo}, editors/extension.json {described}; make them equal')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--no-pgo', action='store_true', help='skip the training')
    parser.add_argument('--out', type=Path, default=ROOT / 'dist')
    args = parser.parse_args()
    out = args.out.resolve()
    check_version()
    if args.no_pgo:
        run('cargo', 'build', '--release', '--locked', '-p', 'csnitride')
        server = ROOT / 'target/release' / PROGRAM
    else:
        server = optimize()
    run('cargo', 'run', '--locked', '-p', 'csnitride-tools', '--bin', 'csnitride-extension', '--',
        DESCRIPTION, '--out', out, '--server', server, '--platform', platform())
    vscode, zed = out / 'vscode', out / 'zed'
    roslyn = server.parent / 'roslyn'
    bundled_host = vscode / 'server' / 'roslyn'
    for path in (roslyn, bundled_host):
        if path.exists():
            shutil.rmtree(path)
    run('dotnet', 'publish', ROSLYN_HOST, '-c', 'Release', '-o', roslyn)
    shutil.copytree(roslyn, bundled_host)
    for old in vscode.glob('*.vsix'):
        old.unlink()
    run('npm', 'ci', cwd=vscode)
    for script in ('compile', 'test', 'package'):
        run('npm', 'run', script, cwd=vscode)
    # Zed compiles the folder again when it installs it; this finds errors early.
    # From the root, so that this repository's Cargo settings do not apply.
    locked = ('--locked', '--manifest-path', zed / 'Cargo.toml')
    run('cargo', 'test', *locked, cwd=zed.anchor)
    run('cargo', 'build', '--release', *locked, '--target', 'wasm32-wasip2', cwd=zed.anchor)
    vsix, = vscode.glob('*.vsix')
    print(vsix)
    print(zed)


if __name__ == '__main__':
    main()
