"""Regression checks for archived cases. No timing or allocation thresholds."""
import csv
import hashlib
from pathlib import Path
import sys

if len(sys.argv) != 2:
    sys.exit("Usage: python3 scripts/compare.py <completed-run-directory>")
project = Path(__file__).resolve().parents[1] / "current"
baseline = project / "reference"
run = Path(sys.argv[1]).resolve()
live = run / "lab/results"

def require(ok, message):
    if not ok:
        raise SystemExit(message)

def index(path):
    with path.open(newline="") as handle:
        rows = list(csv.DictReader(handle))
    pairs = {(r["fixture"], r["variant"]): r for r in rows}
    require(len(pairs) == len(rows), f"Duplicate rows in {path}")
    return pairs

def equal_files(a, b):
    require(a.read_bytes() == b.read_bytes(), f"Byte mismatch in {b}")

for folder, manifest in [("lab/fixtures", "lab/fixtures.sha256"), ("magnetar/bench", "magnetar/proofs.sha256")]:
    for line in (project / manifest).read_text().splitlines():
        digest, name = line.split("  ", 1)
        require(hashlib.sha256((run / folder / name).read_bytes()).hexdigest() == digest, f"Changed input {name}")

for rel in ["whir/proof.postcard", "whir/folds.txt"]:
    equal_files(project / rel, run / rel)
    equal_files(project / rel, run / "whir/build" / Path(rel).name)
for item in (project / "whir/fixtures").iterdir():
    if item.is_file():
        equal_files(item, run / "whir/fixtures" / item.name)

expected, actual = index(baseline / "summary.csv"), index(live / "summary.csv")
require(len(expected) == 215 and expected.keys() == actual.keys(), "Different workload or variant set")
columns = "scope script_B payload_B callback_B proof_B rejects upstream_units vector_ticks plan_guard calls indexed_reads gf_calls gf_gates".split()
for key, row in expected.items():
    for field in columns:
        require(row[field] == actual[key][field], f"Mismatch for {key} {field}: expected {row[field]}, got {actual[key][field]}")
    require(int(actual[key]["reps"]) > 0, f"No repetitions for {key}")

meters = index(live / "meters.csv")
require(len(meters) == 200 and meters.keys() == index(baseline / "meters.csv").keys(), "Meter cases differ")
for (fixture, variant), row in meters.items():
    original = meters[fixture, "ross"]
    require(row["vector_ticks"] == original["vector_ticks"], f"Vector charge differs for {fixture} {variant}")
    if variant in {"transparent", "binary_native"}:
        require(row["upstream_units"] == original["upstream_units"], f"Host charge differs for {fixture} {variant}")
    for field in ("upstream_units", "vector_ticks", "plan_guard"):
        require(row[field] == expected[fixture, variant][field], f"Meter mismatch in {fixture} {variant} {field}")

count = 0
for archived, fresh in [(baseline, live), (baseline / "whir", run / "whir/results")]:
    for item in sorted(archived.iterdir()):
        if item.suffix in {".bin", ".trace", ".dag"}:
            equal_files(item, fresh / item.name)
            count += 1

print(f"Matched {len(expected)} cases, {len(meters)} meter rows and {count} generated scripts, traces and DAGs.")
print("Timing, allocations and optimization hits are excluded. This is a fixture regression check only.")
