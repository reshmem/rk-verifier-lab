//! Binary DAG experiment. Called from the live verifier at each interpolation.
//! The transcript and all other verification phases stay upstream.
use om_field::K;
use std::cell::RefCell;
thread_local! {static STATE:RefCell<State>=RefCell::new(State::default());}
#[derive(Default)]
struct State {
    mode: u8,
    sizes: Vec<usize>,
    plans: Vec<Plan>,
    count: usize,
    work: usize,
    trace: Vec<u8>,
    check: bool,
}
struct Plan {
    n: usize,
    weights: Vec<K>,
    gates: Vec<[u16; 3]>,
    recognized: bool,
}
fn gates(n: usize) -> Vec<[u16; 3]> {
    // 0,1,r, samples, nodes, inverse denominators, then implicit destinations.
    let mut g = vec![];
    let mut node = |op: usize, x: usize, y: usize| {
        g.push([op as u16, x as u16, y as u16]);
        2 + 3 * n + g.len()
    };
    let t: Vec<_> = (0..n).map(|j| node(0, 2, 3 + n + j)).collect();
    let mut acc = 0;
    for i in 0..n {
        let mut term = node(1, 3 + i, 3 + 2 * n + i);
        for (j, &x) in t.iter().enumerate() {
            if i != j {
                term = node(1, term, x)
            }
        }
        acc = node(0, acc, term);
    }
    g
}
pub fn source(sizes: &[usize]) -> Vec<u8> {
    let mut code = vec![];
    for &n in sizes {
        assert!((1..=64).contains(&n));
        code.push(n as u8);
        for i in 0..n {
            let mut den = K::ONE;
            for j in 0..n {
                if i != j {
                    den *= K::t(i as u128) + K::t(j as u128)
                }
            }
            code.extend((K::ONE / den).to_bytes());
        }
        let g = gates(n);
        code.extend((g.len() as u16).to_le_bytes());
        for [op, a, b] in g {
            code.push(op as u8);
            code.extend(a.to_le_bytes());
            code.extend(b.to_le_bytes());
        }
    }
    code
}
pub fn begin(mode: u8, mut code: &[u8], check: bool) {
    let mut state = State {
        mode,
        check,
        ..Default::default()
    };
    // This adapter accepts only the local compiler's trusted dictionary.
    while !code.is_empty() {
        let n = code[0] as usize;
        assert!((1..=64).contains(&n));
        code = &code[1..];
        let weights = code[..16 * n]
            .chunks_exact(16)
            .map(|v| K::from_bytes(v.try_into().unwrap()))
            .collect();
        code = &code[16 * n..];
        let k = u16::from_le_bytes(code[..2].try_into().unwrap()) as usize;
        code = &code[2..];
        assert!((1..=5000).contains(&k));
        let mut g = Vec::with_capacity(k);
        for (i, z) in code[..5 * k].chunks_exact(5).enumerate() {
            let a = u16::from_le_bytes([z[1], z[2]]);
            let b = u16::from_le_bytes([z[3], z[4]]);
            assert!(z[0] <= 1 && (a.max(b) as usize) < 3 + 3 * n + i);
            g.push([z[0] as u16, a, b]);
        }
        let recognized = mode == 3 && g == gates(n);
        state.plans.push(Plan {
            n,
            weights,
            gates: g,
            recognized,
        });
        code = &code[5 * k..];
    }
    STATE.with(|s| *s.borrow_mut() = state)
}
pub fn trace() -> Vec<u8> {
    STATE.with(|s| std::mem::take(&mut s.borrow_mut().trace))
}
pub fn end() -> (Vec<usize>, usize, usize) {
    STATE.with(|s| {
        let v = s.take();
        (v.sizes, v.count, v.work)
    })
}
pub fn evaluate(y: &[K], r: K) -> K {
    STATE.with(|s| {
        let mut v = s.borrow_mut();
        if v.mode == 0 {
            return super::sumcheck::original(y, r);
        }
        let n = y.len();
        v.count += 1;
        if v.mode == 1 {
            if !v.sizes.contains(&n) {
                v.sizes.push(n)
            }
            let out = super::sumcheck::original(y, r);
            v.trace.push(n as u8);
            v.trace.extend(r.to_bytes());
            for z in y {
                v.trace.extend(z.to_bytes());
            }
            v.trace.extend(out.to_bytes());
            return out;
        }
        let i = v
            .plans
            .iter()
            .position(|p| p.n == n)
            .expect("unknown interpolation size");
        v.work += v.plans[i].gates.len();
        let p = &v.plans[i];
        let a = if p.recognized {
            let mut prefix = [K::ONE; 65];
            for j in 0..n {
                prefix[j + 1] = prefix[j] * (r + K::t(j as u128))
            }
            let (mut out, mut suffix) = (K::ZERO, K::ONE);
            for j in (0..n).rev() {
                out += y[j] * p.weights[j] * prefix[j] * suffix;
                suffix *= r + K::t(j as u128);
            }
            out
        } else {
            let mut regs = Vec::with_capacity(3 + n * 3 + p.gates.len());
            regs.extend([K::ZERO, K::ONE, r]);
            regs.extend_from_slice(y);
            regs.extend((0..n).map(|j| K::t(j as u128)));
            regs.extend_from_slice(&p.weights);
            for &[op, a, b] in &p.gates {
                let (x, z) = (regs[a as usize], regs[b as usize]);
                regs.push(if op == 0 { x + z } else { x * z });
            }
            *regs.last().unwrap()
        };
        if v.check {
            assert_eq!(a, super::sumcheck::original(y, r))
        }
        a
    })
}
