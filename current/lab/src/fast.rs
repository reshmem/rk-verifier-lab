//! V2. Compile a validated dictionary into a compact physical register file.
//! The script owns one reusable scratch bank. No pointers escape a region.
use super::*;
use crate::{
    MAX_SCRIPT_ELEMENT_SIZE as LIMIT,
    data_stack::{Stack, StackEntry, deserialize_i64},
};
use smallvec::SmallVec;

#[derive(Debug)]
pub struct Plan {
    block: Block,
    // op, dst, lhs, rhs, addend. 3=xy+z, 4=z-xy, 5=xy-z
    ops: Vec<[u8; 5]>,
    pub slots: usize,
    pub virtuals: usize,
    pub fused: usize,
}
impl Plan {
    fn compile(mut b: Block) -> Self {
        let s = b.start;
        let count = s + b.gates.len();
        let mut uses = [0u16; 256];
        for &[_, l, r] in &b.gates {
            uses[l as usize] += 1;
            uses[r as usize] += 1;
        }
        for &z in &b.outputs {
            uses[z as usize] += 1;
        }
        let mut skip = [false; 256];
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
        let mut last = [0usize; 256];
        for (i, g) in ir.iter().enumerate() {
            for &x in &g[2..] {
                last[x as usize] = i;
            }
        }
        for &x in &b.outputs {
            last[x as usize] = ir.len();
        }
        let mut map: [u8; 256] = std::array::from_fn(|i| i as u8);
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
        Self {
            block: b,
            ops: ir,
            slots,
            virtuals: count,
            fused,
        }
    }
}
pub struct Machine {
    pub plans: Vec<Plan>,
    scratch: Vec<u32>,
    native: Vec<Option<Box<crate::field::Field>>>,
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
                let n = 10 + 4 * b.constants.len() + 3 * b.gates.len() + b.d;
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
impl std::ops::Deref for Plan {
    type Target = Block;
    fn deref(&self) -> &Block {
        &self.block
    }
}
impl Plan {
    fn validate(&self, a: &[u8], b: &[u8], n: usize, m: usize) -> Result<()> {
        if (self.mask() && n > 63)
            || n == 0
            || m == 0
            || n > 1000000
            || m > 1000000
            || n > 1_000_000 / m
            || 4 * m * self.d > 1000000
            || n * m * (self.virtuals) > 32000000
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
        Ok(())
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
        match self.p {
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
        let p = if P == 0 { self.p } else { P };
        let init = self.flags & 1 != 0;
        let share = self.flags & 2 != 0;
        let shared_a = self.flags & 8 != 0;
        let mut out = StackEntry::from_elem(0u8, m * self.d * 4);
        let regs = &mut scratch.as_chunks_mut::<W>().0[..self.slots];
        regs[..self.start].fill([0; W]);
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

// Region bytecode uses single-assignment buffer registers. 128..255 read
// host stack entries by depth. Earlier computed values have ids 0..127.
fn take<'a>(s: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (h, t) = s.split_at_checked(n).ok_or_else(bad)?;
    *s = t;
    Ok(h)
}
fn byte(s: &mut &[u8]) -> Result<u8> {
    Ok(take(s, 1)?[0])
}
fn nat(s: &mut &[u8]) -> Result<usize> {
    let mut v = 0;
    for i in 0..3 {
        let x = byte(s)?;
        v |= ((x & 127) as usize) << (7 * i);
        if x < 128 {
            return Ok(v);
        }
    }
    Err(bad())
}
enum Value<'a> {
    Owned(StackEntry),
    View(&'a [u8]),
    Dead,
}
impl<'a> Value<'a> {
    fn read<'b>(id: u8, regs: &'b [Self], st: &'b Stack) -> Result<&'b [u8]> {
        if id >= 128 {
            return st
                .get(st.len().checked_sub(id as usize - 127).ok_or_else(bad)?)
                .map(|x| &x[..])
                .ok_or_else(bad);
        }
        Ok(match regs.get(id as usize).ok_or_else(bad)? {
            Self::Owned(x) => x.as_slice(),
            Self::View(x) => x,
            Self::Dead => return Err(bad()),
        })
    }
}
pub(crate) fn indexed<const W: usize>(
    src: &[u8],
    idx: &[u8],
    width: usize,
    narrow: bool,
) -> Result<StackEntry> {
    let stride = if narrow { 1 } else { 2 };
    let w = if W == 0 { width } else { W };
    if w == 0
        || w > LIMIT
        || src.len() % w != 0
        || idx.is_empty()
        || idx.len() % stride != 0
        || idx.len() / stride > LIMIT / w
    {
        return Err(bad());
    }
    let mut v = StackEntry::with_capacity(idx.len() / stride * w);
    for pair in idx.chunks_exact(stride) {
        let i = if narrow {
            if pair[0] == 255 {
                u16::MAX
            } else {
                pair[0] as u16
            }
        } else {
            u16::from_le_bytes([pair[0], pair[1]])
        };
        if i == u16::MAX {
            v.resize(v.len() + w, 0)
        } else {
            if i as usize >= src.len() / w {
                return Err(bad());
            }
            let off = i as usize * w;
            v.extend_from_slice(src.get(off..off + w).ok_or_else(bad)?)
        }
    }
    Ok(v)
}
impl Machine {
    pub(crate) fn region(
        &mut self,
        mut s: &[u8],
        st: &mut Stack,
        payload: &[u8],
        control: Option<&crate::field::Field>,
        work: &mut crate::fusion::Work,
    ) -> Result<()> {
        work.guard(s.len())?;
        let pop = byte(&mut s)? as usize;
        let nout = byte(&mut s)? as usize;
        if pop > st.len() || nout > s.len() {
            return Err(bad());
        }
        let (mut code, outputs) = s.split_at(s.len() - nout);
        let mut regs = SmallVec::<[Value; 16]>::new();
        let mut budget = 16 * LIMIT;
        while !code.is_empty() {
            if regs.len() >= 128 {
                return Err(bad());
            }
            let flags = byte(&mut code)?;
            let op = flags & 63;
            let ids = code;
            if (op < 2 && flags >= 64) || (op == 2 && flags >= 128) {
                return Err(bad());
            }
            // An owned left operand with no other readers can grow in place.
            let reuse = if op == 3 && flags & 64 != 0 && ids.len() >= 2 && ids[0] != ids[1] {
                let src = regs.get_mut(ids[0] as usize).ok_or_else(bad)?;
                if matches!(src, Value::Owned(_)) {
                    Some(std::mem::replace(src, Value::Dead))
                } else {
                    None
                }
            } else {
                None
            };
            let get = |c: &mut &[u8]| Value::read(byte(c)?, &regs, st);
            let val = match op {
                0 => {
                    let n = nat(&mut code)?;
                    Value::View(take(&mut code, n)?)
                }
                1 => {
                    let a = nat(&mut code)?;
                    let n = nat(&mut code)?;
                    Value::View(payload.get(a..a + n).ok_or_else(bad)?)
                }
                2 => {
                    let x = get(&mut code)?;
                    let a = nat(&mut code)?;
                    let n = nat(&mut code)?;
                    Value::Owned(StackEntry::from_slice(x.get(a..a + n).ok_or_else(bad)?))
                }
                3 if reuse.is_some() => {
                    let Some(Value::Owned(mut x)) = reuse else {
                        return Err(bad());
                    };
                    byte(&mut code)?;
                    let b = get(&mut code)?;
                    if x.len() + b.len() > LIMIT {
                        return Err(bad());
                    }
                    x.extend_from_slice(b);
                    Value::Owned(x)
                }
                3 => {
                    let a = get(&mut code)?;
                    let b = get(&mut code)?;
                    if a.len() + b.len() > LIMIT {
                        return Err(bad());
                    }
                    let mut x = StackEntry::with_capacity(a.len() + b.len());
                    x.extend_from_slice(a);
                    x.extend_from_slice(b);
                    Value::Owned(x)
                }
                4 | 5 => {
                    let x = get(&mut code)?;
                    let y = get(&mut code)?;
                    let w = nat(&mut code)?;
                    work.read(y.len() / if op == 5 { 1 } else { 2 }, w)?;
                    Value::Owned(match w {
                        4 => indexed::<4>(x, y, w, op == 5)?,
                        8 => indexed::<8>(x, y, w, op == 5)?,
                        16 => indexed::<16>(x, y, w, op == 5)?,
                        _ => indexed::<0>(x, y, w, op == 5)?,
                    })
                }
                16..=63 => {
                    let id = (op - 16) as usize;
                    let a = get(&mut code)?;
                    let b = get(&mut code)?;
                    let n = nat(&mut code)?;
                    let m = nat(&mut code)?;
                    let mask = self.plans.get(id).ok_or_else(bad)?.mask();
                    let (q, lo) = if mask {
                        let q =
                            u64::try_from(deserialize_i64(get(&mut code)?)?).map_err(|_| bad())?;
                        let lo = nat(&mut code)?;
                        if n + lo > 63 || q >> (n + lo) != 0 {
                            return Err(bad());
                        }
                        (q, lo)
                    } else {
                        (0, 0)
                    };
                    let plan = &self.plans[id];
                    plan.validate(a, b, n, m)?;
                    work.vector(a.len(), b.len(), n, m, mask)?;
                    work.guard(n * m * plan.virtuals)?;
                    let matched = self.native.get(id).and_then(|x| x.as_deref());
                    if matched.is_some() {
                        work.hits += 1;
                    }
                    let native = |f: &crate::field::Field| {
                        if mask {
                            f.bit_product(a, b, q, lo as u32, n, m)
                        } else {
                            f.dot(a, b, n, m)
                        }
                    };
                    Value::Owned(if let Some(f) = control {
                        native(f)?.into()
                    } else if let Some(out) = matched.and_then(|f| native(f).ok()) {
                        out.into()
                    } else {
                        // Only the bytecode evaluator defines a rejection.
                        // Reuse the debit above, including on a native error.
                        self.run(id, a, b, n, m, q >> lo)?
                    })
                }
                _ => return Err(bad()),
            };
            let len = match &val {
                Value::Owned(x) => x.len(),
                Value::View(x) => x.len(),
                Value::Dead => return Err(bad()),
            };
            if len > LIMIT {
                return Err(bad());
            }
            budget = budget.checked_sub(len).ok_or_else(bad)?;
            for i in 0..2 {
                if flags & (64 << i) != 0 {
                    let id = *ids.get(i).ok_or_else(bad)?;
                    *regs.get_mut(id as usize).ok_or_else(bad)? = Value::Dead;
                }
            }
            regs.push(val);
        }
        // Export only the changed suffix. Intermediate values never enter the VM stack.
        let mut out = SmallVec::<[StackEntry; 8]>::new();
        for (i, &id) in outputs.iter().enumerate() {
            let x = Value::read(id, &regs, st)?;
            budget = budget.checked_sub(x.len()).ok_or_else(bad)?;
            if id < 128
                && !outputs[i + 1..].contains(&id)
                && matches!(regs[id as usize], Value::Owned(_))
            {
                if let Value::Owned(v) = std::mem::replace(&mut regs[id as usize], Value::View(&[]))
                {
                    out.push(v);
                }
            } else {
                out.push(StackEntry::from_slice(x))
            }
        }
        for _ in 0..pop {
            st.pop()?;
        }
        for x in out {
            st.push(x)?;
        }
        Ok(())
    }
}

// A match consumes the complete descriptor, including wiring, outputs, flags
// and constants. Rebuild the field from the matched algebra, independent of
// changes in the host scalar field. Unrecognized programs stay interpreted.
fn recognize(b: &Block, desc: &[u8]) -> Option<Box<crate::field::Field>> {
    let p = b.p;
    if !matches!(p, 2147483647 | 2013265921 | 2130706433)
        || ![1, 2, 4].contains(&b.a)
        || ![1, 2, 4].contains(&b.b)
        || b.d != b.a.max(b.b)
    {
        return None;
    }
    for tower in [true, false] {
        if !tower && (p == 2147483647 || b.a == 2 || b.b == 2) {
            continue;
        }
        if crate::templates::program(p, tower, b.a, b.b, b.mask(), true) != desc {
            continue;
        }
        let mut levels = vec![];
        let mut level = |degree: u8, c: &[u32]| {
            levels.push(degree);
            for x in c {
                levels.extend(x.to_le_bytes())
            }
        };
        let nr = match p {
            2147483647 => p - 1,
            2130706433 => 3,
            _ => p - 11,
        };
        if tower {
            level(2, &[nr, 0]);
            level(2, &[if p == 2147483647 { 2 } else { 0 }, 1, 0, 0]);
        } else {
            level(4, &[nr, 0, 0, 0]);
        }
        return crate::field::Field::define(&p.to_le_bytes(), &levels)
            .ok()
            .map(Box::new);
    }
    None
}
