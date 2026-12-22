"""Compare two completed lab runs. Write per-case performance data to stdout."""
import csv
from pathlib import Path
import subprocess
import sys

PROJECT = Path(__file__).resolve().parents[1] / "current"
METRICS = ("p10_us", "p50_us", "p90_us", "peak_heap_B", "min_peak_B", "allocation_volume_B")


def read_results(run):
    subprocess.run(
        [sys.executable, Path(__file__).with_name("compare.py"), run],
        stdout=sys.stderr, check=True,
    )
    results = run / "lab/results"
    if (results / "conformance.sha256").read_bytes() != (PROJECT / "lab/conformance.sha256").read_bytes():
        raise SystemExit(f"Different conformance.sha256 in {run}. Investigate before comparing timings.")
    with (results / "summary.csv").open(newline="") as stream:
        return {(r["fixture"], r["variant"]): r for r in csv.DictReader(stream)}


def matched_runs(before, after):
    left, right = read_results(before), read_results(after)
    if left.keys() != right.keys():
        raise SystemExit("Different workloads or modes")
    if (before / "lab/results/meters.csv").read_bytes() != (after / "lab/results/meters.csv").read_bytes():
        raise SystemExit("Different meters.csv. Investigate before comparing timings.")
    for key in sorted(left):
        a, b = left[key], right[key]
        if a.keys() != b.keys():
            raise SystemExit("Different summary formats")
        for field in sorted(a.keys() - set(METRICS)):
            if a[field] != b[field]:
                raise SystemExit(f"{key} differs in {field}: {a[field]} vs {b[field]}")
    return left, right


def compare(before, after):
    left, right = matched_runs(before, after)
    common = ("fixture", "variant", "scope", "reps", "script_B", "payload_B")
    measured = [f"{side}_{m}" for m in METRICS for side in ("before", "after")]
    rows = []
    for key in sorted(left):
        a, b = left[key], right[key]
        measurements = [row[m] for m in METRICS for row in (a, b)]
        change = 100 * (float(b["p50_us"]) / float(a["p50_us"]) - 1)
        rows.append([a[k] for k in common] + measurements + [f"{change:.2f}"])
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow([*common, *measured, "median_change_pct"])
    writer.writerows(rows)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("Usage: python3 scripts/compare_runs.py <before> <after>")
    compare(Path(sys.argv[1]), Path(sys.argv[2]))
