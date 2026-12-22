"""Small, checkable arithmetic and fusion lemmas for the lab specification.

Z3 checks the negation of each claim. These are models of the indicated
operations. They do not extract or verify Rust, LLVM or machine code.
"""
from subprocess import run


def prove(name, declarations, domain, claim):
    source = f"""
(set-option :timeout 15000)
{declarations}
(assert {domain})
(check-sat)
(assert (not {claim}))
(check-sat)
"""
    result = run(["z3", "-in"], input=source, text=True, capture_output=True, check=True)
    # Reject vacuous proofs and inconclusive answers.
    if result.stdout.split() != ["sat", "unsat"]:
        raise SystemExit(f"{name} failed or inconclusive: {result.stdout} {result.stderr}")
    print(f"Proved {name}")


def literal(width):
    # The host uses signed magnitude. A fused literal must have its sign bit clear.
    declarations = [f"(declare-const b{i} Int)" for i in range(width)]
    domain = [f"(<= 0 b{i} 255)" for i in range(width)] + [f"(< b{width-1} 128)"]
    host = f"(mod b{width-1} 128)"
    fused = "0"
    for i in reversed(range(width)):
        fused = f"(+ (* 256 {fused}) b{i})"
        if i < width-1:
            host = f"(+ (* 256 {host}) b{i})"
    prove(f"{width}-byte literal decoding", "\n".join(declarations), f"(and {' '.join(domain)})",
          f"(and (= {host} {fused}) (<= 0 {fused} 2147483647))")


def payload():
    # Two unmetered pushes, one metered result. The stack array holds
    # symbolic items, including an arbitrary byte chosen from the result.
    prove("fused payload slice on its commit domain", """
(declare-const stack (Array Int Int))
(declare-const payload (Array Int Int))
(declare-const height Int)
(declare-const alt Int)
(declare-const start Int)
(declare-const end Int)
(declare-const size Int)
(declare-const offset Int)
(declare-const remaining Int)
(define-fun pushed () (Array Int Int) (store (store stack height start) (+ height 1) end))
(define-fun u () Int (select pushed height))
(define-fun v () Int (select pushed (+ height 1)))
(define-fun hostLen () Int (- v u))
(define-fun fusedLen () Int (- end start))
""", """(and (<= 0 height) (<= 0 alt) (<= (+ height alt 2) 244)
             (<= 0 start end size) (<= (- end start) 1000000)
             (<= 0 offset) (<= 0 remaining 18446744073709551615))""",
          """(and (<= (+ height alt 1) 244)
                  (= hostLen fusedLen)
                  (=> (< offset hostLen)
                      (= (select payload (+ u offset)) (select payload (+ start offset))))
                  (=> (< offset height) (= (select pushed offset) (select stack offset)))
                  (= (>= remaining hostLen) (not (< remaining fusedLen)))
                  (= (ite (> hostLen remaining) remaining (- remaining hostLen))
                     (ite (>= remaining fusedLen) (- remaining fusedLen) remaining)))""")


def widths():
    # Both divisions round up. Characterize ceil(x / y) = q by
    # (q-1)*y < x <= q*y, including the zero-length case.
    prove("single and two-stage vector price rounding", """
(declare-const len Int)
(declare-const divisor Int)
(declare-const direct Int)
(declare-const bytes Int)
(declare-const words Int)
(define-fun ceilDiv ((x Int) (y Int) (q Int)) Bool
    (and (< (* (- q 1) y) x) (<= x (* q y))))
""", """(and (<= 0 len 1000000) (<= 1 divisor 1000000)
             (ceilDiv len (* 4 divisor) direct)
             (ceilDiv len divisor bytes) (ceilDiv bytes 4 words))""",
          "(and (= direct words) (<= 0 direct 250000))")

    # Bound products used to check a V2 shape BEFORE allocating. Even a
    # rejected buffer size must fit a 32-bit target's index.
    prove("V2 dimension products fit 32-bit indices", """
(declare-const pairs Int)
(declare-const width Int)
(declare-const slots Int)
(declare-const rows Int)
(declare-const state Int)
""", """(and (<= 1 rows pairs 1000000) (<= 1 width 255)
             (<= 1 slots 256) (<= 1 state 16))""",
          """(and (<= (* 4 pairs width) 2147483647)
                  (<= (* 4 rows state) 2147483647)
                  (<= (* pairs slots) 2147483647))""")

    # Validated V2 shapes and every representable initial budget. The independent
    # interpreter subtracts used first. Meter::debit uses checked_add.
    prove("V2 vector debit at every u64 budget", """
(declare-const pairs Int)
(declare-const width Int)
(declare-const inputs Int)
(declare-const used Int)
(declare-const limit Int)
(define-fun cost () Int (+ 32 inputs (* pairs width width)))
(define-fun direct () Bool (and (<= used limit) (<= cost (- limit used))))
(define-fun total () Int (+ used cost))
(define-fun compiled () Bool (and (<= total 18446744073709551615) (<= total limit)))
""", """(and (<= 0 used 18446744073709551615) (<= 0 limit 18446744073709551615)
             (<= 1 pairs 1000000)
             (<= 0 width 250000) (<= 0 inputs 2000000))""",
          """(and (<= 0 cost 18446744073709551615) (= direct compiled)
                  (= (ite direct (+ used cost) used) (ite compiled total used)))""")

    prove("canonical gate sums and multiply-add fit their carriers", """
(declare-const a Int)
(declare-const b Int)
(declare-const c Int)
(declare-const p Int)
""", """(and (<= 3 p 2147483647) (<= 0 a) (< a p)
             (<= 0 b) (< b p) (<= 0 c) (< c p))""",
          """(and (<= (+ a b) 4294967295) (<= (+ a p) 4294967295)
                  (<= 0 (- (+ a p) b) 4294967295)
                  (<= 0 (+ (* a b) c) (* p (- p 1)) 18446744073709551615))""")


def reductions():
    # Plan::kernel, minus() and red() select the smaller of a u32 and
    # its wrapping difference. Prove the link to the integer correction.
    prove("wrapping u32 correction", """
(declare-const x Int)
(declare-const p Int)
(define-fun wrapped () Int (mod (- x p) 4294967296))
(define-fun selected () Int (ite (< x wrapped) x wrapped))
""", "(and (<= 3 p 2147483647) (<= 0 x) (< x (* 2 p)))",
          "(and (<= 0 x 4294967295) (= selected (ite (< x p) x (- x p))))")

    for p in [2147483647, 2013265921]:
        # All inputs of red(), including a fused product plus one residue.
        q = f"(div x {1 << 31})" if p == 2147483647 else f"(div (* x {(1 << 64)//p}) {1 << 64})"
        r = f"(+ (mod x {1 << 31}) q)" if p == 2147483647 else f"(- x (* q {p}))"
        prove(f"one-correction reduction modulo {p}", f"""
(declare-const x Int)
(define-fun q () Int {q})
(define-fun r () Int {r})
(define-fun corrected () Int (ite (< r {p}) r (- r {p})))
""", f"(<= 0 x {p*(p-1)})",
              f"(and (<= 0 r) (< r (* 2 {p})) (= corrected (mod x {p})))")


if __name__ == "__main__":
    for n in range(1, 5):
        literal(n)
    payload()
    widths()
    reductions()
