"""Check every supported template's state update as a polynomial identity.

Run the real encoder. Interpret its bytes over formal variables, so equality
of coefficients covers every residue input. This checks the gate program
against the specified algebra, not the Rust implementation of a native call.
"""
from collections import defaultdict
from pathlib import Path
import subprocess
import tempfile


def templates():
    compiler = Path(__file__).resolve().parents[1] / "current/lab/src/compiler.rs"
    with tempfile.TemporaryDirectory() as work:
        exe = Path(work) / "templates"
        main = r'''
#[path = "compiler.rs"] mod compiler;
fn main() {
    for p in [2147483647u32, 2013265921, 2130706433] {
        for tower in [true, false] {
            for a in [1, 2, 4] {
                for b in [1, 2, 4] {
                    if !tower && (p == 2147483647 || a == 2 || b == 2) { continue; }
                    for mask in [false, true] {
                        print!("{p} {} {a} {b} {} ", tower as u8, mask as u8);
                        for byte in compiler::program(p, tower, a, b, mask, true) {
                            print!("{byte:02x}");
                        }
                        println!();
                    }
                }
            }
        }
    }
}
'''
        subprocess.run(["rustc", "--edition=2024", "-Adead_code", "-", "-o", exe],
                       cwd=compiler.parent, input=main, text=True, check=True)
        for line in subprocess.check_output([exe], text=True).splitlines():
            *args, wire = line.split()
            yield (*map(int, args), bytes.fromhex(wire))


def check(p, tower, a, b, mask, wire):
    d = max(a, b)
    if wire[:8] != p.to_bytes(4, "little") + bytes([5 if mask else 2, a, b, d]):
        raise ValueError("wrong descriptor or operand layout")
    constants, gates = wire[8:10]
    if len(wire) != 10 + 4*constants + 3*gates + d:
        raise ValueError("wrong descriptor length")

    # A key is a sorted tuple of variable names. The empty tuple denotes 1.
    def add(x, y, sign=1):
        out = x.copy()
        for term, coefficient in y.items():
            out[term] = (out.get(term, 0) + sign*coefficient) % p
        return {k: v for k, v in out.items() if v}

    def multiply(x, y):
        out = defaultdict(int)
        for i, u in x.items():
            for j, v in y.items():
                out[tuple(sorted(i+j))] += u*v
        return {k: v % p for k, v in out.items() if v % p}

    def variables(prefix, n):
        return [{(prefix + str(i),): 1} for i in range(n)]

    state = variables("s", d)
    left = [{} for _ in range(a)] if mask else variables("a", a)
    right = variables("b", b)
    # A masked step runs only with bit 1. The inactive case skips every gate.
    regs = [{}, {(): 1}, {(): 1} if mask else {}] + state + left + right
    pos = 10
    for _ in range(constants):
        c = int.from_bytes(wire[pos:pos+4], "little")
        if c >= p:
            raise ValueError("non-canonical constant")
        regs.append({(): c} if c else {})
        pos += 4
    for _ in range(gates):
        op, i, j = wire[pos:pos+3]
        x, y = regs[i], regs[j]
        if op > 2:
            raise ValueError("unknown gate")
        regs.append(multiply(x, y) if op == 2 else add(x, y, 1 if op == 0 else -1))
        pos += 3
    actual = [regs[i] for i in wire[pos:]]

    # Independent schoolbook multiplication in the quotient ring.
    # For a tower the basis is 1, u, v, uv. Reduce v first, then u.
    nr = {2147483647: -1, 2013265921: -11, 2130706433: 3}[p]
    expected = [{} for _ in range(d)] if mask else state.copy()

    def reduce_term(u, v, term):
        if not tower:
            if u >= 4:
                return reduce_term(u-4, 0, multiply(term, {(): nr}))
        elif v >= 2:
            if p == 2147483647:
                reduce_term(u, v-2, multiply(term, {(): 2}))
            return reduce_term(u+1, v-2, term)
        elif u >= 2:
            return reduce_term(u-2, v, multiply(term, {(): nr}))
        index = u + 2*v
        expected[index] = add(expected[index], term)

    for i, x in enumerate(state if mask else left):
        for j, y in enumerate(right):
            u, v = (i%2 + j%2, i//2 + j//2) if tower else (i+j, 0)
            reduce_term(u, v, multiply(x, y))
    if actual != expected:
        raise ValueError(f"state update differs for {(p, tower, a, b, mask)}: {wire.hex()}")


if __name__ == "__main__":
    cases = list(templates())
    if len(cases) != 70:
        raise SystemExit("Incomplete template set")
    for case in cases:
        check(*case)
    print(f"Verified {len(cases)} polynomial identities across {len({x[-1] for x in cases})} distinct descriptors.")
