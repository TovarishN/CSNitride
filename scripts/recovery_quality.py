"""Compare C# 4 recovery with Roslyn's on frozen damage.

fixtures/recovery/manifest.json holds valid sources and damaged copies, each
with one edit. For every copy, this counts the members and statements outside
the edit that each parser keeps with the same shape, and its diagnostics.

    cargo build --release
    dotnet build tools/CSNitride.Roslyn
    python3 scripts/recovery_quality.py
"""
from collections import defaultdict
from dataclasses import dataclass
import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile
from report_paths import report_path

ROOT = pathlib.Path(__file__).resolve().parents[1]
NATIVE = ROOT / "target/release/csnitride"
ROSLYN = ROOT / "tools/CSNitride.Roslyn/bin/Debug/net10.0/CSNitride.Roslyn.dll"


@dataclass(frozen=True)
class Edit:
    start: int
    end: int
    replacement: str

    def apply(self, source):
        raw = source.encode("utf-8")
        return (raw[:self.start] + self.replacement.encode("utf-8") + raw[self.end:]).decode("utf-8")


def map_span(span, edit):
    start, end = span
    delta = len(edit.replacement.encode("utf-8")) - (edit.end - edit.start)
    if end <= edit.start:
        return [start, end]
    if start >= edit.end:
        return [start + delta, end + delta]
    return None


def preservation(before, after, edit):
    actual = {(tuple(item["span"]), item["shape"]) for item in after}
    eligible = kept = 0
    for item in before:
        mapped = map_span(item["span"], edit)
        if mapped is not None:
            eligible += 1
            kept += (tuple(mapped), item["shape"]) in actual
    return {"eligible": eligible, "preserved": kept}


def native_items(source, observation):
    raw = source.encode("utf-8")
    shapes = {}
    result = []
    # All native trees are in postorder. Hash labels, structure and lexical
    # spellings, not positions or parser-specific identity numbers.
    for node in observation["nodes"]:
        value = [node["rule"], node["missing"], raw[node["span"][0]:node["span"][1]].decode("utf-8") if node["lexical"] else [(e["label"], shapes[e["node"]]) for e in node["children"]]]
        shapes[node["id"]] = hashlib.sha256(json.dumps(value, ensure_ascii=False).encode()).hexdigest()
        unit = node["rule"].rsplit(".",1)[-1] in {"MemberDeclaration","StandardStatement","ClassTypeDeclaration","StructTypeDeclaration","InterfaceTypeDeclaration","EnumTypeDeclaration","ClassDeclaration","StructDeclaration","InterfaceDeclaration","EnumDeclaration","NamespaceDeclaration"}
        if unit:
            result.append({"span":node["span"],"shape":shapes[node["id"]],"kind":node["rule"]})
    return result


def coverage_complete(observation, source):
    raw = source.encode("utf-8")
    at = 0
    for part in observation["coverage"]:
        a, b = part["span"]
        if a != at or b < a or b > len(raw):
            return False
        try:
            raw[a:b].decode("utf-8")
        except UnicodeDecodeError:
            return False
        at = b
    return at == len(raw)


def native(sources):
    """CSNitride's recovered observation of each source."""
    with tempfile.TemporaryDirectory() as folder:
        paths = []
        for index, source in enumerate(sources):
            paths.append(pathlib.Path(folder) / f"{index}.cs")
            paths[-1].write_bytes(source.encode())
        run = subprocess.run([NATIVE, "recover", ROOT / "languages/csharp4/project.json", *paths],
                             capture_output=True, text=True, encoding="utf-8")
        return observations(run, len(sources))


def roslyn(sources):
    requests = "".join(json.dumps({"source": source}) + "\n" for source in sources)
    run = subprocess.run(["dotnet", ROSLYN], input=requests, capture_output=True, text=True, encoding="utf-8")
    return observations(run, len(sources))


def observations(run, count):
    found = [json.loads(line) for line in run.stdout.splitlines()]
    if len(found) != count:
        raise SystemExit(f"{run.args[0]}: {len(found)} of {count} observations\n{run.stderr}")
    return found


def measure(manifest):
    baselines, variants = manifest["baselines"], manifest["variants"]
    sources = [row["source"] for row in baselines + variants]
    found = list(zip(native(sources), roslyn(sources)))
    originals = {}
    for baseline, (ours, reference) in zip(baselines, found):
        originals[baseline["id"]] = native_items(baseline["source"], ours), reference["items"]
    cases = []
    for variant, (ours, reference) in zip(variants, found[len(baselines):]):
        edit = Edit(**variant["edit"])
        before, before_reference = originals[variant["baseline"]]
        # Only units both parsers report in the original are compared.
        common = {tuple(n["span"]) for n in before} & {tuple(n["span"]) for n in before_reference}

        def kept(units, after):
            return preservation([n for n in units if tuple(n["span"]) in common], after, edit)
        cases.append({"baseline": variant["baseline"], "operation": variant["operation"], "edit": variant["edit"],
                      "paired_native": kept(before, native_items(variant["source"], ours)),
                      "paired_roslyn": kept(before_reference, reference["items"]),
                      "native_total_diagnostics": len(ours["diagnostics"]),
                      "roslyn_diagnostics": len(reference["diagnostics"]),
                      "fallbacks": ours["stats"]["fallback_count"],
                      "coverage": coverage_complete(ours, variant["source"])})
    totals = defaultdict(lambda: defaultdict(int))
    for row in cases:
        group = totals[row["operation"]]
        group["cases"] += 1
        group["coverage_failures"] += not row["coverage"]
        for key in ("fallbacks", "native_total_diagnostics", "roslyn_diagnostics"):
            group[key] += row[key]
        for engine in ("paired_native", "paired_roslyn"):
            group[engine + "_eligible"] += row[engine]["eligible"]
            group[engine + "_preserved"] += row[engine]["preserved"]
    return {"roslyn_version": found[0][1]["version"], "variants": len(cases), "groups": dict(totals),
            "failures": quality_failures(totals), "cases": cases}


def quality_failures(totals):
    failures = []
    for name, group in totals.items():
        if group["coverage_failures"]:
            failures.append(f"{name}: source coverage failure")
        if group["paired_native_preserved"] < group["paired_roslyn_preserved"]:
            failures.append(f"{name}: preserved {group['paired_native_preserved']}/{group['paired_native_eligible']}, Roslyn {group['paired_roslyn_preserved']}/{group['paired_roslyn_eligible']}")
        if group["native_total_diagnostics"] > group["roslyn_diagnostics"]:
            failures.append(f"{name}: {group['native_total_diagnostics']} diagnostics, Roslyn {group['roslyn_diagnostics']}")
    return failures


def main():
    report = measure(json.loads((ROOT / "fixtures/recovery/manifest.json").read_text()))
    path = report_path("recovery-quality.json")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(report, indent=2) + "\n")
    for name, group in report["groups"].items():
        print(name, json.dumps(group))
    print(json.dumps({"variants": report["variants"], "failures": report["failures"]}, indent=2))
    return bool(report["failures"])


if __name__ == "__main__":
    sys.exit(main())
