//! Runtime superinstructions on the original wire format. No cache, new opcodes
//! or proof-dependent translation. Unmatched instructions use the ordinary parser.
use super::*;
use crate::field::VecOp;
use crate::opcodes::{GATHER_FIXED_UNITS, GATHER_PER_ELEMENT_UNITS};
fn bad() -> TxScriptError {
    TxScriptError::InvalidState("invalid fused operand".into())
}
type R<T> = Result<T, TxScriptError>;
#[derive(Debug, Clone, Copy)]
pub struct Work {
    binary: u8,
    pub used: u64,
    pub limit: u64,
    pub calls: u64,
    pub hits: u64,
    pub groups: u64,
    pub reads: u64,
    pub reference: bool,
    pub(crate) control: bool,
    pub auto: bool,
    pub fuse: bool,
    pub physical: u64,
}
impl Default for Work {
    fn default() -> Self {
        Self {
            limit: 1 << 36,
            binary: 0,
            used: 0,
            calls: 0,
            hits: 0,
            groups: 0,
            reads: 0,
            reference: true,
            control: false,
            auto: false,
            fuse: false,
            physical: 0,
        }
    }
}
impl Work {
    // Common vector budget, separate from host ScriptUnits. Applies identically to
    // recognized and interpreted forms. All arithmetic is bounded before dispatch.
    fn debit(&mut self, n: u64) -> R<()> {
        let v = self.used.checked_add(n).ok_or_else(bad)?;
        if v > self.limit {
            return Err(TxScriptError::InvalidState("vector budget".into()));
        }
        self.used = v;
        Ok(())
    }
    pub(crate) fn vector(&mut self, a: usize, b: usize, n: usize, m: usize, mask: bool) -> R<()> {
        if n == 0
            || m == 0
            || n > 1_000_000
            || m > 1_000_000
            || a > MAX_SCRIPT_ELEMENT_SIZE
            || b > MAX_SCRIPT_ELEMENT_SIZE
        {
            return Err(bad());
        }
        // Counts can reach 10^6 each before the host field validates shape.
        let pairs = n as u64 * m as u64;
        let left = (a as u64).div_ceil(if mask { m as u64 } else { pairs });
        let right = (b as u64).div_ceil(if mask { pairs } else { n as u64 });
        let w = left.max(right).div_ceil(4);
        let cost = pairs
            .checked_mul(w)
            .and_then(|x| x.checked_mul(w))
            .and_then(|x| x.checked_add((a + b + 32) as u64))
            .ok_or_else(bad)?;
        self.debit(cost)?;
        self.calls += 1;
        Ok(())
    }
    pub(crate) fn read(&mut self, count: usize, width: usize) -> R<()> {
        if width == 0 || count == 0 || count > MAX_SCRIPT_ELEMENT_SIZE / width {
            return Err(bad());
        }
        self.debit((32 + count * (width + 2)) as u64)?;
        self.reads += 1;
        Ok(())
    }
    pub(crate) fn guard(&mut self, cost: usize) -> R<()> {
        self.physical = self.physical.checked_add(cost as u64).ok_or_else(bad)?;
        if self.physical > 1 << 32 {
            return Err(bad());
        }
        Ok(())
    }
}
// Non-negative literals up to four bytes. The pinned host accepts padding.
fn literal(s: &[u8]) -> Option<(usize, usize)> {
    match *s.first()? {
        0 => Some((0, 1)),
        b @ 81..=96 => Some(((b - 80) as usize, 1)),
        k @ 1..=4 => {
            let raw = s.get(1..=k as usize)?;
            if raw.last()? & 128 != 0 {
                return None;
            }
            Some((
                raw.iter().rev().fold(0, |v, &b| v * 256 + b as usize),
                k as usize + 1,
            ))
        }
        _ => None,
    }
}
impl<'a, T: VerifiableTransaction, Reused: SigHashReusedValues> TxScriptEngine<'a, T, Reused> {
    /// Only the measurement build can select a different execution path.
    #[cfg(feature = "lab-bench")]
    pub fn bench_mode(&mut self, mode: &str, limit: u64) {
        self.work.control = mode == "ross_region";
        self.work.reference = !matches!(
            mode,
            "ross"
                | "transparent"
                | "binary_native"
                | "v2"
                | "v2_fused"
                | "auto"
                | "v3"
                | "direct"
                | "ross_region"
        );
        self.work.fuse = matches!(
            mode,
            "binary_native" | "transparent" | "v3" | "direct" | "v2_fused"
        );
        self.work.auto = matches!(mode, "binary_native" | "v3" | "direct" | "auto");
        self.work.limit = limit;
    }
    #[cfg(feature = "lab-bench")]
    pub fn bench_guard_used(&mut self, used: u64) {
        self.work.physical = used;
    }
    pub fn bench_work(&self) -> Work {
        self.work
    }
    fn fuse(&mut self, s: &[u8]) -> R<usize> {
        let Some((u, i)) = literal(s) else {
            return Ok(0);
        };
        let mut tag = s.get(i).copied().unwrap_or(255);
        let mut end = i;
        let (mut v, mut z) = (0, 0);
        let mut pushes = 1;
        if !matches!(tag, 0x79 | 0x7a | 0xe8) {
            let Some((b, j)) = literal(&s[i..]) else {
                return Ok(0);
            };
            v = b;
            end += j;
            pushes = 2;
            tag = s.get(end).copied().unwrap_or(255);
            if !matches!(tag, 0xb8 | 0x7f | 0xe1) {
                let Some((c, k)) = literal(&s[end..]) else {
                    return Ok(0);
                };
                z = c;
                end += k;
                pushes = 3;
                tag = s.get(end).copied().unwrap_or(255);
                if tag != 0xea {
                    return Ok(0);
                }
            }
        }
        if self.dstack.len() + self.astack.len() + pushes > MAX_STACK_SIZE {
            return Ok(0);
        }
        if self.num_ops >= MAX_OPS_PER_SCRIPT {
            return Ok(0);
        }
        // A failed match must leave even partially consumed operands and
        // charges to the original opcodes. Stage only counters, never the stack.
        if tag == 0x7a {
            if u >= self.dstack.len() {
                return Ok(0);
            }
            self.dstack.roll(u)?;
        } else {
            let mut work = self.work;
            let mut meter = self.runtime_resource_meter.clone();
            let Ok((pop, value)) = self.fused_output(tag, u, v, z, &mut work, &mut meter) else {
                return Ok(0);
            };
            if value.len() > MAX_SCRIPT_ELEMENT_SIZE {
                return Ok(0);
            }
            self.work = work;
            self.runtime_resource_meter = meter;
            for _ in 0..pop {
                self.dstack.pop()?;
            }
            self.dstack.push(value)?;
        }
        self.num_ops += 1;
        self.work.groups += 1;
        // This charge runs after the stack write, including on underfunding.
        let pushed = self.pop_pushed_bytes();
        self.runtime_resource_meter
            .charge_newly_pushed_bytes(pushed)?;
        Ok(end + 1)
    }

    fn fused_output(
        &self,
        tag: u8,
        u: usize,
        v: usize,
        z: usize,
        work: &mut Work,
        meter: &mut runtime_resource_meter::RuntimeResourceMeter,
    ) -> R<(usize, StackEntry)> {
        let at = |i: usize| self.dstack.iter().rev().nth(i).ok_or_else(bad);
        Ok(match tag {
            0x79 => (0, at(u)?.clone()),
            0xb8 => {
                let ScriptSource::TxInput { tx, .. } = self.script_source else {
                    return Err(bad());
                };
                if v.saturating_sub(u) > MAX_SCRIPT_ELEMENT_SIZE {
                    return Err(bad());
                }
                (
                    0,
                    StackEntry::from_slice(tx.tx().payload.get(u..v).ok_or_else(bad)?),
                )
            }
            0x7f => (1, StackEntry::from_slice(at(0)?.get(u..v).ok_or_else(bad)?)),
            0xe8 => {
                let indices = at(0)?;
                let x = at(1)?;
                let count = indices.len() / 2;
                work.read(count, u)?;
                meter.consume_script_units(ScriptUnits(
                    GATHER_FIXED_UNITS + GATHER_PER_ELEMENT_UNITS * count as u64,
                ))?;
                (2, block::fast::indexed::<0>(x, indices, u, false)?)
            }
            0xe1 | 0xea => {
                let mask = tag == 0xea;
                let (n, m) = if mask { (v, z) } else { (u, v) };
                let q = if mask {
                    if u >= 63 {
                        return Err(bad());
                    }
                    let q = crate::data_stack::deserialize_i64(at(0)?)?;
                    u64::try_from(q).map_err(|_| bad())?
                } else {
                    0
                };
                let depth = usize::from(mask);
                let b = at(depth)?;
                let a = at(depth + 1)?;
                work.vector(a.len(), b.len(), n, m, mask)?;
                let op = if mask { VecOp::BitProduct } else { VecOp::Dot };
                let units = self.field.as_ref().ok_or_else(bad)?.vec_units(
                    op,
                    &[a.len(), b.len()],
                    &[n, m],
                )?;
                meter.consume_script_units(ScriptUnits(units))?;
                let f = self.field.as_ref().ok_or_else(bad)?;
                let out = if work.binary != 0 {
                    let pairs = m.checked_mul(n).ok_or_else(bad)?;
                    let na = if mask { m } else { pairs };
                    let nb = if mask { pairs } else { n };
                    let wa = a.len() / na;
                    let wb = b.len() / nb;
                    let bits = if mask {
                        if u + n > 63 || q >> (u + n) != 0 {
                            return Err(bad());
                        }
                        Some(q >> u)
                    } else {
                        None
                    };
                    if wa * na != a.len() || wb * nb != b.len() {
                        return Err(bad());
                    }
                    match (work.binary, wa, wb) {
                        (1, 16, 16) => {
                            work.hits += 1;
                            binary::<u128>(a, b, n, m, wa, wb, bits)
                        }
                        (2, 8 | 24, 8 | 24) => {
                            work.hits += 1;
                            binary::<[u64; 3]>(a, b, n, m, wa, wb, bits)
                        }
                        _ if mask => f.bit_product(a, b, q, u as u32, n, m)?,
                        _ => f.dot(a, b, n, m)?,
                    }
                } else if mask {
                    f.bit_product(a, b, q, u as u32, n, m)?
                } else {
                    f.dot(a, b, n, m)?
                };
                (2 + depth, out.into())
            }
            _ => return Err(bad()),
        })
    }
    pub(super) fn execute_fused(&mut self, script: &[u8]) -> R<()> {
        let mut it = script.iter();
        while !it.as_slice().is_empty() {
            let used = if self.is_executing() {
                self.fuse(it.as_slice())?
            } else {
                0
            };
            if used > 0 {
                it = it.as_slice()[used..].iter();
            } else {
                let op = deserialize_next_opcode(&mut it).ok_or_else(bad)??;
                if op.is_disabled() {
                    return Err(TxScriptError::OpcodeDisabled(format!("{op:?}")));
                }
                if op.always_illegal() {
                    return Err(TxScriptError::OpcodeReserved(format!("{op:?}")));
                }
                self.execute_opcode(op)?;
            }
            let n = self.dstack.len() + self.astack.len();
            if n > MAX_STACK_SIZE {
                return Err(TxScriptError::StackSizeExceeded(n, MAX_STACK_SIZE));
            }
        }
        Ok(())
    }
}

// Additional binary-field experiment on the original OpFieldDefine wire format.
// Literal descriptors only. Any unhandled width falls through to Ross.
impl Work {
    pub(crate) fn define(&mut self, p: &[u8], desc: &[u8]) {
        self.binary = 0;
        if !self.auto || p != [2] {
            return;
        }
        if desc == [&[128, 0x87][..], &[0u8; 15]].concat() {
            self.binary = 1
        } else if desc
            == [
                &[64, 0x1b][..],
                &[0; 7],
                &[3],
                &1u64.to_le_bytes(),
                &1u64.to_le_bytes(),
                &[0; 8],
            ]
            .concat()
        {
            self.binary = 2
        }
    }
}
trait Elem: Copy + Default {
    fn read(x: &[u8]) -> Self;
    fn append(self, v: &mut Vec<u8>, w: usize);
    fn mul(self, y: Self) -> Self;
    fn add(self, y: Self) -> Self;
}
impl Elem for u128 {
    fn read(x: &[u8]) -> Self {
        Self::from_le_bytes(x.try_into().unwrap())
    }
    fn append(self, v: &mut Vec<u8>, _: usize) {
        v.extend(self.to_le_bytes())
    }
    fn add(self, y: Self) -> Self {
        self ^ y
    }
    fn mul(mut self, mut y: Self) -> Self {
        let mut z = 0;
        for _ in 0..128 {
            z ^= self & 0u128.wrapping_sub(y & 1);
            y >>= 1;
            self = (self << 1) ^ (0x87 & 0u128.wrapping_sub(self >> 127));
        }
        z
    }
}
impl Elem for [u64; 3] {
    fn read(x: &[u8]) -> Self {
        let mut a = [0; 3];
        for (i, w) in x.chunks_exact(8).enumerate() {
            a[i] = u64::from_le_bytes(w.try_into().unwrap())
        }
        a
    }
    fn append(self, v: &mut Vec<u8>, w: usize) {
        for x in &self[..w / 8] {
            v.extend(x.to_le_bytes())
        }
    }
    fn add(self, y: Self) -> Self {
        std::array::from_fn(|j| self[j] ^ y[j])
    }
    fn mul(self, y: Self) -> Self {
        let mut z = [0; 5];
        for i in 0..3 {
            for j in 0..3 {
                let (mut a, mut b) = (self[i], y[j]);
                for _ in 0..64 {
                    z[i + j] ^= a & 0u64.wrapping_sub(b & 1);
                    b >>= 1;
                    a = (a << 1) ^ (0x1b & 0u64.wrapping_sub(a >> 63));
                }
            }
        }
        [z[0] ^ z[3], z[1] ^ z[3] ^ z[4], z[2] ^ z[4]]
    }
}
fn binary<E: Elem>(
    a: &[u8],
    b: &[u8],
    n: usize,
    m: usize,
    wa: usize,
    wb: usize,
    bits: Option<u64>,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(m * wa.max(wb));
    for i in 0..m {
        let mut z = E::default();
        if let Some(q) = bits {
            z = E::read(&a[i * wa..][..wa]);
            for j in 0..n {
                if q >> j & 1 != 0 {
                    z = z.mul(E::read(&b[(i * n + j) * wb..][..wb]))
                }
            }
        } else {
            for j in 0..n {
                z = z.add(E::read(&a[(i * n + j) * wa..][..wa]).mul(E::read(&b[j * wb..][..wb])))
            }
        }
        z.append(&mut out, wa.max(wb));
    }
    out
}
