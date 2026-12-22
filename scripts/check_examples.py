"""Check the published verifier examples against one completed conformance run."""
import argparse
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs" / "scripts"


def check(run, name, trace_id, original_range, hybrid_range):
    results = run / "lab" / "results"
    for variant in ("hardcoded", "hybrid"):
        listing = f"{name}-{variant}.asm"
        if (results / listing).read_bytes() != (DOCS / listing).read_bytes():
            raise SystemExit(f"Different instruction listing: {listing}")

    page = (DOCS / "compare.html").read_text()
    marker = f'<script type="application/json" id="{trace_id}Trace">'
    trace = json.loads(page.split(marker)[1].split("</script>")[0])
    if trace != json.loads((results / f"{name}-dot.json").read_text()):
        raise SystemExit(f"Different arithmetic inputs or result: {name}")

    original = (run / "lab" / "fixtures" / f"{name}-0.bin").read_bytes()
    hybrid = (run / "reference" / f"{name}-v2.bin").read_bytes()
    pair = [original[original_range].hex(), hybrid[hybrid_range].hex()]
    if "wire:" + json.dumps(pair, separators=(",", ":")) not in page:
        raise SystemExit(f"Different example bytes: {name}")
    print(f"{name} listings, trace and script bytes match")
    return bytes.fromhex(trace["block"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path, help="directory printed by scripts/benchmark.sh")
    run = parser.parse_args().run
    stwo = check(run, "stwo-15", "stwo", slice(28134, 28151), slice(28524, 28541))
    sp1 = check(run, "sp1-Tower-batch", "sp1", slice(None), slice(None))
    if len(stwo) != 38 or stwo[:4] == sp1[:4] or stwo[4:] != sp1[4:]:
        raise SystemExit("Expected the two 38-byte programs to differ only in the modulus")


if __name__ == "__main__":
    main()
