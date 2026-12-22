use kaspa_consensus_core::{
    constants::MAX_TX_IN_SEQUENCE_NUM,
    hashing::sighash::SigHashReusedValuesUnsync,
    mass::ScriptUnits,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{
        MutableTransaction, Transaction, TransactionId, TransactionInput, TransactionOutpoint,
        TransactionOutput, UtxoEntry,
    },
};
use kaspa_txscript::{
    EngineCtx, TxScriptEngine, block::decode, caches::Cache, covenants::CovenantsContext,
    opcodes::codes::*, parse_script, pay_to_script_hash_script,
};
use std::{env, fs, hint::black_box, time::Instant};
#[path = "compiler.rs"]
mod compiler;
fn push(buf: &mut Vec<u8>, x: &[u8]) {
    match x.len() {
        0..=75 => buf.push(x.len() as u8),
        76..=255 => buf.extend([76, x.len() as u8]),
        256..=65535 => {
            buf.push(77);
            buf.extend((x.len() as u16).to_le_bytes())
        }
        _ => {
            buf.push(78);
            buf.extend((x.len() as u32).to_le_bytes())
        }
    }
    buf.extend(x)
}
fn tx(s: &[u8], data: &[u8]) -> (Transaction, UtxoEntry) {
    let mut sig = vec![];
    push(&mut sig, s);
    let input = TransactionInput::new_with_compute_budget(
        TransactionOutpoint::new(TransactionId::from_bytes([9; 32]), 0),
        sig,
        MAX_TX_IN_SEQUENCE_NUM,
        0,
    );
    let entry = UtxoEntry::new(1000000000, pay_to_script_hash_script(s), 0, false, None);
    let out = TransactionOutput::new(999990000, pay_to_script_hash_script(&[OpTrue]));
    (
        Transaction::new(
            1,
            vec![input],
            vec![out],
            0,
            SUBNETWORK_ID_NATIVE,
            0,
            data.to_vec(),
        ),
        entry,
    )
}
macro_rules! setup {
    ($vm:ident,$t:ident,$e:ident) => {
        setup!($vm, $t, $e, u64::MAX);
    };
    ($vm:ident,$t:ident,$e:ident,$host:expr) => {
        setup!($vm, $t, $e, $host, true);
    };
    ($vm:ident,$t:ident,$e:ident,$host:expr,$active:expr) => {
        let populated = MutableTransaction::with_entries($t.clone(), vec![$e.clone()]);
        let verifiable = populated.as_verifiable();
        let cov = CovenantsContext::from_tx(&verifiable).unwrap();
        let cache = Cache::new(10);
        let reused = SigHashReusedValuesUnsync::new();
        let ctx = EngineCtx::new(&cache)
            .with_reused(&reused)
            .with_covenants_ctx(&cov);
        let ctx = if $active {
            ctx.with_verifier_lab()
        } else {
            ctx
        };
        let mut $vm = TxScriptEngine::from_transaction_input_with_script_units_limit(
            &verifiable,
            &$t.inputs[0],
            0,
            $e,
            ctx,
            Default::default(),
            ScriptUnits($host),
        );
    };
}
fn number(a: &[u8]) -> usize {
    a.iter().rev().fold(0, |x, &b| x * 256 + b as usize)
}
fn lower(s: &[u8], data: &[u8], no_gather: bool) -> (Vec<u8>, usize, usize, Vec<u8>) {
    let (t, entry) = tx(s, data);
    let e = &entry;
    setup!(vm, t, e);
    vm.bench_mode("ross", 1 << 36);
    let mut p = 0;
    let mut tower = false;
    let mut table = Vec::new();
    let mut fast = vec![];
    let mut kernels: Vec<Vec<u8>> = vec![];
    let mut code = vec![];
    let (mut dots, mut masks) = (0, 0);
    for op in parse_script::<_, SigHashReusedValuesUnsync>(s) {
        let op = op.unwrap();
        let raw = op.serialize();
        let tag = raw[0];
        let st = vm.stacks().dstack;
        let at = |i: usize| &st[st.len() - 1 - i][..];
        if tag == OpFieldDefine && vm.is_executing() {
            p = number(at(1)) as u32;
            tower = at(0).first() == Some(&2);
        }
        if no_gather {
            assert_ne!(tag, OpGather)
        }
        if tag == OpFieldDot || tag == OpFieldBitProduct {
            assert!(vm.is_executing(), "unsupported conditional site");
            let bit = tag == OpFieldBitProduct;
            let n = number(at(1));
            let m = number(at(0));
            let (a, b, bits, na, nb) = if bit {
                masks += 1;
                (
                    at(5),
                    at(4),
                    number(at(3)) >> number(at(2)),
                    at(5).len() / 4 / m,
                    at(4).len() / 4 / n / m,
                )
            } else {
                dots += 1;
                (
                    at(3),
                    at(2),
                    0,
                    at(3).len() / 4 / n / m,
                    at(2).len() / 4 / n,
                )
            };
            let program = compiler::lower(p, tower, na, nb, bit);
            let id = kernels
                .iter()
                .position(|x| x == &program)
                .unwrap_or_else(|| {
                    table.extend_from_slice(&program);
                    fast.extend(compiler::program(p, tower, na, nb, bit, true));
                    kernels.push(program.clone());
                    kernels.len() - 1
                });
            let check = decode(&program).unwrap()[0]
                .run(a, b, n, m, bits as u64)
                .unwrap();
            match id {
                0 => code.push(0),
                1..=16 => code.push(80 + id as u8),
                17..=127 => code.extend([1, id as u8]),
                _ => panic!("too many blocks"),
            }
            code.push(0xe5);
            vm.execute_opcode(op).unwrap();
            assert_eq!(
                check.as_slice(),
                &vm.stacks().dstack.last().unwrap()[..],
                "differential failure {na} {nb} {n} {m} {p} {bit}"
            );
        } else {
            code.extend(raw);
            vm.execute_opcode(op).unwrap();
        }
    }
    let mut res = vec![];
    if !table.is_empty() {
        push(&mut res, &table);
        res.push(0xe4)
    }
    res.extend(code);
    (res, dots, masks, fast)
}
fn once(t: &Transaction, e: &UtxoEntry, valid: bool) -> (u128, usize, usize) {
    let (ns, peak, total, _, _) = measure(t, e, valid, "ross", 1 << 36);
    (ns, peak, total)
}
fn measure(
    t: &Transaction,
    e: &UtxoEntry,
    valid: bool,
    mode: &str,
    limit: u64,
) -> (u128, usize, usize, kaspa_txscript::fusion::Work, u64) {
    setup!(vm, t, e);
    vm.bench_mode(mode, limit);
    let start = memory::begin();
    let time = Instant::now();
    let result = black_box(vm.execute());
    let ns = time.elapsed().as_nanos();
    let (peak, total) = memory::end(start);
    assert_eq!(
        result.is_ok(),
        valid,
        "{mode}: unexpected result {result:?}"
    );
    (ns, peak, total, vm.bench_work(), vm.used_script_units().0)
}
fn tamper_offsets(f: &str, path: &str, data: &[u8]) -> Vec<usize> {
    if f.starts_with("stwo") {
        let (base, ctx) = match f {
            "stwo-15" => (6336, 1740),
            "stwo-21" => (6392, 1764),
            "stwo-70" => (6856, 2488),
            _ => unreachable!(),
        };
        let a = base + ctx;
        let n = data.len();
        vec![
            20,
            base + 40,
            a + 3,
            a + (n - a) / 2,
            a + 3 * (n - a) / 4,
            n - 40,
        ]
    } else {
        fs::read_to_string(format!("{path}.tamper"))
            .unwrap()
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|s| s.parse().unwrap())
            .collect()
    }
}

const MODES: [&str; 7] = [
    "ross",
    "transparent",
    "v2",
    "v2_fused",
    "auto",
    "v3",
    "ross_region",
];
#[test]
fn run() {
    let dir = env::var("FIXTURES").unwrap();
    let results = env::var("RESULTS").unwrap();
    let count: usize = env::var("REPS").unwrap().parse().unwrap();
    let mut files = fs::read_dir(&dir)
        .unwrap()
        .map(|x| x.unwrap().file_name().into_string().unwrap())
        .filter_map(|f| f.strip_suffix("-0.bin").map(str::to_owned))
        .collect::<Vec<_>>();
    files.sort();
    let mut csv = String::from(
        "fixture,variant,script_bytes,payload_bytes,dots,masked,invalid_rejected,rep,ns,peak_heap_bytes,allocation_bytes\n",
    );
    receipt::bench(&dir, count, &mut csv);
    for f in files {
        let mut batch = vec![];
        let path = format!("{dir}/{f}-0");
        let bytes = fs::read(format!("{path}.bin")).unwrap();
        let data = fs::read(format!("{path}.dat")).unwrap();
        println!("building {f}");
        let binary = f.starts_with("om-") || f.starts_with("lean-");
        let (new, dots, bits, table) = if binary {
            let mut d = 0;
            let mut m = 0;
            for op in parse_script::<
                kaspa_consensus_core::tx::PopulatedTransaction,
                SigHashReusedValuesUnsync,
            >(&bytes)
            {
                match op.unwrap().serialize()[0] {
                    0xe1 => d += 1,
                    0xea => m += 1,
                    _ => {}
                }
            }
            (vec![], d, m, vec![])
        } else {
            lower(&bytes, &data, false)
        };
        let mut gold = None;
        let variants = if binary {
            vec!["ross", "transparent", "binary_native"]
        } else {
            MODES
                .into_iter()
                .chain(f.starts_with("stwo").then_some("direct"))
                .collect()
        };
        for variant in variants {
            let s = match variant {
                "ross" | "transparent" | "binary_native" => bytes.clone(),
                "direct" => {
                    let ir = fs::read(format!("{dir}/{f}.ir")).unwrap();
                    let (src, fast) = regions::source(&ir);
                    assert!(src == new && fast == table, "source parity {f}");
                    regions::compile(&src, &fast, &data, &f, variant)
                }
                _ => regions::compile(&new, &table, &data, &f, variant),
            };
            let (t, e) = tx(&s, &data);
            let (_, _, _, w, units) = measure(&t, &e, true, variant, 1 << 36);
            let (base_work, base_units) = *gold.get_or_insert((w.used, units));
            assert_eq!(w.used, base_work, "normalized meter {f} {variant}");
            assert_eq!(w.calls, (dots + bits) as u64);
            if variant == "transparent" || binary {
                assert_eq!(units, base_units, "transparent host units {f}");
            }
            if w.used > 0 {
                measure(&t, &e, true, variant, w.used);
                measure(&t, &e, false, variant, w.used - 1);
            }
            if FILE == "times" {
                let out = format!("{results}/{f}-{variant}");
                fs::write(
                    format!("{out}.meter"),
                    format!(
                        "{f},{variant},{units},{},{},{},{},{},{}\n",
                        w.used, w.calls, w.hits, w.groups, w.reads, w.physical
                    ),
                )
                .unwrap();
                if matches!(variant, "v2" | "direct") {
                    fs::write(format!("{out}.bin"), &s).unwrap();
                }
            }
            let tests = tamper_offsets(&f, &path, &data);
            for &at in &tests {
                let mut bad = data.clone();
                bad[at] ^= 1;
                let (bt, be) = tx(&s, &bad);
                measure(&bt, &be, false, variant, 1 << 36);
            }
            let label = format!(
                "{f},{variant},{},{},{dots},{bits},{}",
                s.len(),
                data.len(),
                tests.len()
            );
            println!("{label}");
            batch.push((label, t, e, variant));
        }
        for j in 0..count + 5 {
            for i in 0..batch.len() {
                let (label, t, e, mode) = &batch[(i + j) % batch.len()];
                let (ns, peak, total, _, _) = measure(t, e, true, mode, 1 << 36);
                if j >= 5 {
                    csv.push_str(&format!("{label},{},{ns},{peak},{total}\n", j - 5));
                }
            }
        }
        fs::write(format!("{results}/{FILE}.csv"), &csv).unwrap();
    }
}
#[path = "conformance.rs"]
mod conformance;
#[path = "receipt.rs"]
mod receipt;
#[path = "regions.rs"]
mod regions;

#[test]
fn block_contract() {
    let p = 2147483647;
    let mul = compiler::lower(p, true, 1, 1, false);
    let good = decode(&mul).unwrap();
    let w = |xs: &[u32]| xs.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
    let a = w(&[p - 1, 1, 7, 3]);
    let b = w(&[1, 2]);
    assert_eq!(good[0].run(&a, &b, 2, 2, 0).unwrap(), w(&[1, 13]));
    assert!(good[0].run(&w(&[p]), &w(&[1]), 1, 1, 0).is_err());
    assert!(good[0].run(&a, &b, 0, 1, 0).is_err());
    assert!(good[0].run(&a, &b, 2, 1, 0).is_err());
    for n in 1..mul.len() {
        assert!(decode(&mul[..n]).is_err());
    }
    let mut bad = mul;
    bad[11] = 255;
    assert!(decode(&bad).is_err());
    let masked = decode(&compiler::lower(p, true, 1, 1, true)).unwrap();
    for m in [1usize, 2, 3, 4, 5, 8, 9, 17, 65] {
        let a = w(&vec![3; m]);
        let b = w(&[5, 6, 7].repeat(m));
        assert_eq!(masked[0].run(&a, &b, 3, m, 5).unwrap(), w(&vec![105; m]));
        assert_eq!(masked[0].run(&a, &b, 3, m, 0).unwrap(), w(&vec![3; m]));
    }
}

// Deterministic comparison against the unoptimized evaluator. Reuse each
// physical register file across very different row counts and masks.
#[test]
fn v2_contract() {
    use kaspa_txscript::block::fast::Machine;
    let mut seed = 0xa45f14a6u32;
    for (p, tower) in [
        (2147483647u32, true),
        (2013265921, true),
        (2013265921, false),
    ] {
        let mut words = |len: usize| {
            (0..len)
                .flat_map(|i| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let w = match i % 11 {
                        0 => p - 1,
                        1 => 0,
                        2 => 1,
                        _ => seed % p,
                    };
                    w.to_le_bytes()
                })
                .collect::<Vec<_>>()
        };
        for (na, nb) in [(1, 1), (1, 4), (4, 1), (4, 4), (2, 2), (2, 4), (4, 2)] {
            if !tower && (na == 2 || nb == 2) {
                continue;
            }
            for masked in [false, true] {
                let reference = decode(&compiler::lower(p, tower, na, nb, masked)).unwrap();
                let dict = compiler::program(p, tower, na, nb, masked, true);
                let mut machine = Machine::new(&dict).unwrap();
                for m in [17, 1, 4, 3, 2, 9, 8, 5, 65] {
                    let n = 7;
                    let a = words(na * m * if masked { 1 } else { n });
                    let mut b = words(nb * n * if masked { m } else { 1 });
                    for bits in [0, 1, 85, 127] {
                        let want = reference[0].run(&a, &b, n, m, bits).unwrap();
                        let got = machine.run(0, &a, &b, n, m, bits).unwrap();
                        assert_eq!(got.as_slice(), want);
                    }
                    b[..4].copy_from_slice(&p.to_le_bytes());
                    assert!(machine.run(0, &a, &b, n, m, 0).is_err());
                    assert!(machine.run(0, &a, &b[..b.len() - 1], n, m, 0).is_err());
                }
            }
        }
    }
    let dik = compiler::program(2147483647, true, 1, 1, false, true);
    // Indexed reads use u16::MAX for a zero element and check every offset.
    let check = |region: &[u8], expected: &[u8], ok: bool| {
        let mut s = vec![];
        push(&mut s, &dik);
        s.push(0xeb);
        push(&mut s, region);
        s.push(0xec);
        push(&mut s, expected);
        s.push(OpEqual);
        let (t, e) = tx(&s, &[]);
        once(&t, &e, ok);
    };
    check(
        &[0, 1, 0, 2, 7, 8, 0, 4, 1, 0, 255, 255, 4, 0, 1, 1, 2],
        &[8, 0],
        true,
    );
    check(&[0, 1, 0, 2, 7, 8, 0, 2, 2, 0, 4, 0, 1, 1, 2], &[8], false);
    check(&[0, 1, 0, 2, 7, 8, 0, 2, 0, 0, 4, 0, 1, 0, 2], &[7], false);
    check(&[0, 1, 0, 1, 7, 0, 1, 8, 67, 0, 1, 0], &[7], false);
    check(&[0, 1, 3, 0, 0, 0], &[], false);
}

#[test]
fn v3_contract() {
    // An equally shaped program with one changed gate must fall back and
    // execute its actual semantics. The same dictionary works without a host field.
    for p in [2147483647u32, 2013265921, 2130706433] {
        for edit in [false, true] {
            let mut d = compiler::program(p, true, 1, 1, false, true);
            assert_eq!(d[10], 2);
            if edit {
                d[10] = 0;
            }
            let mut s = vec![];
            push(&mut s, &d);
            s.push(0xeb);
            push(&mut s, &4u32.to_le_bytes());
            push(&mut s, &7u32.to_le_bytes());
            push(&mut s, &[2, 1, 16, 129, 128, 1, 1, 0]);
            s.push(0xec);
            push(&mut s, &(if edit { 11u32 } else { 28u32 }).to_le_bytes());
            s.push(OpEqual);
            let (t, e) = tx(&s, &[]);
            let (_, _, _, w, _) = measure(&t, &e, true, "v3", 41);
            assert_eq!(w.used, 41);
            assert_eq!(w.hits, if edit { 0 } else { 1 });
            measure(&t, &e, false, "v3", 40);
            measure(&t, &e, true, "v2", 41);
        }
        let mut s = vec![];
        push(&mut s, &compiler::program(p, true, 1, 1, true, true));
        s.push(0xeb);
        push(&mut s, &1u32.to_le_bytes());
        push(&mut s, &p.to_le_bytes());
        s.push(0);
        push(&mut s, &[3, 1, 16, 130, 129, 1, 1, 128, 0, 0]);
        s.push(0xec);
        push(&mut s, &1u32.to_le_bytes());
        s.push(OpEqual);
        let (t, e) = tx(&s, &[]);
        for mode in ["v2", "v3"] {
            measure(&t, &e, false, mode, 41);
        }
    }
    // Disabled branches must not perform a fused read.
    let (t, e) = tx(&[0, OpIf, 0, 81, OpTxPayloadSubstr, OpEndIf, 81], &[]);
    for mode in ["ross", "transparent"] {
        measure(&t, &e, true, mode, 0);
    }
}
