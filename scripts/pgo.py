#!/usr/bin/env python3
"""Build the csnitride program with profile-guided optimization.

    python3 scripts/pgo.py [--target TRIPLE]

Trains on the C# sources in this repository: strict and recovering parses of
every version, and a language server session with edits. Needs rustup's
llvm-tools component. The optimized program's path is printed last.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
PROFILE_DIR = ROOT / 'target/pgo-raw'
PROGRAM = 'csnitride.exe' if os.name == 'nt' else 'csnitride'


def profdata_tool():
    """The llvm-profdata of the compiler Cargo uses here."""
    sysroot = subprocess.run(['rustc', '--print', 'sysroot'], cwd=ROOT, capture_output=True, text=True,
                             check=True).stdout.strip()
    found = sorted(Path(sysroot).glob('lib/rustlib/*/bin/llvm-profdata*'))
    if not found:
        raise SystemExit(f'no llvm-profdata in {sysroot}; run: rustup component add llvm-tools')
    return found[0]


def frame(message):
    body = json.dumps({'jsonrpc': '2.0', **message}).encode()
    return f'Content-Length: {len(body)}\r\n\r\n'.encode() + body


def session(source):
    """An editor opens a file, breaks and repairs it, and asks for everything."""
    document = {'uri': 'file:///training/Training.cs'}
    messages = [
        {'id': 1, 'method': 'initialize', 'params': {'processId': None, 'rootUri': None, 'capabilities': {}}},
        {'method': 'initialized', 'params': {}},
        {'method': 'textDocument/didOpen', 'params': {
            'textDocument': {**document, 'languageId': 'csharp', 'version': 1, 'text': source}}}]
    middle = source.index(';', len(source) // 2)
    for version, text in enumerate([source[:middle] + source[middle + 1:], source], 2):
        messages.append({'method': 'textDocument/didChange', 'params': {
            'textDocument': {**document, 'version': version}, 'contentChanges': [{'text': text}]}})
    for number, method in enumerate(['semanticTokens/full', 'documentSymbol', 'foldingRange'], 2):
        messages.append({'id': number, 'method': f'textDocument/{method}', 'params': {'textDocument': document}})
    messages += [{'id': 9, 'method': 'shutdown'}, {'method': 'exit'}]
    return b''.join(map(frame, messages))


def training():
    """(arguments, input, accepted exit codes) of each run."""
    corpus = sorted((ROOT / 'languages/csharp4/corpus').rglob('*.cs'))
    samples = sorted((ROOT / 'fixtures/baseline/sources').glob('*.cs'))
    files = [str(path) for path in corpus + samples]
    versions = list(json.loads((ROOT / 'languages/csharp/provenance.json').read_text())['profiles'])
    # Older versions reject newer syntax, with exit code 1.
    for version in versions:
        yield ['parse', version, *files], None, (0, 1)
    for version in ('CSharp7_3', 'CSharp14', 'CSharp15'):
        yield ['recover', version, *files], None, (0, 1)
    for path in corpus[-3:]:
        yield ['lsp'], session(path.read_text(encoding='utf-8')), (0,)


def build(folder, flags, target, env=None):
    command = ['cargo', 'build', '--release', '--locked', '-p', 'csnitride', '--bin', 'csnitride',
               '--target-dir', str(ROOT / 'target' / folder)]
    if target:
        command += ['--target', target]
    environment = {**os.environ, 'CARGO_ENCODED_RUSTFLAGS': '\x1f'.join(flags), **(env or {})}
    environment.pop('RUSTFLAGS', None)
    subprocess.run(command, cwd=ROOT, env=environment, stdout=sys.stderr, check=True)
    return ROOT / 'target' / folder / (target or '') / 'release' / PROGRAM


def optimize(target=None):
    """Build, train and rebuild; returns the program's path."""
    profdata = profdata_tool()
    shutil.rmtree(PROFILE_DIR, ignore_errors=True)
    PROFILE_DIR.mkdir(parents=True)
    instrumented = build('pgo-gen', [f'-Cprofile-generate={PROFILE_DIR}'], target,
                         {'LLVM_PROFILE_FILE': str(PROFILE_DIR / 'build-%m-%p.profraw')})
    environment = {**os.environ, 'LLVM_PROFILE_FILE': str(PROFILE_DIR / 'run-%m-%p.profraw')}
    for arguments, data, accepted in training():
        run = subprocess.run([instrumented, *arguments], input=data, env=environment, capture_output=True)
        if run.returncode not in accepted:
            raise SystemExit(f'training {arguments[:2]}: exit {run.returncode}\n{run.stderr.decode(errors="replace")}')
    profiles = [p for p in PROFILE_DIR.glob('*.profraw') if p.stat().st_size]
    if not any(p.name.startswith('run-') for p in profiles):
        raise SystemExit('training wrote no profiles')
    merged = PROFILE_DIR / 'merged.profdata'
    subprocess.run([profdata, 'merge', '-o', merged, *profiles], check=True)
    return build('pgo', [f'-Cprofile-use={merged}'], target)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--target', help='a Rust target this machine can run')
    print(optimize(parser.parse_args().target))


if __name__ == '__main__':
    main()
