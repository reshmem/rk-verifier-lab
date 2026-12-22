//! Convert straight-line stretches of v1 to register DAGs. Stack shuffles are
//! resolved offline. Only literal indices and shapes are folded, never proof data.
use super::*;
use kaspa_txscript::block::fast::Machine;
#[derive(Default)]
struct Stats {
    regions: usize,
    multi: usize,
    calls: usize,
    reads: usize,
    kept: usize,
    direct: usize,
    max_calls: usize,
    max_regs: usize,
}
fn nat(c: &mut Vec<u8>, mut x: usize) {
    assert!(x < 1 << 21);
    while x >= 128 {
        c.push(x as u8 | 128);
        x >>= 7
    }
    c.push(x as u8)
}
struct Region {
    stack: Vec<u8>,
    code: Vec<u8>,
    regs: usize,
    calls: usize,
    reads: usize,
    uses: Vec<(usize, Vec<u8>)>,
    dependent: Vec<bool>,
    direct: Vec<bool>,
    kept: usize,
    linked: usize,
}
impl Region {
    fn new() -> Self {
        Self {
            stack: (128..=255).rev().collect(),
            code: vec![],
            regs: 0,
            calls: 0,
            reads: 0,
            uses: vec![],
            dependent: vec![false; 256],
            direct: vec![false; 256],
            kept: 0,
            linked: 0,
        }
    }
    fn op(&mut self, op: u8, k: usize, imm: &[usize]) {
        let mut args = self.stack.split_off(self.stack.len() - k);
        let dep = args.iter().any(|&i| self.dependent[i as usize]);
        if op >= 16 {
            self.calls += 1;
            self.kept += usize::from(dep);
            self.linked += usize::from(args.iter().any(|&i| self.direct[i as usize]));
        }
        if matches!(op, 4 | 5) {
            self.reads += 1
        }
        assert!(op < 64);
        self.uses.push((self.code.len(), args.clone()));
        self.code.push(op);
        self.code.extend(&args[..k.min(2)]);
        if k == 3 {
            for &v in &imm[..2] {
                nat(&mut self.code, v)
            }
            self.code.push(args.pop().unwrap());
            nat(&mut self.code, imm[2])
        } else {
            for &v in imm {
                nat(&mut self.code, v)
            }
        }
        self.dependent[self.regs] = dep || op >= 16;
        self.direct[self.regs] = op >= 16;
        self.stack.push(self.regs as u8);
        self.regs += 1;
    }
    fn emit(&self, tag: u8, dst: &mut Vec<u8>, stats: &mut Stats) {
        let same = self
            .stack
            .iter()
            .zip((128..=255).rev())
            .take_while(|(a, b)| **a == *b)
            .count();
        let out = &self.stack[same..];
        let mut s = vec![(128 - same) as u8, out.len().try_into().unwrap()];
        s.extend(&self.code);
        s.extend(out);
        // Mark each operand's final read. Exported ids stay live to region exit.
        let mut live = [false; 256];
        for &x in out {
            live[x as usize] = true
        }
        for (pos, args) in self.uses.iter().rev() {
            for (i, &x) in args.iter().enumerate().rev() {
                if i < 2 && x < 128 && !live[x as usize] {
                    s[*pos + 2] |= 64 << i;
                }
                live[x as usize] = true;
            }
        }
        push(dst, &s);
        dst.push(tag);
        stats.regions += 1;
        stats.multi += usize::from(self.calls > 1);
        stats.calls += self.calls;
        stats.reads += self.reads;
        stats.kept += self.kept;
        stats.direct += self.linked;
        stats.max_calls = stats.max_calls.max(self.calls);
        stats.max_regs = stats.max_regs.max(self.regs)
    }
}
fn literal(r: &[u8]) -> Option<Vec<u8>> {
    match r[0] {
        0..=75 => Some(r[1..].to_vec()),
        76..=78 => Some(r[1 + (1 << (r[0] - 76))..].to_vec()),
        81..=96 => Some(vec![r[0] - 80]),
        _ => None,
    }
}
fn num(r: &[u8]) -> Option<usize> {
    if r.len() > 5 {
        return None;
    }
    let x = literal(r)?;
    if x.len() > 3 || x.last().is_some_and(|b| b & 128 != 0) {
        return None;
    }
    let n = number(&x);
    (n < 1 << 21).then_some(n)
}
pub fn compile(s: &[u8], table: &[u8], data: &[u8], name: &str, mode: &str) -> Vec<u8> {
    let ross = mode == "ross_region";
    let direct = mode == "direct";
    if table.is_empty() {
        return s.to_vec();
    }
    let raw: Vec<_> = parse_script::<
        kaspa_consensus_core::tx::PopulatedTransaction,
        SigHashReusedValuesUnsync,
    >(s)
    .map(|o| o.unwrap().serialize())
    .collect();
    assert_eq!(raw[1][0], 0xe4);
    let blocks = decode(table).unwrap();
    let plans = Machine::new(table).unwrap().plans;
    let mut result = vec![];
    push(&mut result, table);
    result.push(0xeb);
    let mut stats = Stats::default();
    let mut marks = vec![(2, result.len())];
    let mut i = 2;
    while i < raw.len() {
        let begin = i;
        let mut r = Region::new();
        while i < raw.len()
            && r.regs < 120
            && r.stack.len() > 6
            && r.stack.len() < 245
            && i - begin < 240
        {
            let at = |k: usize| raw.get(i + k).map(|x| x[0]).unwrap_or(255);
            let v = |k: usize| raw.get(i + k).and_then(|x| num(x));
            // A literal read table can use one-byte indices if 255 is
            // reserved as the padding sentinel. Never infer values from a proof.
            if direct
                && at(2) == 0xb8
                && at(5) == 0xb8
                && at(6) == 0x7e
                && v(1) == v(3)
                && [0, 1, 3, 4].iter().all(|&k| v(k).is_some())
            {
                let a = v(0).unwrap();
                let b = v(4).unwrap();
                r.op(1, 0, &[a, b - a]);
                i += 7;
            } else if at(2) == 0xe8
                && v(1).is_some()
                && let Some(x) = literal(&raw[i])
                && !x.is_empty()
                && x.len() % 2 == 0
                && x.chunks_exact(2)
                    .all(|p| (p[1] == 0 && p[0] < 255) || p == [255, 255])
            {
                r.op(0, 0, &[x.len() / 2]);
                r.code.extend(x.chunks_exact(2).map(|p| p[0]));
                r.op(5, 2, &[v(1).unwrap()]);
                i += 3;
            } else if at(4) == 0xe5 && v(3).is_some_and(|id| blocks[id].mask()) {
                let id = v(3).unwrap();
                r.op(
                    16 + id as u8,
                    3,
                    &[v(1).unwrap(), v(2).unwrap(), v(0).unwrap()],
                );
                i += 5;
            } else if at(3) == 0xe5 && v(2).is_some_and(|id| !blocks[id].mask()) {
                let id = v(2).unwrap();
                r.op(16 + id as u8, 2, &[v(0).unwrap(), v(1).unwrap()]);
                i += 4;
            } else if matches!(at(2), 0xb8 | 0x7f) && v(0).is_some() && v(1).is_some() {
                let (a, b) = (v(0).unwrap(), v(1).unwrap());
                if at(2) == 0xb8 {
                    r.op(1, 0, &[a, b - a])
                } else {
                    r.op(2, 1, &[a, b - a])
                }
                i += 3;
            } else if at(1) == 0xe8 && v(0).is_some() {
                r.op(4, 2, &[v(0).unwrap()]);
                i += 2;
            } else if matches!(at(1), 0x79 | 0x7a) && v(0).is_some_and(|n| n < r.stack.len()) {
                let j = r.stack.len() - 1 - v(0).unwrap();
                let id = if at(1) == 0x79 {
                    r.stack[j]
                } else {
                    r.stack.remove(j)
                };
                r.stack.push(id);
                i += 2
            } else if let Some(x) = literal(&raw[i]) {
                r.op(0, 0, &[x.len()]);
                r.code.extend(x);
                i += 1;
            } else {
                let l = r.stack.len();
                match at(0) {
                    0x75 => {
                        r.stack.pop();
                    }
                    0x76 => r.stack.push(r.stack[l - 1]),
                    0x78 => r.stack.push(r.stack[l - 2]),
                    0x7b => r.stack[l - 3..].rotate_left(1),
                    0x7c => r.stack.swap(l - 1, l - 2),
                    0x7e => r.op(3, 2, &[]),
                    _ => break,
                }
                i += 1;
            }
        }
        if r.calls + r.reads > 0 {
            r.emit(if ross { 0xed } else { 0xec }, &mut result, &mut stats);
            marks.push((i, result.len()));
        } else {
            if i == begin {
                i += 1
            }
            for op in &raw[begin..i] {
                assert!(!matches!(op[0], 0xe5 | 0xe8));
                result.extend(op)
            }
        }
    }
    marks.push((raw.len(), result.len()));
    // Differential replay at every region exit, including unrelated live values.
    let (t0, e0) = tx(s, data);
    let e0 = &e0;
    setup!(a, t0, e0);
    let (t1, e1) = tx(&result, data);
    let e1 = &e1;
    setup!(b, t1, e1);
    b.bench_mode(mode, 1 << 36);
    let mut old = parse_script::<_, SigHashReusedValuesUnsync>(s);
    let mut prev = (0, 0);
    for (n, end) in marks {
        for _ in prev.0..n {
            a.execute_opcode(old.next().unwrap().unwrap()).unwrap();
        }
        for op in parse_script::<_, SigHashReusedValuesUnsync>(&result[prev.1..end]) {
            b.execute_opcode(op.unwrap())
                .unwrap_or_else(|e| panic!("{name} at {n} {e:?}"));
        }
        assert_eq!(a.stacks().dstack, b.stacks().dstack, "{name} at {n}");
        assert_eq!(a.stacks().astack, b.stacks().astack);
        prev = (n, end)
    }
    let dir = env::var("RESULTS").unwrap();
    if FILE == "times" && (mode == "v2" || direct) {
        let path = format!("{dir}/{name}-{mode}.stats");
        fs::write(
            path,
            format!(
                "{name},{},{},{},{},{},{},{},{},{},{},{}\n",
                stats.regions,
                stats.multi,
                stats.calls,
                stats.reads,
                stats.kept,
                stats.direct,
                stats.max_calls,
                stats.max_regs,
                plans.iter().map(|p| p.virtuals).max().unwrap(),
                plans.iter().map(|p| p.slots).max().unwrap(),
                plans.iter().map(|p| p.fused).sum::<usize>()
            ),
        )
        .unwrap();
    }
    result
}

// The Stwo frontend receives source-level type annotations and opaque host
// fragments. It does not observe arithmetic operands, masks or an execution trace.
pub fn source(mut ir: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut ops = Vec::new();
    let mut desc = vec![];
    let mut fast = vec![];
    let mut ids = Vec::new();
    loop {
        let bytes = u32::from_le_bytes(ir[..4].try_into().unwrap()) as usize;
        ops.extend_from_slice(&ir[4..4 + bytes]);
        ir = &ir[4 + bytes..];
        if ir.is_empty() {
            break;
        }
        let (a, b, mask) = (ir[0] as usize, ir[1] as usize, ir[2] != 0);
        ir = &ir[3..];
        let p = 2147483647;
        let def = compiler::lower(p, true, a, b, mask);
        let id = ids.iter().position(|x| x == &def).unwrap_or_else(|| {
            desc.extend_from_slice(&def);
            fast.extend(compiler::program(p, true, a, b, mask, true));
            ids.push(def);
            ids.len() - 1
        });
        assert!(id <= 16);
        ops.extend([if id == 0 { 0 } else { 80 + id as u8 }, 0xe5]);
    }
    let mut s = vec![];
    push(&mut s, &desc);
    s.push(0xe4);
    s.extend(ops);
    (s, fast)
}
