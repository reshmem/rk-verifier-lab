//! Compiled block execution with a scratch bank owned by one machine.
use super::{Result, bad, block::load, decode, recognition::recognize};
use crate::{
    data_stack::StackEntry,
    verifier::{application::Plan, domain::MAX_STATE_WORDS},
};

pub struct Machine {
    pub plans: Vec<Plan>,
    scratch: Vec<u32>,
    pub(super) native: Vec<Option<Box<crate::field::Field>>>,
}
impl Machine {
    pub fn new(table: &[u8]) -> Result<Self> {
        Self::install(table, false)
    }
    pub fn install(table: &[u8], auto: bool) -> Result<Self> {
        let blocks = decode(table)?;
        let mut native = Vec::new();
        if auto {
            let mut src = table;
            for b in &blocks {
                let n = 10 + 4 * b.constants.len() + 3 * b.gates.len() + b.state_width;
                native.push(recognize(b, &src[..n]));
                src = &src[n..];
            }
        }
        let plans: Vec<_> = blocks.into_iter().map(Plan::compile).collect();
        let size = plans.iter().map(|p| p.slots).max().ok_or_else(bad)?;
        Ok(Self {
            plans,
            native,
            scratch: vec![0; size * 8],
        })
    }
    pub fn run(
        &mut self,
        id: usize,
        a: &[u8],
        b: &[u8],
        n: usize,
        m: usize,
        bits: u64,
    ) -> Result<StackEntry> {
        self.plans
            .get(id)
            .ok_or_else(bad)?
            .run(a, b, n, m, bits, &mut self.scratch)
    }
}
#[inline(always)]
fn red<const P: u32>(x: u64, p: u32) -> u32 {
    // For canonical operands, even a fused xy+z is strictly below p^2.
    if P == 2147483647 {
        let t = (x as u32 & P) + (x >> 31) as u32;
        t.min(t.wrapping_sub(P))
    } else if P == 2013265921 {
        // Reciprocal rounded down. Quotient underestimates by at most one.
        let q = ((x as u128 * ((1u128 << 64) / 2013265921)) >> 64) as u64;
        let t = (x - q * 2013265921) as u32;
        t.min(t.wrapping_sub(P))
    } else {
        (x % p as u64) as u32
    }
}
#[inline(always)]
fn minus(a: u32, b: u32, p: u32) -> u32 {
    let s = a + p - b;
    s.min(s.wrapping_sub(p))
}
impl Plan {
    pub(super) fn validate(&self, a: &[u8], b: &[u8], n: usize, m: usize) -> Result<()> {
        if self.accepts(a.len(), b.len(), n, m, self.virtuals) {
            Ok(())
        } else {
            Err(bad())
        }
    }
    fn run(
        &self,
        a: &[u8],
        b: &[u8],
        n: usize,
        m: usize,
        bits: u64,
        scratch: &mut [u32],
    ) -> Result<StackEntry> {
        self.validate(a, b, n, m)?;
        if m == 1 {
            self.dispatch::<1>(a, b, n, m, bits, scratch)
        } else if m <= 4 {
            self.dispatch::<4>(a, b, n, m, bits, scratch)
        } else {
            self.dispatch::<8>(a, b, n, m, bits, scratch)
        }
    }
    fn dispatch<const W: usize>(
        &self,
        a: &[u8],
        b: &[u8],
        n: usize,
        m: usize,
        bits: u64,
        scratch: &mut [u32],
    ) -> Result<StackEntry> {
        match self.modulus {
            2147483647 => self.kernel::<2147483647, W>(a, b, n, m, bits, scratch),
            2013265921 => self.kernel::<2013265921, W>(a, b, n, m, bits, scratch),
            _ => self.kernel::<0, W>(a, b, n, m, bits, scratch),
        }
    }
    fn kernel<const P: u32, const W: usize>(
        &self,
        a: &[u8],
        b: &[u8],
        n: usize,
        m: usize,
        bits: u64,
        scratch: &mut [u32],
    ) -> Result<StackEntry> {
        let p = if P == 0 { self.modulus } else { P };
        let init = self.initializes_state();
        let share = self.shares_right();
        let shared_a = self.shares_left();
        let mut out = StackEntry::from_elem(0u8, m * self.state_width * 4);
        let regs = &mut scratch.as_chunks_mut::<W>().0[..self.slots];
        regs[..self.first_gate].fill([0; W]);
        regs[1] = [1; W];
        let x = 3 + self.state_width;
        let y = x + self.left_width;
        for (i, &c) in self.constants.iter().enumerate() {
            regs[y + self.right_width + i] = [c; W]
        }
        for row in (0..m).step_by(W) {
            let lanes = W.min(m - row);
            regs[3..x].fill([0; W]);
            if init {
                load(
                    &mut regs[3..3 + self.left_width],
                    a,
                    row,
                    lanes,
                    1,
                    0,
                    shared_a,
                    p,
                )?;
            }
            for col in 0..n {
                regs[2] = [((bits >> (col & 63)) & 1) as u32; W];
                if !init {
                    load(&mut regs[x..y], a, row, lanes, n, col, shared_a, p)?;
                }
                load(
                    &mut regs[y..y + self.right_width],
                    b,
                    row,
                    lanes,
                    n,
                    col,
                    share,
                    p,
                )?;
                // V2 mask semantics specify a predicated state update. Validate
                // every factor before skipping, including an inactive column.
                if self.mask() && regs[2][0] == 0 {
                    continue;
                }
                for &[op, dst, l, r, c] in &self.ops {
                    let a = regs[l as usize];
                    let b = regs[r as usize];
                    let z = regs[c as usize];
                    let product = |i: usize| a[i] as u64 * b[i] as u64;
                    regs[dst as usize] = match op {
                        0 => std::array::from_fn(|i| {
                            let t = a[i] + b[i];
                            t.min(t.wrapping_sub(p))
                        }),
                        1 => std::array::from_fn(|i| minus(a[i], b[i], p)),
                        2 => std::array::from_fn(|i| red::<P>(product(i), p)),
                        3 => std::array::from_fn(|i| red::<P>(product(i) + z[i] as u64, p)),
                        4 => std::array::from_fn(|i| minus(z[i], red::<P>(product(i), p), p)),
                        _ => std::array::from_fn(|i| minus(red::<P>(product(i), p), z[i], p)),
                    };
                }
                let mut next = [[0; W]; MAX_STATE_WORDS];
                for (i, &id) in self.outputs.iter().enumerate() {
                    next[i] = regs[id as usize]
                }
                regs[3..x].copy_from_slice(&next[..self.state_width]);
            }
            for j in 0..lanes {
                for k in 0..self.state_width {
                    let z = ((row + j) * self.state_width + k) * 4;
                    out[z..z + 4].copy_from_slice(&regs[3 + k][j].to_le_bytes());
                }
            }
        }
        Ok(out)
    }
}
