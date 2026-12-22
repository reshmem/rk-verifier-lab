//! Offline lowering. Only the translator knows extension towers.
//! The benchmark fixtures use the quadratic tower, or one degree-4 binomial.
#[derive(Default)]
struct Dag {
    base: usize,
    gates: Vec<[u8; 3]>,
}
impl Dag {
    fn node(&mut self, op: u8, a: u8, b: u8) -> u8 {
        if op == 0 && a == 0 {
            return b;
        }
        if op < 2 && b == 0 {
            return a;
        }
        if op == 2 {
            if a == 0 || b == 0 {
                return 0;
            }
            if a == 1 {
                return b;
            }
            if b == 1 {
                return a;
            }
        }
        let gate = [op, a, b];
        if let Some(i) = self.gates.iter().position(|&g| g == gate) {
            return (self.base + i).try_into().unwrap();
        }
        self.gates.push(gate);
        (self.base + self.gates.len() - 1).try_into().unwrap()
    }
}
// Coefficients of e_i * e_j. Only called at compile time.
fn basis(i: usize, j: usize, p: u32, tower: bool) -> Vec<(usize, i32)> {
    let s = i + j;
    if !tower {
        assert!(matches!(p, 2013265921 | 2130706433));
        let w = if p == 2130706433 { 3 } else { -11 };
        return vec![(s % 4, if s >= 4 { w } else { 1 })];
    }
    // u^2=-1 or -11. v^2=2+u or u.
    let qm = p == 2147483647;
    let nr = if qm {
        -1
    } else if p == 2130706433 {
        3
    } else {
        -11
    };
    let a = i % 2 + j % 2;
    let b = i / 2 + j / 2;
    let c = if a == 2 { nr } else { 1 };
    if b < 2 {
        return vec![(2 * b + a % 2, c)];
    }
    let mut r = vec![(1 - a % 2, if a % 2 == 1 { nr * c } else { c })];
    if qm {
        r.push((a % 2, 2 * c))
    }
    r
}
pub fn lower(p: u32, tower: bool, na: usize, nb: usize, mask: bool) -> Vec<u8> {
    program(p, tower, na, nb, mask, false)
}
pub fn program(p: u32, tower: bool, na: usize, nb: usize, mask: bool, predicate: bool) -> Vec<u8> {
    let d = na.max(nb);
    assert!([1, 2, 4].contains(&d));
    let mut constants = vec![];
    let x0 = 3 + d;
    let y0 = x0 + na;
    for i in 0..if mask { d } else { na } {
        for j in 0..nb {
            for (_, c) in basis(i, j, p, tower) {
                if c.abs() != 1 && !constants.contains(&c.abs()) {
                    constants.push(c.abs());
                }
            }
        }
    }
    let mut g = Dag {
        base: y0 + nb + constants.len(),
        ..Default::default()
    };
    let mut out = if mask {
        vec![0; d]
    } else {
        (3..3 + d as u8).collect::<Vec<u8>>()
    };
    // Predicated multiplication via 1 + bit * (factor - 1).
    let mut y: Vec<u8> = (y0 as u8..(y0 + nb) as u8).collect();
    if mask && !predicate {
        for (i, v) in y.iter_mut().enumerate() {
            let one = u8::from(i == 0);
            let t = g.node(1, *v, one);
            let t = g.node(2, t, 2);
            *v = g.node(0, t, one);
        }
    }
    for i in 0..if mask { d } else { na } {
        for (j, &rhs) in y.iter().enumerate() {
            let lhs = if mask { 3 + i } else { x0 + i };
            let product = g.node(2, lhs as u8, rhs);
            for (k, c) in basis(i, j, p, tower) {
                let f = if c.abs() == 1 {
                    1
                } else {
                    (y0 + nb + constants.iter().position(|&x| x == c.abs()).unwrap()) as u8
                };
                let term = g.node(2, product, f);
                out[k] = g.node(u8::from(c < 0), out[k], term);
            }
        }
    }
    let mut b = p.to_le_bytes().to_vec();
    b.extend([
        if mask { 5 } else { 2 },
        na as u8,
        nb as u8,
        d as u8,
        constants.len() as u8,
        g.gates.len() as u8,
    ]);
    for x in constants {
        b.extend(x.to_le_bytes())
    }
    for op in g.gates {
        b.extend(op)
    }
    b.extend(out);
    b
}
