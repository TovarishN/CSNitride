"""Compare C# trees with those recorded before the parser left Nitride.

fixtures/baseline/trees.json holds a hash of every strict and recovered
observation of 20 profiles over three sets of sources: the csharp4 Mono corpus,
fixtures/baseline/sources, and CSNitrogen's tests/Corpus at the commit named in
manifest.json (read from its repository, not copied here). Each source is also
parsed with its middle token removed.

    python3 scripts/compare_baseline.py check --program PROGRAM [--csnitrogen DIR]
    python3 scripts/compare_baseline.py record --program PROGRAM --csnitrogen DIR

PROGRAM is run as `PROGRAM parse|recover <project.nproj> <file>...`. Without
--csnitrogen, check leaves its files out and says so.
"""
import argparse
import concurrent.futures
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
BASELINE = ROOT / "fixtures/baseline"
NITRIDE = "8682abf"
CSNITROGEN = "46f05b3"
MODES = ("parse", "recover")
# Measurements, and names that depend on where the sources are.
IGNORED = ("parse_ns", "path")


def profiles():
    return list(json.loads((ROOT / "languages/csharp/provenance.json").read_text())["profiles"])


def git(directory, *args):
    return subprocess.run(["git", "-C", str(directory), *args], check=True,
                          capture_output=True).stdout


def sources(csnitrogen):
    """Each source's name and bytes."""
    found = {}
    for label, folder in (("mono", ROOT / "languages/csharp4/corpus"),
                          ("sources", BASELINE / "sources")):
        for path in sorted(folder.rglob("*.cs")):
            found[f"{label}/{path.relative_to(folder).as_posix()}"] = path.read_bytes()
    if csnitrogen:
        names = git(csnitrogen, "ls-tree", "-r", "--name-only", CSNITROGEN, "tests/Corpus")
        for name in names.decode().splitlines():
            if name.endswith(".cs"):
                found[f"csnitrogen/{name[len('tests/Corpus/'):]}"] = git(
                    csnitrogen, "show", f"{CSNITROGEN}:{name}")
    return found


def damaged(source):
    """`source` without its middle token."""
    text = source.decode("utf-8")
    tokens = list(re.finditer(r"\w+|[^\w\s]", text))
    token = tokens[len(tokens) // 2]
    return (text[:token.start()] + text[token.end():]).encode()


def observe(program, mode, project, files):
    """A hash of each file's observation; a file that crashes the program
    fails the whole run."""
    run = subprocess.run([str(program), mode, str(project), *map(str, files)],
                         capture_output=True, text=True)
    lines = run.stdout.splitlines()
    if len(lines) != len(files):
        raise SystemExit(f"{program} {mode} {project}: {len(lines)} of {len(files)} "
                         f"observations\n{run.stderr}")
    hashes = []
    for line in lines:
        observation = json.loads(line)
        for key in IGNORED:
            observation.pop(key, None)
        text = json.dumps(observation, sort_keys=True, separators=(",", ":"))
        hashes.append(hashlib.sha256(text.encode()).hexdigest()[:16])
    return hashes


def trees(program, inputs):
    """{file: {mode: {profile: hash}}}"""
    with tempfile.TemporaryDirectory() as directory:
        names, files = [], []
        for index, (name, source) in enumerate(inputs.items()):
            for kind, data in (("", source), ("#damaged", damaged(source))):
                path = pathlib.Path(directory) / f"{index}{'d' if kind else ''}.cs"
                path.write_bytes(data)
                names.append(name + kind)
                files.append(path)
        found = {name: {mode: {} for mode in MODES} for name in names}
        with concurrent.futures.ThreadPoolExecutor() as pool:
            jobs = {}
            for profile in profiles():
                project = ROOT / f"languages/csharp/{profile}/{profile}.nproj"
                for mode in MODES:
                    jobs[pool.submit(observe, program, mode, project, files)] = profile, mode
            for job in concurrent.futures.as_completed(jobs):
                profile, mode = jobs[job]
                for name, value in zip(names, job.result()):
                    found[name][mode][profile] = value
    return found


def record(program, csnitrogen):
    inputs = sources(csnitrogen)
    order = profiles()
    found = trees(program, inputs)
    manifest = {
        "nitride": NITRIDE, "csnitrogen": CSNITROGEN, "profiles": order,
        "inputs": {name: hashlib.sha256(data).hexdigest() for name, data in inputs.items()}}
    rows = {name: {mode: " ".join(values[mode][p] for p in order) for mode in MODES}
            for name, values in found.items()}
    (BASELINE / "manifest.json").write_text(json.dumps(manifest, indent=1) + "\n")
    (BASELINE / "trees.json").write_text(json.dumps(rows, indent=1) + "\n")
    print(f"recorded {len(rows)} sources x {len(order)} profiles x {len(MODES)} modes")


def check(program, csnitrogen):
    manifest = json.loads((BASELINE / "manifest.json").read_text())
    recorded = json.loads((BASELINE / "trees.json").read_text())
    inputs = sources(csnitrogen)
    failures = []
    for name, digest in manifest["inputs"].items():
        if name not in inputs:
            if not (name.startswith("csnitrogen/") and not csnitrogen):
                failures.append(f"{name}: missing")
        elif hashlib.sha256(inputs[name]).hexdigest() != digest:
            failures.append(f"{name}: the source changed")
    failures += [f"{name}: not recorded" for name in inputs if name not in manifest["inputs"]]
    found = trees(program, inputs)
    for name, modes in found.items():
        for mode, values in modes.items():
            expected = recorded.get(name, {}).get(mode, "").split()
            different = [p for p, e in zip(manifest["profiles"], expected) if values[p] != e]
            if different:
                failures.append(f"{name}: {mode} differs in {', '.join(different)}")
    for failure in failures:
        print(failure)
    skipped = len(recorded) - len(found)
    note = f" ({skipped} recorded sources need --csnitrogen)" if skipped > 0 else ""
    print(f"{len(failures)} differences in {len(found)} sources{note}")
    return not failures


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=("record", "check"))
    parser.add_argument("--program", required=True, type=pathlib.Path)
    parser.add_argument("--csnitrogen", type=pathlib.Path)
    args = parser.parse_args()
    program = args.program.resolve()
    if args.command == "record":
        if not args.csnitrogen:
            parser.error("record needs --csnitrogen")
        record(program, args.csnitrogen)
    elif not check(program, args.csnitrogen):
        sys.exit(1)


if __name__ == "__main__":
    main()
