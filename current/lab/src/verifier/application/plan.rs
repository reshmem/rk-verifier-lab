//! Allocate physical registers without changing the logical visit count.
use crate::verifier::domain::{Block, MAX_REGISTERS};
use smallvec::SmallVec;

#[derive(Debug)]
pub struct Plan {
    block: Block,
    // op, dst, lhs, rhs, addend. 3=xy+z, 4=z-xy, 5=xy-z
    pub(in crate::verifier) ops: Vec<[u8; 5]>,
    pub slots: usize,
    pub virtuals: usize,
    pub fused: usize,
}
impl Plan {
    pub(in crate::verifier) fn compile(mut b: Block) -> Self {
        let s = b.first_gate;
        let count = b.register_count();
        let mut uses = [0u16; MAX_REGISTERS];
        for &[_, l, r] in &b.gates {
            uses[l as usize] += 1;
            uses[r as usize] += 1;
        }
        for &z in &b.outputs {
            uses[z as usize] += 1;
        }
        let mut skip = [false; MAX_REGISTERS];
        let mut ir = Vec::with_capacity(b.gates.len());
        let mut fused = 0;
        for (i, &[op, l, r]) in b.gates.iter().enumerate() {
            let mut inst = [op, (s + i) as u8, l, r, 0];
            if op < 2 {
                for (x, y, form) in [(r, l, 4), (l, r, 5)] {
                    let t = x as usize;
                    if t >= s && uses[t] == 1 && b.gates[t - s][0] == 2 {
                        let [_, a, c] = b.gates[t - s];
                        inst = [if op == 0 { 3 } else { form }, (s + i) as u8, a, c, y];
                        skip[t] = true;
                        fused += 1;
                        break;
                    }
                }
            }
            ir.push(inst);
        }
        ir.retain(|g| !skip[g[1] as usize]);
        // Recompute intervals after sinking products into their sole consumer.
        let mut last = [0usize; MAX_REGISTERS];
        for (i, g) in ir.iter().enumerate() {
            for &x in &g[2..] {
                last[x as usize] = i;
            }
        }
        for &x in &b.outputs {
            last[x as usize] = ir.len();
        }
        let mut map: [u8; MAX_REGISTERS] = std::array::from_fn(|i| i as u8);
        let mut free = SmallVec::<[u8; 32]>::new();
        let mut slots = s;
        for (i, g) in ir.iter_mut().enumerate() {
            for x in &mut g[2..] {
                let v = *x as usize;
                *x = map[v];
                if v >= s && last[v] == i {
                    free.push(*x);
                    last[v] = usize::MAX;
                }
            }
            let id = free.pop().unwrap_or_else(|| {
                slots += 1;
                (slots - 1) as u8
            });
            map[g[1] as usize] = id;
            g[1] = id;
        }
        for x in &mut b.outputs {
            *x = map[*x as usize];
        }
        b.gates = Vec::new();
        b.compiled = true;
        Self {
            block: b,
            ops: ir,
            slots,
            virtuals: count,
            fused,
        }
    }
}
impl std::ops::Deref for Plan {
    type Target = Block;
    fn deref(&self) -> &Block {
        &self.block
    }
}
