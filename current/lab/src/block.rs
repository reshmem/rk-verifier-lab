//! Experimental bounded arithmetic block interpreter. No consensus gas schedule.
use crate::TxScriptError;
fn bad() -> TxScriptError {
    TxScriptError::InvalidState("invalid arithmetic block".into())
}
type Result<T> = std::result::Result<T, TxScriptError>;

#[derive(Debug)]
pub struct Block {
    p: u32,
    flags: u8,
    a: usize,
    b: usize,
    d: usize,
    constants: Vec<u32>,
    gates: Vec<[u8; 3]>,
    outputs: Vec<u8>,
    start: usize,
}
fn word(a: &[u8]) -> u32 {
    u32::from_le_bytes(a.try_into().unwrap())
}
pub fn decode(mut src: &[u8]) -> Result<Vec<Block>> {
    let mut v = Vec::new();
    while !src.is_empty() {
        if src.len() < 10 || v.len() >= 256 {
            return Err(bad());
        }
        let p = word(&src[..4]);
        let flags = src[4];
        let [a, b, d, c, k] = std::array::from_fn(|i| src[5 + i] as usize);
        let start = 3 + d + a + b + c;
        let size = 10 + 4 * c + 3 * k + d;
        if !(3..=0x7fffffff).contains(&p)
            || flags > 15
            || a == 0
            || b == 0
            || d == 0
            || d > 16
            || (flags & 1 != 0 && a > d)
            || start + k > 256
            || size > src.len()
        {
            return Err(bad());
        }
        let constants: Vec<_> = src[10..10 + 4 * c].chunks_exact(4).map(word).collect();
        if constants.iter().any(|&x| x >= p) {
            return Err(bad());
        }
        let mut gates = Vec::with_capacity(k);
        for (i, g) in src[10 + 4 * c..size - d].chunks_exact(3).enumerate() {
            if g[0] > 2 || g[1] as usize >= start + i || g[2] as usize >= start + i {
                return Err(bad());
            }
            gates.push([g[0], g[1], g[2]]);
        }
        let outputs = src[size - d..size].to_vec();
        if outputs.iter().any(|&i| i as usize >= start + k) {
            return Err(bad());
        }
        v.push(Block {
            p,
            flags,
            a,
            b,
            d,
            constants,
            gates,
            outputs,
            start,
        });
        src = &src[size..];
    }
    Ok(v)
}
impl Block {
    pub fn mask(&self) -> bool {
        self.flags & 4 != 0
    }
    pub fn run(&self, a: &[u8], b: &[u8], n: usize, m: usize, bits: u64) -> Result<Vec<u8>> {
        if (self.mask() && n > 63)
            || n == 0
            || m == 0
            || n > 1000000
            || m > 1000000
            || n > 1_000_000 / m
            || 4 * m * self.d > 1000000
            || n * m * (self.start + self.gates.len()) > 32000000
        {
            return Err(bad());
        }
        let init = self.flags & 1 != 0;
        let share = self.flags & 2 != 0;
        let shared_a = self.flags & 8 != 0;
        if a.len() != 4 * self.a * (if shared_a { 1 } else { m }) * (if init { 1 } else { n })
            || b.len() != 4 * self.b * n * (if share { 1 } else { m })
        {
            return Err(bad());
        }
        if m == 1 {
            self.dispatch::<1>(a, b, n, m, bits)
        } else if m <= 4 {
            self.dispatch::<4>(a, b, n, m, bits)
        } else {
            self.dispatch::<8>(a, b, n, m, bits)
        }
    }
    fn dispatch<const W: usize>(
        &self,
        a: &[u8],
        b: &[u8],
        n: usize,
        m: usize,
        bits: u64,
    ) -> Result<Vec<u8>> {
        match self.p {
            2147483647 => self.kernel::<2147483647, W>(a, b, n, m, bits),
            2013265921 => self.kernel::<2013265921, W>(a, b, n, m, bits),
            _ => self.kernel::<0, W>(a, b, n, m, bits),
        }
    }
    fn kernel<const P: u32, const W: usize>(
        &self,
        a: &[u8],
        b: &[u8],
        n: usize,
        m: usize,
        bits: u64,
    ) -> Result<Vec<u8>> {
        let p = if P == 0 { self.p } else { P };
        let init = self.flags & 1 != 0;
        let share = self.flags & 2 != 0;
        let shared_a = self.flags & 8 != 0;
        let mut out = vec![0u8; m * self.d * 4];
        let mut regs = vec![[0u32; W]; self.start + self.gates.len()];
        regs[1] = [1; W];
        let x = 3 + self.d;
        let y = x + self.a;
        for (i, &c) in self.constants.iter().enumerate() {
            regs[y + self.b + i] = [c; W]
        }
        for row in (0..m).step_by(W) {
            let lanes = W.min(m - row);
            regs[3..x].fill([0; W]);
            if init {
                load(&mut regs[3..3 + self.a], a, row, lanes, 1, 0, shared_a, p)?;
            }
            for col in 0..n {
                regs[2] = [((bits >> (col & 63)) & 1) as u32; W];
                if !init {
                    load(&mut regs[x..y], a, row, lanes, n, col, shared_a, p)?;
                }
                load(&mut regs[y..y + self.b], b, row, lanes, n, col, share, p)?;
                for (index, &[op, l, r]) in self.gates.iter().enumerate() {
                    let left: [u32; W] = regs[l as usize];
                    let right = regs[r as usize];
                    let dst = &mut regs[self.start + index];
                    *dst = match op {
                        0 => std::array::from_fn(|j| {
                            let s = left[j] + right[j];
                            s.min(s.wrapping_sub(p))
                        }),
                        1 => std::array::from_fn(|j| {
                            let s = left[j] + p - right[j];
                            s.min(s.wrapping_sub(p))
                        }),
                        _ => std::array::from_fn(|j| {
                            ((left[j] as u64 * right[j] as u64) % p as u64) as u32
                        }),
                    };
                }
                let mut next = [[0; W]; 16];
                for (i, &id) in self.outputs.iter().enumerate() {
                    next[i] = regs[id as usize]
                }
                regs[3..x].copy_from_slice(&next[..self.d]);
            }
            for j in 0..lanes {
                for k in 0..self.d {
                    let z = ((row + j) * self.d + k) * 4;
                    out[z..z + 4].copy_from_slice(&regs[3 + k][j].to_le_bytes());
                }
            }
        }
        Ok(out)
    }
}
fn load<const W: usize>(
    r: &mut [[u32; W]],
    data: &[u8],
    row: usize,
    lanes: usize,
    n: usize,
    col: usize,
    share: bool,
    p: u32,
) -> Result<()> {
    let stride = r.len();
    for (k, v) in r.iter_mut().enumerate() {
        for j in 0..(if share { 1 } else { lanes }) {
            let pos = (((if share { 0 } else { row + j }) * n + col) * stride + k) * 4;
            let val = word(&data[pos..pos + 4]);
            if val >= p {
                return Err(bad());
            }
            v[j] = val;
        }
        if share {
            *v = [v[0]; W]
        }
    }
    Ok(())
}

#[path = "fast.rs"]
pub mod fast;

#[path = "reference.rs"]
pub(crate) mod reference;
