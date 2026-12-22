"""Check the distribution and independently reconstruct its published tables."""
import csv
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
src = root / "current"
ref = src / "reference"

def check_bytes(left, right):
    if left.read_bytes() != right.read_bytes():
        raise ValueError(f"Different contents in {left} and {right}")

def check_manifest(base, manifest):
    lines = manifest.read_text(encoding="utf-8").splitlines()
    for line in lines:
        expected, name = line.split("  ", 1)
        path = base / name
        if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
            raise ValueError(f"Checksum mismatch in {path}")
    print(f"Checked {len(lines)} files against {manifest.relative_to(root)}", flush=True)

if sys.version_info < (3, 10):
    sys.exit("Use Python 3.10 or later.")
if not __debug__:
    sys.exit("Use Python without -O. The analysis uses assertions.")
if "--results-only" not in sys.argv:
    check_manifest(root, root / "SHA256SUMS")
check_manifest(src / "lab/fixtures", src / "lab/original.sha256")
check_manifest(src / "lab/fixtures", src / "lab/fixtures.sha256")
check_manifest(src / "vendor", src / "vendor/SHA256SUMS")
check_manifest(src / "magnetar/bench", src / "magnetar/proofs.sha256")
check_bytes(root / "history/v1/Verifier-results.csv", root / "history/v2/iteration-one.csv")
check_bytes(root / "history/v2/Verifier-results-v2.csv", src / "iteration-two.csv")
check_bytes(src / "Verifier-results-v3.csv", ref / "summary.csv")

with tempfile.TemporaryDirectory(prefix="verifier-check-") as work:
    work = Path(work)
    (work / "lab").mkdir()
    (work / "om/bench").mkdir(parents=True)
    (work / "whir").mkdir()
    for rel in ["iteration-two.csv", "lab/summary.py", "whir/merge.py", "whir/proof.postcard"]:
        shutil.copyfile(src / rel, work / rel)
    shutil.copytree(src / "lab/fixtures", work / "lab/fixtures")
    shutil.copytree(ref / "whir", work / "whir/results")
    results = work / "lab/results"
    results.mkdir()
    for item in ref.iterdir():
        if item.is_file() and item.name not in ("summary.csv", "paired.csv", "meters.csv"):
            shutil.copyfile(item, results / item.name)
        # The live harness compares the generated DAG with its saved copy.
        # During analysis only the archived copy is available.
        if item.suffix == ".dag":
            shutil.copyfile(item, work / "om/bench" / item.name)
    for script in ["lab/summary.py", "whir/merge.py"]:
        subprocess.run([sys.executable, "-B", script], cwd=work, check=True)
    for table in ["summary.csv", "paired.csv", "meters.csv"]:
        check_bytes(results / table, ref / table)
    with (results / "summary.csv").open(newline="") as handle:
        rows = list(csv.DictReader(handle))
    assert len(rows) == 215 and all(int(row["reps"]) == 101 for row in rows)
    assert len(set((r["fixture"], r["variant"]) for r in rows)) == len(rows)
    subprocess.run([sys.executable, "-B", str(root / "scripts/render_original_report.py")], cwd=work, check=True)
    check_bytes(work / "Benchmark-v3.md", src / "Benchmark-v3.md")
print("Verified 215 cases and 21,715 measured timings. All three tables and the original report match.")
