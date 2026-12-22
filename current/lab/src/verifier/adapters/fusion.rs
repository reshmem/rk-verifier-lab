//! Runtime fusion operating on unmodified Kaspa scripts.
use super::{binary::binary, region};
use crate::{
    MAX_OPS_PER_SCRIPT, MAX_SCRIPT_ELEMENT_SIZE, MAX_STACK_SIZE, ScriptSource, ScriptUnits,
    SigHashReusedValues, StackEntry, TxScriptEngine, TxScriptError, VerifiableTransaction,
    deserialize_next_opcode,
    field::VecOp,
    opcodes::{GATHER_FIXED_UNITS, GATHER_PER_ELEMENT_UNITS, codes},
    runtime_resource_meter,
    verifier::{Execution, application::BinaryField, domain::ChargeError},
};

fn bad() -> TxScriptError {
    ChargeError::InvalidOperand.into()
}
type R<T> = super::Result<T>;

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
    fn fuse(&mut self, s: &[u8]) -> R<usize> {
        let Some((u, i)) = literal(s) else {
            return Ok(0);
        };
        let Some(mut tag) = s.get(i).copied() else {
            return Ok(0);
        };
        let mut end = i;
        let (mut v, mut z) = (0, 0);
        let mut pushes = 1;
        if !matches!(tag, codes::OpPick | codes::OpRoll | codes::OpGather) {
            let Some((b, j)) = literal(&s[i..]) else {
                return Ok(0);
            };
            v = b;
            end += j;
            pushes = 2;
            let Some(&opcode) = s.get(end) else {
                return Ok(0);
            };
            tag = opcode;
            if !matches!(
                tag,
                codes::OpTxPayloadSubstr | codes::OpSubstr | codes::OpFieldDot
            ) {
                let Some((c, k)) = literal(&s[end..]) else {
                    return Ok(0);
                };
                z = c;
                end += k;
                pushes = 3;
                let Some(&opcode) = s.get(end) else {
                    return Ok(0);
                };
                tag = opcode;
                if tag != codes::OpFieldBitProduct {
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
        if tag == codes::OpRoll {
            if u >= self.dstack.len() {
                return Ok(0);
            }
            self.dstack.roll(u)?;
        } else {
            let mut work = self.execution;
            let mut meter = self.runtime_resource_meter.clone();
            let Ok((pop, value)) = self.fused_output(tag, u, v, z, &mut work, &mut meter) else {
                return Ok(0);
            };
            if value.len() > MAX_SCRIPT_ELEMENT_SIZE {
                return Ok(0);
            }
            self.execution = work;
            self.runtime_resource_meter = meter;
            for _ in 0..pop {
                self.dstack.pop()?;
            }
            self.dstack.push(value)?;
        }
        self.num_ops += 1;
        self.execution.groups += 1;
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
        work: &mut Execution,
        meter: &mut runtime_resource_meter::RuntimeResourceMeter,
    ) -> R<(usize, StackEntry)> {
        let at = |i: usize| self.dstack.iter().rev().nth(i).ok_or_else(bad);
        Ok(match tag {
            codes::OpPick => (0, at(u)?.clone()),
            codes::OpTxPayloadSubstr => {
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
            codes::OpSubstr => (1, StackEntry::from_slice(at(0)?.get(u..v).ok_or_else(bad)?)),
            codes::OpGather => {
                let indices = at(0)?;
                let x = at(1)?;
                let count = indices.len() / 2;
                work.meter.read(count, u)?;
                meter.consume_script_units(ScriptUnits(
                    GATHER_FIXED_UNITS + GATHER_PER_ELEMENT_UNITS * count as u64,
                ))?;
                (2, region::indexed::<0>(x, indices, u, false)?)
            }
            codes::OpFieldDot | codes::OpFieldBitProduct => {
                let mask = tag == codes::OpFieldBitProduct;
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
                work.meter.vector(a.len(), b.len(), n, m, mask)?;
                let op = if mask { VecOp::BitProduct } else { VecOp::Dot };
                let units = self.field.as_ref().ok_or_else(bad)?.vec_units(
                    op,
                    &[a.len(), b.len()],
                    &[n, m],
                )?;
                meter.consume_script_units(ScriptUnits(units))?;
                let f = self.field.as_ref().ok_or_else(bad)?;
                let out = if let Some(field) = work.binary {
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
                    match (field, wa, wb) {
                        (BinaryField::Gf128, 16, 16) => {
                            work.hits += 1;
                            binary::<u128>(a, b, n, m, wa, wb, bits)
                        }
                        (BinaryField::Gf64Cubic, 8 | 24, 8 | 24) => {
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
    pub(crate) fn execute_fused(&mut self, script: &[u8]) -> R<()> {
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
