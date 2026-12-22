//! V2 region wire operations. Values and exports refer to the Kaspa stack.
use super::{Machine, Result, bad};
use crate::{
    MAX_SCRIPT_ELEMENT_SIZE as LIMIT,
    data_stack::{Stack, StackEntry, deserialize_i64},
    verifier::{Execution, domain::ChargeError},
};
use smallvec::SmallVec;

// In V2 a debit that exceeds u64::MAX exceeds every possible budget.
// Preserve the pinned host classification for opcodes outside V2.
fn region_charge(error: ChargeError) -> crate::TxScriptError {
    match error {
        ChargeError::TotalOverflow => ChargeError::VectorBudget.into(),
        other => other.into(),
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
        work: &mut Execution,
    ) -> Result<()> {
        work.meter.guard(s.len())?;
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
                    work.meter
                        .read(y.len() / if op == 5 { 1 } else { 2 }, w)
                        .map_err(region_charge)?;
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
                    work.meter
                        .vector(a.len(), b.len(), n, m, mask)
                        .map_err(region_charge)?;
                    work.meter.guard(n * m * plan.virtuals)?;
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
