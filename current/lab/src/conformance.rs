//! Compare executions of identical transactions, including failed charges.
//! Outside the measurement loop. No timing, allocations or optimizer statistics.
use super::*;
use kaspa_txscript_errors::TxScriptError;
use sha2::{Digest, Sha256};

mod public_contract {
    use super::*;

    #[test]
    fn test_usage_example() {
        use kaspa_txscript::block::{decode, fast::Machine};
        // Setup. The lab compiler emits a one-column dot product.
        let dictionary = compiler::program(2147483647, true, 1, 1, false, true);
        let left = 4u32.to_le_bytes();
        let right = 7u32.to_le_bytes();

        // Caller. Both public entry points must interpret the same program.
        let blocks = decode(&dictionary).unwrap();
        let mut machine = Machine::new(&dictionary).unwrap();
        let expected = blocks[0].run(&left, &right, 1, 1, 0).unwrap();
        assert_eq!(expected, 28u32.to_le_bytes());
        assert_eq!(
            machine.run(0, &left, &right, 1, 1, 0).unwrap().as_slice(),
            expected
        );
        let invalid = TxScriptError::InvalidState("invalid arithmetic block".into());
        assert_eq!(machine.run(1, &left, &right, 1, 1, 0).unwrap_err(), invalid);
        assert_eq!(machine.run(0, &left, &right, 0, 1, 0).unwrap_err(), invalid);
        assert!(Machine::new(&[]).is_err());
        assert!(decode(&[]).unwrap().is_empty()); // V1 permits an empty dictionary.
    }
}

#[test]
fn mode_contract() {
    let (t, entry) = tx(&[OpTrue], &[]);
    let e = &entry;
    setup!(vm, t, e);
    for (name, reference, fuse, auto) in [
        ("v3", false, true, true),
        ("direct", false, true, true),
        ("binary_native", false, true, true),
        ("auto", false, false, true),
        ("v2_fused", false, true, false),
        ("transparent", false, true, false),
        ("v2", false, false, false),
        ("ross", false, false, false),
        ("ross_region", false, false, false),
        ("reference", true, false, false),
        ("v3", false, true, true),
        ("unknown", true, false, false),
    ] {
        vm.bench_mode(name, 41);
        let w = vm.bench_work();
        assert_eq!(
            (w.reference, w.fuse, w.auto, w.limit),
            (reference, fuse, auto, 41),
            "{name}"
        );
    }
}

#[test]
fn replace_dictionary_contract() {
    let product = compiler::program(2147483647, true, 1, 1, false, true);
    let mut sum = product.clone();
    assert_eq!(sum[10], 2);
    sum[10] = 0;
    let args = [&4u32.to_le_bytes()[..], &7u32.to_le_bytes()[..]];
    let code = [2, 1, 16, 129, 128, 1, 1, 0];
    let mut script = hybrid(&product, &args, &code);
    script.push(OpDrop);
    script.extend(hybrid(&sum, &args, &code));
    let ok = boundaries(&script, &[], HYBRID);
    assert_eq!(
        ok.regions,
        [vec![28u32.to_le_bytes()], vec![11u32.to_le_bytes()]]
    );
    assert_eq!((ok.calls, ok.ticks, ok.physical), (2, 82, 66));

    // A failed second installation must keep the earlier charges.
    script = hybrid(&product, &args, &code);
    push(&mut script, &sum[..1]);
    script.push(OpDefinePlans);
    let bad = compare(&script, &[], HYBRID, u64::MAX, 41);
    assert_eq!(
        bad.verdict,
        Err(TxScriptError::InvalidState(
            "invalid arithmetic block".into()
        ))
    );
    assert_eq!((bad.calls, bad.ticks, bad.physical), (1, 41, 34));
}

#[derive(Debug, PartialEq, Eq)]
struct Observation {
    verdict: Result<(), TxScriptError>,
    data: Vec<Vec<u8>>,
    alt: Vec<Vec<u8>>,
    regions: Vec<Vec<Vec<u8>>>,
    host: u64,
    sig_ops: u16,
    ticks: u64,
    physical: u64,
    calls: u64,
    reads: u64,
}

// Fingerprints only for the pinned test corpus, never a wire encoding.
// Frame every variable-size sequence to distinguish empty, split and joined outputs.
fn frame(hash: &mut Sha256, bytes: &[u8]) {
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

fn record(hash: &mut Sha256, result: &Observation) {
    frame(hash, format!("{:?}", result.verdict).as_bytes());
    for n in [
        result.host,
        u64::from(result.sig_ops),
        result.ticks,
        result.physical,
        result.calls,
        result.reads,
        result.regions.len() as u64,
    ] {
        hash.update(n.to_le_bytes());
    }
    for stack in [&result.data, &result.alt]
        .into_iter()
        .chain(&result.regions)
    {
        hash.update((stack.len() as u64).to_le_bytes());
        for item in stack {
            frame(hash, item);
        }
    }
}

fn observe(t: &Transaction, e: &UtxoEntry, mode: &str, host: u64, ticks: u64) -> Observation {
    setup!(vm, t, e, host);
    vm.bench_mode(mode, ticks);
    vm.region_trace = Some(vec![]);
    let verdict = vm.execute();
    let w = vm.bench_work();
    let stacks = vm.stacks();
    let mut data = stacks.dstack.iter().map(|x| x.to_vec()).collect();
    let mut alt = stacks.astack.iter().map(|x| x.to_vec()).collect();
    // execute() consumes the truth value. Capture the raw bytes before that pop.
    if verdict.is_ok() || verdict == Err(TxScriptError::EvalFalse) {
        setup!(raw, t, e, host);
        raw.bench_mode(mode, ticks);
        if let Ok(stacks) = raw.execute_and_return_stacks() {
            data = stacks.dstack.iter().map(|x| x.to_vec()).collect();
            alt = stacks.astack.iter().map(|x| x.to_vec()).collect();
        } else {
            assert!(verdict.is_err(), "successful script did not replay");
        }
    }
    Observation {
        verdict,
        regions: vm.region_trace.take().unwrap(),
        data,
        alt,
        host: vm.used_script_units().0,
        sig_ops: vm.used_sig_ops(),
        ticks: w.used,
        physical: w.physical,
        calls: w.calls,
        reads: w.reads,
    }
}

fn compare(script: &[u8], payload: &[u8], modes: &[&str], host: u64, ticks: u64) -> Observation {
    let (t, e) = tx(script, payload);
    let expected = observe(&t, &e, modes[0], host, ticks);
    for &mode in &modes[1..] {
        let actual = observe(&t, &e, mode, host, ticks);
        assert_eq!(
            actual,
            expected,
            "{} vs {mode}, host {host}, ticks {ticks}, script {:02x?}",
            modes[0],
            &script[..script.len().min(48)]
        );
    }
    expected
}

const ORIGINAL: &[&str] = &["ross", "reference", "transparent", "binary_native"];
const HYBRID: &[&str] = &["reference", "v2", "v2_fused", "auto", "v3", "direct"];

fn boundaries(script: &[u8], payload: &[u8], modes: &[&str]) -> Observation {
    let ok = compare(script, payload, modes, u64::MAX, 1 << 36);
    assert_eq!(ok.verdict, Ok(()));
    assert_eq!(compare(script, payload, modes, ok.host, ok.ticks), ok);
    if ok.host != 0 {
        let low = compare(script, payload, modes, ok.host - 1, ok.ticks);
        assert!(matches!(
            low.verdict,
            Err(TxScriptError::ExceededCommittedScriptUnits { .. })
        ));
    }
    if ok.ticks != 0 {
        let low = compare(script, payload, modes, ok.host, ok.ticks - 1);
        assert_eq!(
            low.verdict,
            Err(TxScriptError::InvalidState("vector budget".into()))
        );
    }
    ok
}

fn hybrid(dict: &[u8], args: &[&[u8]], code: &[u8]) -> Vec<u8> {
    let mut s = vec![];
    push(&mut s, dict);
    s.push(OpDefinePlans);
    for a in args {
        push(&mut s, a);
    }
    push(&mut s, code);
    s.push(OpRegion);
    s
}

#[test]
fn transparent_contract() {
    let read = [0, 84, OpTxPayloadSubstr];
    assert_eq!(
        boundaries(&read, &[1, 2, 3, 4], ORIGINAL).data,
        [vec![1, 2, 3, 4]]
    );
    for s in [
        &read[..],
        &[0, OpPick],
        &[0, OpRoll],
        &[0, 81, OpSubstr],
        &[81, 82, 81, OpSubstr],
        &[81, 81, OpFieldDot],
        &[81, 82, 81, 81, OpFieldDot],
        &[81, 82, 0, 0, 81, 81, OpFieldBitProduct],
        &[0, OpGather],
        &[81, 81, 81, OpGather],
        &[81, 2, 1, 0, 81, OpGather],
    ] {
        assert!(compare(s, &[], ORIGINAL, u64::MAX, 100).verdict.is_err());
    }
}

#[test]
fn residue_contract() {
    let p = 2147483647u32;
    let d = compiler::program(p, true, 1, 1, true, true);
    let s = hybrid(
        &d,
        &[&1u32.to_le_bytes(), &p.to_le_bytes(), &[]],
        &[3, 1, 16, 130, 129, 1, 1, 128, 0, 0],
    );
    assert_eq!(
        compare(&s, &[], HYBRID, u64::MAX, 41).verdict,
        Err(TxScriptError::InvalidState(
            "invalid arithmetic block".into()
        ))
    );
}

#[test]
fn default_contract() {
    let d = compiler::program(2147483647, true, 1, 1, false, true);
    let args = [&4u32.to_le_bytes()[..], &7u32.to_le_bytes()[..]];
    let s = hybrid(&d, &args, &[2, 1, 16, 129, 128, 1, 1, 0]);
    let (t, entry) = tx(&s, &[]);
    let e = &entry;
    setup!(vm, t, e);
    assert_eq!(vm.execute(), Ok(()));
    let w = vm.bench_work();
    assert!(w.reference && !w.auto && !w.fuse);
    assert_eq!(
        (w.hits, w.groups, w.calls, w.used, w.physical),
        (0, 0, 1, 41, 33)
    );
    vm.bench_mode("unknown", 100);
    assert!(vm.bench_work().reference);
    let ok = boundaries(&s, &[], HYBRID);
    assert_eq!(ok.data, [28u32.to_le_bytes()]);
    assert_eq!(ok.regions, [ok.data.clone()]);
    assert_eq!((ok.ticks, ok.physical), (41, 33));
    for mode in HYBRID {
        for extra in [0, 1] {
            setup!(vm, t, e);
            vm.bench_mode(mode, 41);
            vm.bench_guard_used((1 << 32) - ok.physical + extra);
            let result = vm.execute();
            if extra == 0 {
                assert_eq!(result, Ok(()));
            } else {
                assert_eq!(
                    result,
                    Err(TxScriptError::InvalidState("invalid fused operand".into()))
                );
            }
            let w = vm.bench_work();
            assert_eq!((w.physical, w.used), ((1 << 32) + extra, 41));
        }
    }
}

// Read archived wire bytes directly. No translation from one mode to another.
#[test]
fn corpus_contract() {
    let fixtures = env::var("FIXTURES").unwrap();
    let root = format!("{fixtures}/../..");
    let mut transcripts = String::new();
    let mut scripts = 0;
    let mut negatives = 0;
    for (dir, archive) in [
        (fixtures, format!("{root}/reference")),
        (
            format!("{root}/whir/fixtures"),
            format!("{root}/reference/whir"),
        ),
    ] {
        let mut names = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|f| {
                let name = f.unwrap().file_name().into_string().unwrap();
                name.strip_suffix("-0.bin").map(str::to_owned)
            })
            .collect::<Vec<_>>();
        names.sort();
        for name in names {
            if archive.ends_with("/whir") && !name.starts_with("whir-") {
                continue;
            }
            let stem = format!("{dir}/{name}-0");
            let payload = fs::read(format!("{stem}.dat")).unwrap();
            let offsets = tamper_offsets(&name, &stem, &payload);
            for (file, modes) in [
                (format!("{stem}.bin"), ORIGINAL),
                (format!("{archive}/{name}-v2.bin"), HYBRID),
                (format!("{archive}/{name}-direct.bin"), HYBRID),
            ] {
                if !std::path::Path::new(&file).is_file() {
                    continue;
                }
                let s = fs::read(&file).unwrap();
                println!("checking {file}");
                let mut hash = Sha256::new();
                hash.update(b"verifier-lab-1");
                frame(&mut hash, &s);
                frame(&mut hash, &payload);
                record(&mut hash, &boundaries(&s, &payload, modes));
                scripts += 1;
                for &at in &offsets {
                    let mut bad = payload.clone();
                    bad[at] ^= 1;
                    let rejected = compare(&s, &bad, modes, u64::MAX, 1 << 36);
                    assert!(rejected.verdict.is_err());
                    hash.update((at as u64).to_le_bytes());
                    record(&mut hash, &rejected);
                    negatives += 1;
                }
                let label = std::path::Path::new(&file)
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap();
                transcripts.push_str(&format!("{:x}  {label}\n", hash.finalize()));
            }
        }
    }
    assert_eq!((scripts, negatives), (31 + 26 + 3, 362));
    let results = env::var("RESULTS").unwrap();
    fs::write(format!("{results}/conformance.sha256"), &transcripts).unwrap();
    let expected = fs::read_to_string(format!("{root}/lab/conformance.sha256")).unwrap();
    assert_eq!(
        transcripts, expected,
        "archived wire or observed semantics changed"
    );
    println!("Compared {scripts} fixed scripts and {negatives} modified payloads");
}

#[test]
fn control_contract() {
    let d = compiler::program(2147483647, true, 1, 1, false, true);
    let mut s = hybrid(&d, &[], &[0, 1, 0, 1, 7, 0]);
    *s.last_mut().unwrap() = OpRegionControl;
    for modes in [ORIGINAL, HYBRID] {
        assert_eq!(
            compare(&s, &[], modes, u64::MAX, 0).verdict,
            Err(TxScriptError::InvalidState(
                "benchmark control disabled".into()
            ))
        );
    }
}

#[test]
fn region_contract() {
    let d = compiler::program(2147483647, true, 1, 1, false, true);
    // Repeated export, last use, stack depth, selector and indexed-read padding.
    let cases: &[(&[u8], &[u8])] = &[
        (&[1, 1, 1, 0, 2, 2, 0, 0, 1, 67, 1, 128, 2], &[9, 3]),
        (&[1, 1, 0, 2, 7, 8, 0, 2, 1, 255, 5, 0, 1, 1, 2], &[8, 0]),
        (
            &[1, 1, 0, 2, 7, 8, 0, 4, 1, 0, 255, 255, 4, 0, 1, 1, 2],
            &[8, 0],
        ),
        (&[1, 1, 0, 129, 128, 0, 4, 0], &[4]),
    ];
    for &(code, want) in cases {
        let s = hybrid(&d, &[&[3]], code);
        assert_eq!(boundaries(&s, &[9, 8], HYBRID).data, [want]);
    }
    for code in [
        &[][..],
        &[0],
        &[2, 0],
        &[0, 1, 0],
        &[0, 1, 1, 0, 3, 0],
        &[0, 1, 0, 255, 255, 255, 0],
        &[0, 0, 64],
        &[0, 0, 6],
        &[0, 0, 2, 0, 0, 0],
        &[0, 0, 16, 128, 128, 1, 1],
        &[0, 0, 17, 128, 128, 1, 1],
        &[0, 1, 0, 1, 3, 0, 1, 4, 67, 0, 1, 0],
        &[0, 0, 4, 128, 128, 0],
        &[0, 0, 5, 128, 128, 1],
        &[0, 0, 3, 129, 128],
        &[0, 0, 67, 128, 128],
        &[0, 0, 4, 128, 128, 1],
    ] {
        let s = hybrid(&d, &[&[3]], code);
        assert!(compare(&s, &[], HYBRID, u64::MAX, 100).verdict.is_err());
    }
    let dup = hybrid(&d, &[], &[0, 2, 0, 1, 3, 2, 0, 0, 1, 1, 1]);
    let observed = compare(&dup, &[], HYBRID, u64::MAX, 0);
    assert_eq!(observed.verdict, Err(TxScriptError::CleanStack(1)));
    assert_eq!(observed.data, [vec![3], vec![3]]);
}

#[test]
fn limits_contract() {
    use kaspa_txscript::{MAX_SCRIPT_ELEMENT_SIZE, MAX_STACK_SIZE};
    let d = compiler::program(2147483647, true, 1, 1, false, true);
    for extra in [0, 1] {
        let mut code = vec![0, 1];
        code.extend([0, 1, 7].repeat(128 + extra));
        code.push(127);
        let s = hybrid(&d, &[], &code);
        assert_eq!(
            compare(&s, &[], HYBRID, u64::MAX, 0).verdict.is_ok(),
            extra == 0
        );

        let s = hybrid(&d.repeat(256 + extra), &[], &[0, 1, 0, 1, 7, 0]);
        assert_eq!(
            compare(&s, &[], HYBRID, u64::MAX, 0).verdict.is_ok(),
            extra == 0
        );

        let mut s = vec![81; MAX_STACK_SIZE - 1 + extra];
        s.extend([0, OpPick]);
        s.extend(vec![OpDrop; MAX_STACK_SIZE - 1 + extra]);
        let got = compare(&s, &[], ORIGINAL, u64::MAX, 0);
        if extra == 0 {
            assert_eq!(got.verdict, Ok(()));
        } else {
            assert_eq!(
                got.verdict,
                Err(TxScriptError::StackSizeExceeded(
                    MAX_STACK_SIZE + 1,
                    MAX_STACK_SIZE
                ))
            );
        }

        // Each 1 MB payload read and each exported copy costs 1 MB of the 16 MB cap.
        let payload = vec![1; MAX_SCRIPT_ELEMENT_SIZE];
        let mut code = vec![0, 1];
        code.extend([1, 0, 0xc0, 0x84, 0x3d].repeat(15 + extra));
        code.push(0);
        let s = hybrid(&d, &[], &code);
        assert_eq!(
            compare(&s, &payload, HYBRID, u64::MAX, 0).verdict.is_ok(),
            extra == 0
        );
    }
    let skip = [
        0,
        OpIf,
        OpDefinePlans,
        OpRegion,
        0,
        81,
        OpTxPayloadSubstr,
        OpEndIf,
        81,
    ];
    let skipped = compare(&skip, &[], HYBRID, u64::MAX, 0);
    assert_eq!(
        (skipped.verdict, skipped.physical, skipped.ticks),
        (Ok(()), 0, 0)
    );
}

#[test]
fn dictionary_contract() {
    let p = 2147483647;
    let d = compiler::program(p, true, 1, 1, false, true);
    let args = [&4u32.to_le_bytes()[..], &7u32.to_le_bytes()[..]];
    let code = [2, 1, 16, 129, 128, 1, 1, 0];
    for i in 0..d.len() {
        let s = hybrid(&d[..i], &args, &code);
        assert!(compare(&s, &[], HYBRID, u64::MAX, 41).verdict.is_err());
        for x in [0, 1, 2, 15, 16, 127, 255] {
            let mut edited = d.clone();
            edited[i] = x;
            compare(&hybrid(&edited, &args, &code), &[], HYBRID, u64::MAX, 41);
        }
    }
    for i in 0..code.len() {
        for x in 0..=255 {
            let mut edited = code;
            edited[i] = x;
            compare(&hybrid(&d, &args, &edited), &[], HYBRID, u64::MAX, 41);
        }
    }
}

#[test]
fn activation_contract() {
    for op in [
        OpDefineBlocks,
        OpEvalBlock,
        OpDefinePlans,
        OpRegion,
        OpRegionControl,
    ] {
        for mode in ORIGINAL.iter().chain(HYBRID).chain(["ross_region"].iter()) {
            for active_branch in [false, true] {
                let branch = if active_branch { OpTrue } else { 0 };
                let (t, entry) = tx(&[branch, OpIf, op, OpElse, OpTrue, OpEndIf], &[]);
                let e = &entry;
                setup!(vm, t, e, u64::MAX, false);
                vm.bench_mode(mode, 0);
                let got = vm.execute();
                if active_branch {
                    assert!(matches!(got, Err(TxScriptError::InvalidOpcode(_))));
                } else {
                    assert_eq!(got, Ok(()));
                }
                let w = vm.bench_work();
                assert_eq!((w.used, w.physical, w.calls, w.reads), (0, 0, 0, 0));
            }
        }
    }
}

#[test]
fn unactivated_host_contract() {
    // A host Gather has no lab budget before activation. Enabling an optimizer
    // must never activate the additional meter or alter the host verdict.
    let (t, entry) = tx(&[1, 7, 2, 0, 0, 81, OpGather], &[]);
    let e = &entry;
    for mode in ORIGINAL.iter().chain(HYBRID) {
        setup!(vm, t, e, u64::MAX, false);
        vm.bench_mode(mode, 0);
        assert_eq!(vm.execute(), Ok(()));
        let w = vm.bench_work();
        assert_eq!((w.used, w.groups, w.reads), (0, 0, 0));
        setup!(vm, t, e, u64::MAX, true);
        vm.bench_mode(mode, 0);
        assert_eq!(
            vm.execute(),
            Err(TxScriptError::InvalidState("vector budget".into()))
        );
    }
}

#[test]
fn shape_contract() {
    // Initialization, both broadcasts, all selector bits inactive. The virtual
    // work bound applies even though no arithmetic gates need to execute.
    fn shape(n: u8, m: usize, gates: u8) -> Observation {
        let mut d = vec![17, 0, 0, 0, 15, 1, 1, 1, 0, gates];
        d.extend([0, 0, 0].repeat(gates as usize));
        d.push(3);
        let mut code = vec![3, 1, 16, 130, 129, n];
        let mut rows = m;
        while rows >= 128 {
            code.push(rows as u8 | 128);
            rows >>= 7;
        }
        code.extend([rows as u8, 128, 0, 0]);
        let s = hybrid(
            &d,
            &[&1u32.to_le_bytes(), &vec![0; 4 * n as usize], &[]],
            &code,
        );
        compare(&s, &[], HYBRID, u64::MAX, 1 << 36)
    }
    let exact = shape(4, 250_000, 26);
    assert_eq!(exact.verdict, Ok(()));
    assert_eq!(exact.data[0].len(), 1_000_000);
    assert_eq!(exact.ticks, 1_000_052);
    for failed in [
        shape(1, 250_001, 0),
        shape(5, 200_001, 0),
        shape(4, 250_000, 27),
        shape(64, 1, 0),
    ] {
        assert_eq!(
            failed.verdict,
            Err(TxScriptError::InvalidState(
                "invalid arithmetic block".into()
            ))
        );
        assert_eq!(failed.ticks, 0);
    }
    assert_eq!(shape(63, 1, 0).verdict, Ok(()));
}

// Exercise every family checked algebraically by scripts/identities.py.
// One row, a partial four-lane group, and a full eight-lane group plus a tail.
#[test]
fn recognition_contract() {
    let mut cases = 0;
    let mut digest = Sha256::new();
    for p in [2147483647u32, 2013265921, 2130706433] {
        for tower in [true, false] {
            for a in [1, 2, 4] {
                for b in [1, 2, 4] {
                    if !tower && (p == 2147483647 || a == 2 || b == 2) {
                        continue;
                    }
                    for mask in [false, true] {
                        let dict = compiler::program(p, tower, a, b, mask, true);
                        frame(&mut digest, &dict);
                        for rows in [1, 3, 9] {
                            check_rows(&mut digest, &dict, p, a, b, mask, rows);
                        }
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 70);
    let fingerprint = format!("{:x}", digest.finalize());
    eprintln!("Recognition observations {fingerprint}");
    assert_eq!(
        fingerprint, "562cd1310364ad578cf47c6352ad2496bc0cb8dde33f335f860b147688118040",
        "inspect the first changed recognition case before updating this snapshot"
    );
}

fn check_rows(
    digest: &mut Sha256,
    dict: &[u8],
    p: u32,
    a: usize,
    b: usize,
    mask: bool,
    rows: usize,
) {
    let words = |n: usize, seed: usize| -> Vec<u8> {
        let values = [p - 1, 1, p - 2, 7, 0, p / 2, 19];
        (0..n)
            .flat_map(|i| values[(i + seed) % values.len()].to_le_bytes())
            .collect()
    };
    let left = words(a * rows * if mask { 1 } else { 3 }, 0);
    let mut right = words(b * 3 * if mask { rows } else { 1 }, 2);
    let script = |right: &[u8], selector: u8| {
        let mut s = if mask {
            // Skip bit zero, then process three columns in little-endian order.
            hybrid(
                dict,
                &[&left, right, &[selector]],
                &[3, 1, 16, 130, 129, 3, rows as u8, 128, 1, 0],
            )
        } else {
            hybrid(
                dict,
                &[&left, right],
                &[2, 1, 16, 129, 128, 3, rows as u8, 0],
            )
        };
        // A zero output is valid. Inspect the exported bytes before dropping it.
        s.extend([OpDrop, OpTrue]);
        s
    };
    let s = script(&right, 0b1010);
    let ok = boundaries(&s, &[], HYBRID);
    assert_eq!(ok.regions[0][0].len(), 4 * rows * a.max(b));
    let (t, entry) = tx(&s, &[]);
    let e = &entry;
    setup!(vm, t, e);
    vm.bench_mode("v3", ok.ticks);
    assert_eq!(vm.execute(), Ok(()));
    assert_eq!(vm.bench_work().hits, 1, "missed descriptor {dict:02x?}");
    frame(digest, &s);
    record(digest, &ok);

    // The last word in a partial group must be checked even for an all-zero mask.
    right
        .rchunks_exact_mut(4)
        .next()
        .unwrap()
        .copy_from_slice(&p.to_le_bytes());
    let invalid = script(&right, 0);
    let err = compare(&invalid, &[], HYBRID, u64::MAX, ok.ticks);
    assert_eq!(
        err.verdict,
        Err(TxScriptError::InvalidState(
            "invalid arithmetic block".into()
        ))
    );
    assert_eq!(err.ticks, ok.ticks);
    frame(digest, &invalid);
    record(digest, &err);
}

// The benchmark API can switch paths between individual execute_opcode calls.
// Scripts themselves cannot. Preserve each interpreter's installed dictionary.
#[test]
fn mode_switch_contract() {
    let product = compiler::program(2147483647, true, 1, 1, false, true);
    let mut sum = product.clone();
    sum[10] = 0;
    let (t, entry) = tx(&[OpTrue], &[]);
    let e = &entry;
    for control in [false, true] {
        setup!(vm, t, e);
        let modes = if control {
            ["v2", "reference"]
        } else {
            ["reference", "v2"]
        };
        for (mode, dictionary) in modes.into_iter().zip([&product, &sum]) {
            vm.bench_mode(mode, 41);
            let mut bytes = vec![];
            push(&mut bytes, dictionary);
            bytes.push(OpDefinePlans);
            for op in parse_script::<_, SigHashReusedValuesUnsync>(&bytes) {
                vm.execute_opcode(op.unwrap()).unwrap();
            }
        }
        let mut bytes = vec![];
        push(&mut bytes, &4u32.to_le_bytes());
        push(&mut bytes, &7u32.to_le_bytes());
        push(&mut bytes, &[2, 1, 16, 129, 128, 1, 1, 0]);
        if control {
            vm.bench_mode("ross_region", 41);
        }
        bytes.push(if control { OpRegionControl } else { OpRegion });
        let result = parse_script::<_, SigHashReusedValuesUnsync>(&bytes)
            .try_for_each(|op| vm.execute_opcode(op.unwrap()));
        if control {
            assert_eq!(result, Err(TxScriptError::InvalidState("no field".into())));
        } else {
            assert_eq!(result, Ok(()));
            assert_eq!(
                vm.stacks().dstack.last().unwrap().as_slice(),
                28u32.to_le_bytes()
            );
        }
    }
}

// Small adoption walkthrough. Build the redeem script once. Use it in transactions
// with different payloads. The interpreter never sees the author's source.
#[test]
fn payload_verifier_contract() {
    let modulus = 2_147_483_647u32;
    let dictionary = compiler::program(modulus, true, 1, 1, false, true);
    let region = [
        1, 1, // Replace one stack item and export one result.
        1, 0, 4, // Buffer 0 = payload bytes [0, 4).
        16, 0, 128, 1, 1, // Buffer 1 = block 0(buffer 0, stack top), 1 column, 1 row.
        1, // Export buffer 1.
    ];
    let mut script = vec![OpTxPayloadLen, Op4, OpNumEqualVerify];
    script.extend(hybrid(&dictionary, &[&7u32.to_le_bytes()], &region));
    push(&mut script, &28u32.to_le_bytes());
    script.push(OpEqual);
    assert_eq!(script.len(), 46);

    let valid = boundaries(&script, &4u32.to_le_bytes(), HYBRID);
    assert_eq!(valid.regions, [vec![28u32.to_le_bytes()]]);
    assert_eq!(valid.ticks, 41);
    let wrong = compare(&script, &5u32.to_le_bytes(), HYBRID, u64::MAX, 41);
    assert_eq!(wrong.regions, [vec![35u32.to_le_bytes()]]);
    assert_eq!(wrong.verdict, Err(TxScriptError::EvalFalse));
    assert_eq!(wrong.ticks, 41);

    // Reducing this input would turn it into 4 and allow the spend.
    let noncanonical = (modulus + 4).to_le_bytes();
    let bad = compare(&script, &noncanonical, HYBRID, u64::MAX, 41);
    assert_eq!(
        bad.verdict,
        Err(TxScriptError::InvalidState(
            "invalid arithmetic block".into()
        ))
    );
    assert_eq!(bad.ticks, 41);
    assert!(bad.regions.is_empty());

    for payload in [&[4, 0, 0][..], &[4, 0, 0, 0, 0]] {
        let bad = compare(&script, payload, HYBRID, u64::MAX, 41);
        assert_eq!(bad.verdict, Err(TxScriptError::VerifyError));
        assert_eq!((bad.ticks, bad.physical), (0, 0));
        assert!(bad.regions.is_empty());
    }
    println!(
        "README redeem script ({} bytes) {script:02x?}",
        script.len()
    );
    println!("Payload 4 gives 28 and passes. Payload 5 gives 35 and fails.");
}

// Worked examples in docs/hybrid.md. A new gate sequence needs no new opcode.
#[test]
fn hybrid_arithmetic_examples_contract() {
    let args = [&4u32.to_le_bytes()[..], &7u32.to_le_bytes()[..]];
    let region = [2, 1, 16, 129, 128, 1, 1, 0];
    let dot = compiler::program(2147483647, true, 1, 1, false, true);
    assert_eq!(&dot[10..], &[2, 4, 5, 0, 3, 6, 7]);
    // Two triples encode the gates. Register 7 is the output in all three cases.
    for (gates, result, hits) in [
        ([2, 4, 5, 0, 3, 6], 28u32, 1), // state + a * b
        ([0, 4, 5, 0, 3, 6], 11, 0),    // state + (a + b)
        ([0, 4, 5, 2, 4, 6], 44, 0),    // a * (a + b)
    ] {
        let mut program = dot.clone();
        program[10..16].copy_from_slice(&gates);
        let script = hybrid(&program, &args, &region);
        assert_eq!(script.len(), 39);
        let ok = boundaries(&script, &[], HYBRID);
        assert_eq!(ok.data, [result.to_le_bytes()]);
        assert_eq!((ok.ticks, ok.physical, ok.calls), (41, 33, 1));
        let low = compare(&script, &[], HYBRID, u64::MAX, 40);
        assert_eq!(
            low.verdict,
            Err(TxScriptError::InvalidState("vector budget".into()))
        );
        assert_eq!((low.ticks, low.physical, low.calls), (0, 25, 0));
        assert_eq!(low.data, args);
        assert!(low.regions.is_empty());

        // Repeat each mode with fresh engines. Dispatch is predictable within
        // a mode. The comparisons above check the observable result across modes.
        let (t, entry) = tx(&script, &[]);
        for (mode, attempts) in [
            ("reference", 0),
            ("v2", 0),
            ("v2_fused", 0),
            ("auto", hits),
            ("v3", hits),
        ] {
            // A match at installation cannot bypass a failed debit at the call.
            for (limit, expected) in [(41, attempts), (40, 0)] {
                for _ in 0..2 {
                    let (_, _, _, work, _) = measure(&t, &entry, limit == 41, mode, limit);
                    assert_eq!(work.hits, expected, "{mode} at {limit} ticks, {gates:?}");
                    if !work.fuse {
                        assert_eq!(work.groups, 0);
                    }
                }
            }
        }
    }
}

#[test]
fn hybrid_buffer_examples_contract() {
    let dot = compiler::program(2147483647, true, 1, 1, false, true);
    let values = [10u32, 20, 30].map(u32::to_le_bytes).concat();
    let weights = [1u32, 2, 3].map(u32::to_le_bytes).concat();
    // Buffer 0 gathers [30, 10, 0]. Buffer 1 takes its dot product with the weights.
    let region = [3, 1, 5, 130, 129, 4, 16, 0, 128, 3, 1, 1];
    let args = [values.as_slice(), &[2, 0, 255], weights.as_slice()];
    let script = hybrid(&dot, &args, &region);
    let ok = boundaries(&script, &[], HYBRID);
    assert_eq!(ok.data, [50u32.to_le_bytes()]);
    assert_eq!((ok.ticks, ok.reads, ok.calls), (109, 1, 1));
    let low = compare(&script, &[], HYBRID, u64::MAX, 108);
    assert_eq!(
        low.verdict,
        Err(TxScriptError::InvalidState("vector budget".into()))
    );
    assert_eq!((low.ticks, low.reads, low.calls), (50, 1, 0));
    assert_eq!(low.data, args);
    assert!(low.regions.is_empty());

    // Start at 3. The low bit selects 4 and the next bit skips 7.
    let product = compiler::program(2147483647, true, 1, 1, true, true);
    let factors = [4u32, 7].map(u32::to_le_bytes).concat();
    let region = [3, 1, 16, 130, 129, 2, 1, 128, 0, 0];
    let script = hybrid(&product, &[&3u32.to_le_bytes(), &factors, &[1]], &region);
    let ok = boundaries(&script, &[], HYBRID);
    assert_eq!(ok.data, [12u32.to_le_bytes()]);
    assert_eq!((ok.ticks, ok.reads, ok.calls), (46, 0, 1));
}

// Count top-level instructions, skipping pushed data such as the dictionary.
// These are the dependencies of the archived scripts, not a proposed opcode list.
#[test]
fn stwo_opcode_contract() {
    use kaspa_consensus_core::tx::PopulatedTransaction;
    let fixtures = env::var("FIXTURES").unwrap();
    let counts = |script: &[u8]| {
        let mut counts = [0usize; 256];
        for op in parse_script::<PopulatedTransaction, SigHashReusedValuesUnsync>(script) {
            counts[usize::from(op.unwrap().serialize()[0])] += 1;
        }
        counts
    };
    for (queries, dots, products, gathers, regions) in [
        (15, 577, 729, 179, 157),
        (21, 769, 1011, 227, 211),
        (70, 3037, 3594, 196, 653),
    ] {
        let original = fs::read(format!("{fixtures}/stwo-{queries}-0.bin")).unwrap();
        let hybrid = fs::read(format!("{fixtures}/../../reference/stwo-{queries}-v2.bin")).unwrap();
        let ross = counts(&original);
        let lab = counts(&hybrid);
        // The fork's extra instructions start at OpBlake2s (0xdb), which
        // upstream v2.3.0 leaves unknown along with the rest of this range.
        for (script, expected) in [(&ross, 10), (&lab, 9)] {
            let extra = &script[usize::from(OpBlake2s)..=usize::from(OpRegionControl)];
            assert_eq!(extra.iter().filter(|&&n| n != 0).count(), expected);
        }
        for (opcode, before, after) in [
            (OpZkPrecompile, 0, 0),
            (OpFieldDot, dots, 0),
            (OpFieldBitProduct, products, 0),
            (OpGather, gathers, 0),
            (OpDefinePlans, 0, 1),
            (OpRegion, 0, regions),
        ] {
            let i = usize::from(opcode);
            assert_eq!(
                (ross[i], lab[i]),
                (before, after),
                "Stwo {queries}, opcode {opcode:#x}"
            );
        }
        for opcode in [
            OpBlake2s,
            OpHashChain,
            OpFieldDefine,
            OpFieldAdd,
            OpFieldSub,
            OpFieldMul,
            OpFieldInv,
        ] {
            let i = usize::from(opcode);
            assert!(ross[i] > 0);
            assert_eq!(ross[i], lab[i], "Stwo {queries}, opcode {opcode:#x}");
        }

        // The regions still perform the vector work. A hit counts a native
        // attempt, not evidence that the native implementation was correct.
        let payload = fs::read(format!("{fixtures}/stwo-{queries}-0.dat")).unwrap();
        let (transaction, entry) = tx(&hybrid, &payload);
        let (_, _, _, work, _) = measure(&transaction, &entry, true, "auto", 1 << 36);
        assert_eq!(work.calls, (dots + products) as u64);
        assert_eq!(work.reads, gathers as u64);
        assert_eq!(work.hits, work.calls);
        assert_eq!(work.groups, 0);
    }
}

// Measure the pinned host's size limits separately. Passing both is only a
// necessary condition for inclusion. The lab does not price all computation.
#[test]
fn stwo_transaction_size_contract() {
    use kaspa_consensus_core::{
        config::params::MAINNET_PARAMS,
        mass::{MassCalculator, transaction_estimated_serialized_size},
    };

    let fixtures = env::var("FIXTURES").unwrap();
    let calculator = MassCalculator::new_with_consensus_params(&MAINNET_PARAMS);
    for (queries, script_bytes, signature_bytes, estimated_bytes, fits_transient) in [
        (15, 62_938, 62_941, 197_398, true),
        (21, 79_620, 79_625, 264_634, false),
        (70, 248_145, 248_150, 1_108_615, false),
    ] {
        let script = fs::read(format!("{fixtures}/../../reference/stwo-{queries}-v2.bin")).unwrap();
        let payload = fs::read(format!("{fixtures}/stwo-{queries}-0.dat")).unwrap();
        let (transaction, _) = tx(&script, &payload);
        let signature = transaction.inputs[0].signature_script.len();
        let size = transaction_estimated_serialized_size(&transaction);
        let mass = calculator.calc_non_contextual_masses(&transaction);
        assert_eq!(
            (script.len(), signature, size),
            (script_bytes, signature_bytes, estimated_bytes)
        );
        assert!(signature <= MAINNET_PARAMS.max_signature_script_len);
        assert_eq!(
            mass.transient_mass <= MAINNET_PARAMS.block_mass_limits.transient,
            fits_transient
        );
    }

    // Size only. These dummy scripts have no verifier semantics. At this
    // boundary the push prefix has shrunk from five bytes to three.
    let payload = fs::read(format!("{fixtures}/stwo-21-0.dat")).unwrap();
    for (length, fits) in [(64_988, true), (64_989, false)] {
        let (transaction, _) = tx(&vec![0; length], &payload);
        let mass = calculator.calc_non_contextual_masses(&transaction);
        assert_eq!(transaction.inputs[0].signature_script.len(), length + 3);
        assert_eq!(
            mass.transient_mass <= MAINNET_PARAMS.block_mass_limits.transient,
            fits
        );
    }
}

// Use Kaspa's own parser and opcode names for the downloadable listings.
// Keep every push, including the entire arithmetic dictionary and each region.
fn write_script_listing(name: &str, variant: &str, script: &[u8]) {
    use kaspa_consensus_core::tx::PopulatedTransaction;
    use std::fmt::Write;

    let mut text = format!(
        "# {name} / {variant} / {} redeem script bytes\n",
        script.len()
    );
    text.push_str("# Decimal byte offset, then Kaspa instructions. Push data is hexadecimal.\n");
    let mut offset = 0;
    let mut new_line = true;
    for op in parse_script::<PopulatedTransaction, SigHashReusedValuesUnsync>(script) {
        let op = op.unwrap();
        let raw = op.serialize();
        assert_eq!(raw, &script[offset..offset + raw.len()]);
        if new_line {
            write!(text, "{offset:05} ").unwrap();
        }
        write!(text, " {op}").unwrap();
        // Group short push arguments with their consumer.
        new_line = !op.is_push_opcode() || op.len() > 16;
        if new_line {
            text.push('\n');
        }
        offset += raw.len();
    }
    assert_eq!(offset, script.len());
    if !new_line {
        text.push('\n');
    }
    let dir = env::var("RESULTS").unwrap();
    fs::write(format!("{dir}/{name}-{variant}.asm"), text).unwrap();
}

// Capture the operands for the offline walkthrough. Stwo computes its weights
// during verification. SP1 supplies both operands in the section payload.
fn write_dot_trace(name: &str, block: &[u8], weights: &[u8], values: &[u8], output: &[u8]) {
    use faster_hex::hex_string;
    let trace = serde_json::json!({
        "block": hex_string(block),
        "weights": hex_string(weights),
        "values": hex_string(values),
        "output": hex_string(output),
    });
    let dir = env::var("RESULTS").unwrap();
    fs::write(format!("{dir}/{name}-dot.json"), trace.to_string()).unwrap();
}

// The two scripts have distinct commitments and host costs. Check each wire
// against its own reference before comparing the verdict and vector schedule.
fn check_verifier_scripts(
    name: &str,
    original: &[u8],
    program: &[u8],
    payload: &[u8],
) -> Observation {
    let hardcoded = compare(original, payload, ORIGINAL, u64::MAX, 1 << 36);
    let hybrid = compare(program, payload, HYBRID, u64::MAX, 1 << 36);
    assert_eq!(hardcoded.verdict, Ok(()));
    assert_eq!(hybrid.verdict, Ok(()));
    assert_eq!(hardcoded.data, hybrid.data);
    assert_eq!(hardcoded.data, [vec![1]]);
    assert_eq!(
        (hardcoded.ticks, hardcoded.calls, hardcoded.reads),
        (hybrid.ticks, hybrid.calls, hybrid.reads)
    );
    write_script_listing(name, "hardcoded", original);
    write_script_listing(name, "hybrid", program);
    println!(
        "{name} accepted both scripts ({} and {} bytes), {} payload bytes, {} vector ticks",
        original.len(),
        program.len(),
        payload.len(),
        hybrid.ticks
    );
    hybrid
}

#[test]
fn stwo_verifier_scripts_contract() {
    let dir = env::var("FIXTURES").unwrap();
    let original = fs::read(format!("{dir}/stwo-15-0.bin")).unwrap();
    let payload = fs::read(format!("{dir}/stwo-15-0.dat")).unwrap();
    // Rebuild the hybrid script from typed sites in the Stwo generator.
    let ir = fs::read(format!("{dir}/stwo-15.ir")).unwrap();
    let (source, dictionary) = regions::source(&ir);
    let program = regions::compile(&source, &dictionary, &payload, "stwo-15", "reference");
    let archived = fs::read(format!("{dir}/../../reference/stwo-15-v2.bin")).unwrap();
    assert!(program == archived, "Stwo 15 script changed");
    let result = check_verifier_scripts("stwo-15", &original, &program, &payload);

    // First query. Read 152 base-field words at payload offset 43,536.
    // The weights on the stack each have four coordinates.
    let mut dot = vec![OpData1, 39, OpPick];
    push(&mut dot, &[0x10, 0xaa, 0]); // 43,536
    push(&mut dot, &[0x70, 0xac, 0]); // 44,144
    dot.extend([OpTxPayloadSubstr, OpData2, 152, 0, Op1, OpFieldDot]);
    let mut region = vec![];
    push(
        &mut region,
        &[
            0, 1, // Keep the stack and append one result.
            1, 0x90, 0xd4, 2, 0xe0, 4, // Buffer 0 = payload[43536..44144].
            0x91, 0xa7, 0, 0x98, 1, 1, // Block 1, depth 39 and buffer 0, 152 columns, 1 row.
            1, // Export buffer 1.
        ],
    );
    region.push(OpRegion);
    let block = &dictionary[126..164];
    assert_eq!(
        block,
        compiler::program(2_147_483_647, true, 4, 1, false, true)
    );

    // Stop immediately before the common OpFieldAdd to see the result the
    // rest of the verifier actually consumes. The full checks above still run.
    let expected = [
        0x3f, 0x8a, 0x8d, 0x2b, 0x84, 0x63, 0xc3, 0x71, 0x22, 0xe3, 0x07, 0x3d, 0x4f, 0xd6, 0xac,
        0x50,
    ];
    assert_eq!(result.regions[25], [expected]);
    let mut weights = vec![];
    for (script, mode, start, fragment) in [
        (&original, "ross", 28_134, dot),
        (&program, "reference", 28_524, region),
    ] {
        let end = start + fragment.len();
        assert_eq!(&script[start..end], fragment);
        assert_eq!(script[end], OpFieldAdd);
        let (t, entry) = tx(script, &payload);
        let e = &entry;
        setup!(vm, t, e);
        vm.bench_mode(mode, 1 << 36);
        for op in parse_script::<_, SigHashReusedValuesUnsync>(&script[..start]) {
            vm.execute_opcode(op.unwrap()).unwrap();
        }
        let stack = vm.stacks().dstack;
        let operand = stack[stack.len() - 1 - 39].as_slice();
        assert_eq!(operand.len(), 152 * 16);
        if mode == "ross" {
            weights.extend_from_slice(operand);
        } else {
            assert_eq!(weights, operand);
        }
        let before = vm.bench_work().used;
        for op in parse_script::<_, SigHashReusedValuesUnsync>(&fragment) {
            vm.execute_opcode(op.unwrap()).unwrap();
        }
        let output = vm.stacks().dstack.last().unwrap().to_vec();
        assert_eq!(output, expected);
        assert_eq!(vm.bench_work().used - before, 5_504);
        println!("Stwo 15 {mode} at byte {start}, 5504 vector ticks, {output:02x?}");
    }
    write_dot_trace(
        "stwo-15",
        block,
        &weights,
        &payload[43_536..44_144],
        &expected,
    );

    // Later, the same 608 bytes are a Merkle leaf. Both scripts run the
    // identical hash path. Change one sibling and require rejection.
    assert_eq!(&original[29_796..29_831], &program[29_993..30_028]);
    let mut changed = payload;
    changed[52_656] ^= 1;
    for (script, modes) in [(&original, ORIGINAL), (&program, HYBRID)] {
        let rejected = compare(script, &changed, modes, u64::MAX, 1 << 36);
        assert_eq!(rejected.verdict, Err(TxScriptError::VerifyError));
    }
}

#[test]
fn sp1_batch_scripts_contract() {
    let dir = env::var("FIXTURES").unwrap();
    let original = fs::read(format!("{dir}/sp1-Tower-batch-0.bin")).unwrap();
    let payload = fs::read(format!("{dir}/sp1-Tower-batch-0.dat")).unwrap();
    let (source, _, _, dictionary) = lower(&original, &payload, false);
    let program = regions::compile(
        &source,
        &dictionary,
        &payload,
        "sp1-Tower-batch",
        "reference",
    );
    let archived = fs::read(format!("{dir}/../../reference/sp1-Tower-batch-v2.bin")).unwrap();
    assert!(program == archived, "SP1 batching script changed");
    let result = check_verifier_scripts("sp1-Tower-batch", &original, &program, &payload);

    // The region exports the computed value followed by the claimed value.
    let claim = &payload[1720..1736];
    assert_eq!(result.regions, [vec![claim, claim]]);
    assert_eq!(result.ticks, 3_128);
    write_dot_trace(
        "sp1-Tower-batch",
        &dictionary,
        &payload[..1376],
        &payload[1376..1720],
        claim,
    );
    println!("SP1 batching result {claim:02x?}");
}
