"""Alternate two completed full builds on archived hybrid scripts."""
from collections import defaultdict
from contextlib import ExitStack
import csv
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

from compare_runs import PROJECT, matched_runs

PAIRS = 12
CONTROL = "sp1-Tower-batch"
CHARGES = ("upstream_units", "vector_ticks", "plan_guard", "calls", "indexed_reads")


def build(run):
    workspace = run / "rk"
    tests = workspace / "crypto/txscript/tests"
    env = dict(os.environ, CARGO_PROFILE_RELEASE_LTO="false",
               CARGO_PROFILE_RELEASE_CODEGEN_UNITS="16", CARGO_PROFILE_RELEASE_DEBUG="0")
    env.setdefault("RUSTUP_TOOLCHAIN", "1.95.0")
    env.pop("CARGO_TARGET_DIR", None)
    command = ["cargo", "test", "--locked", "--release", "-p", "kaspa-txscript",
               "--no-run", "--features", "lab-bench", "--message-format=json-render-diagnostics"]
    # Only add temporary targets. Leave the installed sources and results in place.
    with ExitStack() as cleanup:
        for kind in ("time", "mem"):
            target = tests / f"replay_{kind}.rs"
            with target.open("x") as output:
                cleanup.callback(target.unlink)
                output.write((tests / f"hybrid_{kind}.rs").read_text())
                output.write("\n" + Path(__file__).with_suffix(".rs").read_text())
            command.extend(["--test", target.stem])
        result = subprocess.run(command, cwd=workspace, env=env, check=True,
                                stdout=subprocess.PIPE, text=True)
    return {item["target"]["name"]: item["executable"]
            for item in map(json.loads, result.stdout.splitlines()) if item.get("executable")}


def measure(binary, cases, baseline):
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(os.environ, BASE=str(PROJECT), CASES=",".join(cases), RESULTS=tmp)
        subprocess.run([binary, "--exact", "replay", "--test-threads=1"],
                       check=True, env=env, stdout=sys.stderr)
        groups = defaultdict(list)
        with (Path(tmp) / "samples.csv").open() as samples:
            for name, mode, ns, peak, total, *work in csv.reader(samples):
                # Reference and V3 both execute the archived V2 wire.
                expected = baseline[name, "v3" if mode == "reference" else mode]
                if work != [expected[field] for field in CHARGES]:
                    raise SystemExit(f"Different charges for {name} {mode}")
                groups[name, mode].append((int(ns), int(peak), int(total)))
        return groups, (Path(tmp) / "control.bin").read_bytes()


def replay(before, after):
    baseline, _ = matched_runs(before, after)
    # The live RISC Zero receipt includes a native host and has no standalone V2 file.
    cases = sorted(n for n, variant in baseline if variant == "v3" and n != "r0-live")
    binaries = [build(run) for run in (before, after)]
    groups, control = {}, set()
    for kind, rounds in [("mem", 1), ("time", PAIRS)]:
        for pair in range(rounds):
            for side in (pair % 2, 1 - pair % 2):
                samples, wire = measure(binaries[side][f"replay_{kind}"], cases, baseline)
                groups[kind, pair, side] = samples
                control.add(wire)
    if len(control) != 1:
        raise SystemExit("Control script changed")
    return summarize(groups, cases, baseline)


def summarize(groups, cases, baseline):
    rows = []
    for name in cases:
        modes = ["reference", "v3"] + (["ross_region"] if name == CONTROL else [])
        reps = 101 if int(baseline[name, "v3"]["script_B"]) < 5000 else 10
        for mode in modes:
            heap = []
            for side in (0, 1):
                samples = groups["mem", 0, side][name, mode]
                if len(samples) != 3 or len({row[1:] for row in samples}) != 1:
                    raise SystemExit(f"Missing or unstable allocations for {name} {mode}")
                heap.extend(samples[0][1:])
            for pair in range(PAIRS):
                batches = [groups["time", pair, i][name, mode] for i in (0, 1)]
                if any(len(batch) != reps for batch in batches):
                    raise SystemExit(f"Missing timings for {name} {mode}")
                a, b = (statistics.median(row[0] for row in batch) / 1000 for batch in batches)
                rows.append([name, mode, pair + 1, reps, a, b, f"{100 * (b / a - 1):.2f}", *heap])
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["fixture", "mode", "pair", "reps", "before_us", "after_us", "change_pct",
                     "before_peak_B", "before_volume_B", "after_peak_B", "after_volume_B"])
    writer.writerows(rows)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("Usage: python3 scripts/replay.py <before> <after>")
    replay(*(Path(run).resolve() for run in sys.argv[1:]))
