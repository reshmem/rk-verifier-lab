//! Executable specification of the lab's 0xeb and 0xec bytecode.
//! Read the wire independently. No Plans, templates, word kernels, lane
//! dispatch, register reuse, borrowed buffers, or optimized indexed reads.
use super::{Result, bad};
use crate::verifier::domain::{Block, Meter};
use crate::{
    MAX_SCRIPT_ELEMENT_SIZE as LIMIT, TxScriptError,
    data_stack::{Stack, StackEntry, deserialize_i64},
};

fn bytes<'a>(src: &mut &'a [u8], len: usize) -> Result<&'a [u8]> {
    src.split_off(..len).ok_or_else(bad)
}

fn byte(src: &mut &[u8]) -> Result<u8> {
    src.split_off_first().copied().ok_or_else(bad)
}

fn word(src: &mut &[u8]) -> Result<u32> {
    Ok(u32::from_le_bytes(
        bytes(src, 4)?.try_into().map_err(|_| bad())?,
    ))
}

fn number(src: &mut &[u8]) -> Result<usize> {
    let mut value = 0;
    for scale in [1, 128, 16384] {
        let next = byte(src)?;
        value += usize::from(next % 128) * scale;
        if next < 128 {
            return Ok(value);
        }
    }
    Err(bad())
}

pub(crate) fn install(mut src: &[u8]) -> Result<Vec<Block>> {
    let mut blocks = Vec::new();
    if src.is_empty() {
        return Err(bad());
    }
    while !src.is_empty() {
        if blocks.len() == 256 {
            return Err(bad());
        }
        let p = word(&mut src)?;
        let flags = byte(&mut src)?;
        let a = usize::from(byte(&mut src)?);
        let b = usize::from(byte(&mut src)?);
        let d = usize::from(byte(&mut src)?);
        let c = usize::from(byte(&mut src)?);
        let k = usize::from(byte(&mut src)?);
        let start = 3 + d + a + b + c;
        if !(3..=i32::MAX as u32).contains(&p)
            || flags & 0xf0 != 0
            || a == 0
            || b == 0
            || !(1..=16).contains(&d)
            || (flags & 1 != 0 && a > d)
            || start + k > 256
        {
            return Err(bad());
        }
        let mut constants = Vec::new();
        for _ in 0..c {
            let value = word(&mut src)?;
            if value >= p {
                return Err(bad());
            }
            constants.push(value);
        }
        let mut gates = Vec::new();
        for dst in start..start + k {
            let gate = [byte(&mut src)?, byte(&mut src)?, byte(&mut src)?];
            if gate[0] > 2 || usize::from(gate[1].max(gate[2])) >= dst {
                return Err(bad());
            }
            gates.push(gate);
        }
        let outputs = bytes(&mut src, d)?.to_vec();
        if outputs.iter().any(|&id| usize::from(id) >= start + k) {
            return Err(bad());
        }
        blocks.push(Block {
            modulus: p,
            compiled: false,
            flags,
            left_width: a,
            right_width: b,
            state_width: d,
            constants,
            gates,
            outputs,
            first_gate: start,
        });
    }
    Ok(blocks)
}

fn debit(work: &mut Meter, amount: u64) -> Result<()> {
    // The benchmark caller can lower the budget between individual opcodes.
    if work.used > work.limit || amount > work.limit - work.used {
        return Err(TxScriptError::InvalidState("vector budget".into()));
    }
    work.used += amount;
    Ok(())
}

fn evaluate(
    block: &Block,
    left: &[u8],
    right: &[u8],
    n: usize,
    m: usize,
    bits: u64,
    work: &mut Meter,
) -> Result<Vec<u8>> {
    let init = block.flags & 1 != 0;
    let share_b = block.flags & 2 != 0;
    let mask = block.flags & 4 != 0;
    let share_a = block.flags & 8 != 0;
    let slots = block.first_gate + block.gates.len();
    if n == 0
        || m == 0
        || m > 1_000_000 / n
        || m > LIMIT / (4 * block.state_width)
        || n * m > 32_000_000 / slots
    {
        return Err(bad());
    }
    // After the pair bound both input sizes fit even a 32-bit index.
    let cols_a = if init { 1 } else { n };
    if left.len() != 4 * block.left_width * cols_a * if share_a { 1 } else { m }
        || right.len() != 4 * block.right_width * n * if share_b { 1 } else { m }
    {
        return Err(bad());
    }

    // The published lab charge uses the mask, even for custom broadcast flags.
    let a_words = left.len().div_ceil(4 * if mask { m } else { m * n });
    let b_words = right.len().div_ceil(4 * if mask { m * n } else { n });
    let width = a_words.max(b_words) as u64;
    debit(
        work,
        (32 + left.len() + right.len()) as u64 + (n * m) as u64 * width * width,
    )?;
    work.calls += 1;
    work.guard(n * m * slots)?;

    let p = u64::from(block.modulus);
    let load = |mut input: &[u8], dst: &mut [u64]| -> Result<()> {
        for x in dst {
            *x = u64::from(word(&mut input)?);
            if *x >= p {
                return Err(bad());
            }
        }
        Ok(())
    };
    let x = 3 + block.state_width;
    let y = x + block.left_width;
    let mut out = Vec::with_capacity(4 * m * block.state_width);
    for row in 0..m {
        let mut regs = [0u64; 256];
        regs[1] = 1;
        for (i, &c) in block.constants.iter().enumerate() {
            regs[y + block.right_width + i] = u64::from(c);
        }
        let a = &left[if share_a {
            0
        } else {
            row * cols_a * block.left_width * 4
        }..];
        let b = &right[if share_b {
            0
        } else {
            row * n * block.right_width * 4
        }..];
        if init {
            load(a, &mut regs[3..3 + block.left_width])?;
        }
        for col in 0..n {
            if !init {
                load(&a[col * block.left_width * 4..], &mut regs[x..y])?;
            }
            load(
                &b[col * block.right_width * 4..],
                &mut regs[y..y + block.right_width],
            )?;
            regs[2] = if mask { (bits >> col) & 1 } else { 0 };
            if mask && regs[2] == 0 {
                continue;
            }
            for (i, &[op, l, r]) in block.gates.iter().enumerate() {
                let (a, b) = (regs[l as usize], regs[r as usize]);
                regs[block.first_gate + i] = match op {
                    0 => (a + b) % p,
                    1 => (a + p - b) % p,
                    2 => (a * b) % p,
                    _ => return Err(bad()),
                };
            }
            let mut next = [0; 16];
            for (i, &id) in block.outputs.iter().enumerate() {
                next[i] = regs[id as usize];
            }
            regs[3..x].copy_from_slice(&next[..block.state_width]);
        }
        for &v in &regs[3..x] {
            out.extend((v as u32).to_le_bytes());
        }
    }
    Ok(out)
}

fn gather(
    src: &[u8],
    indices: &[u8],
    width: usize,
    stride: usize,
    work: &mut Meter,
) -> Result<Vec<u8>> {
    let count = indices.len() / stride;
    if width == 0 || count == 0 || count > LIMIT / width {
        return Err(TxScriptError::InvalidState("invalid fused operand".into()));
    }
    debit(work, (32 + count * (width + 2)) as u64)?;
    work.reads += 1;
    if !src.len().is_multiple_of(width) || !indices.len().is_multiple_of(stride) {
        return Err(bad());
    }
    let mut result = Vec::new();
    for index in indices.chunks_exact(stride) {
        if index.iter().all(|&x| x == 255) {
            result.resize(result.len() + width, 0);
        } else {
            let i = usize::from(index[0]) + 256 * usize::from(*index.get(1).unwrap_or(&0));
            if i >= src.len() / width {
                return Err(bad());
            }
            result.extend_from_slice(&src[i * width..(i + 1) * width]);
        }
    }
    Ok(result)
}

fn read<'a>(id: u8, regs: &'a [Option<Vec<u8>>], stack: &'a Stack) -> Result<&'a [u8]> {
    if id >= 128 {
        stack
            .iter()
            .rev()
            .nth(usize::from(id - 128))
            .map(|v| v.as_slice())
            .ok_or_else(bad)
    } else {
        regs.get(id as usize)
            .and_then(Option::as_deref)
            .ok_or_else(bad)
    }
}

fn slice<'a>(src: &'a [u8], code: &mut &[u8]) -> Result<&'a [u8]> {
    let start = number(code)?;
    let len = number(code)?;
    if len > LIMIT {
        return Err(bad());
    }
    src.get(start..start + len).ok_or_else(bad)
}

pub(crate) fn region(
    blocks: &[Block],
    mut code: &[u8],
    stack: &mut Stack,
    payload: &[u8],
    work: &mut Meter,
) -> Result<()> {
    work.guard(code.len())?;
    let pop = usize::from(byte(&mut code)?);
    let exports = usize::from(byte(&mut code)?);
    if pop > stack.len() {
        return Err(bad());
    }
    let outputs = code
        .split_off(code.len().checked_sub(exports).ok_or_else(bad)?..)
        .ok_or_else(bad)?;
    let mut regs = Vec::new();
    let mut remaining = 16 * LIMIT;
    while !code.is_empty() {
        if regs.len() == 128 {
            return Err(bad());
        }
        let tag = byte(&mut code)?;
        let op = tag & 63;
        let arity = match op {
            0 | 1 => 0,
            2 => 1,
            3..=5 | 16..=63 => 2,
            _ => return Err(bad()),
        };
        if (tag >> 6) >= (1 << arity) {
            return Err(bad());
        }
        let ids = bytes(&mut code, arity)?;
        let arg = |i: usize| read(ids[i], &regs, stack);
        let value = match op {
            0 => {
                let len = number(&mut code)?;
                if len > LIMIT {
                    return Err(bad());
                }
                bytes(&mut code, len)?.to_vec()
            }
            1 => slice(payload, &mut code)?.to_vec(),
            2 => slice(arg(0)?, &mut code)?.to_vec(),
            3 => {
                let pair = [arg(0)?, arg(1)?];
                if pair[0].len() + pair[1].len() > LIMIT {
                    return Err(bad());
                }
                pair.concat()
            }
            4 | 5 => gather(
                arg(0)?,
                arg(1)?,
                number(&mut code)?,
                if op == 4 { 2 } else { 1 },
                work,
            )?,
            16..=63 => {
                let (left, right) = (arg(0)?, arg(1)?);
                let (n, m) = (number(&mut code)?, number(&mut code)?);
                let block = blocks.get(usize::from(op - 16)).ok_or_else(bad)?;
                let bits = if block.flags & 4 != 0 {
                    let q = deserialize_i64(read(byte(&mut code)?, &regs, stack)?)?;
                    if q < 0 {
                        return Err(bad());
                    }
                    let lo = number(&mut code)?;
                    if lo + n > 63 || (q as u64) >> (lo + n) != 0 {
                        return Err(bad());
                    }
                    (q as u64) >> lo
                } else {
                    0
                };
                evaluate(block, left, right, n, m, bits, work)?
            }
            _ => return Err(bad()),
        };
        remaining = remaining.checked_sub(value.len()).ok_or_else(bad)?;
        for (i, &id) in ids.iter().enumerate() {
            if tag & (64 << i) != 0 {
                *regs.get_mut(id as usize).ok_or_else(bad)? = None;
            }
        }
        regs.push(Some(value));
    }
    let mut suffix = Vec::new();
    for &id in outputs {
        let v = read(id, &regs, stack)?;
        remaining = remaining.checked_sub(v.len()).ok_or_else(bad)?;
        suffix.push(StackEntry::from_slice(v));
    }
    for _ in 0..pop {
        stack.pop()?;
    }
    for item in suffix {
        stack.push(item)?;
    }
    Ok(())
}
