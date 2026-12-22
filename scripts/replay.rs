// Appended to the two existing benchmark drivers in a disposable Cargo workspace.
#[test]
fn replay() {
    use std::fmt::Write;
    let root = std::path::PathBuf::from(env::var("BASE").unwrap());
    let mut csv = String::new();
    for name in env::var("CASES").unwrap().split(',') {
        let (archive, fixtures) = if name.starts_with("whir-") {
            ("reference/whir", "whir/fixtures")
        } else {
            ("reference", "lab/fixtures")
        };
        let script = fs::read(root.join(format!("{archive}/{name}-v2.bin"))).unwrap();
        let payload = fs::read(root.join(format!("{fixtures}/{name}-0.dat"))).unwrap();
        let mut cases = vec![
            ("reference", tx(&script, &payload)),
            ("v3", tx(&script, &payload)),
        ];
        // Recheck the largest slowdown in the broad run on its own control wire.
        if name == "sp1-Tower-batch" {
            let original = fs::read(root.join(format!("{fixtures}/{name}-0.bin"))).unwrap();
            let (source, _, _, table) = lower(&original, &payload, false);
            let control = regions::compile(&source, &table, &payload, name, "ross_region");
            fs::write(root_for_results().join("control.bin"), &control).unwrap();
            cases.push(("ross_region", tx(&control, &payload)));
        }
        let count = if FILE == "alloc" {
            3
        } else if script.len() < 5000 {
            101
        } else {
            10
        };
        for i in 0..5 + count {
            for j in 0..cases.len() {
                let (mode, (t, entry)) = &cases[(i + j) % cases.len()];
                let (ns, peak, total, w, host) = measure(t, entry, true, mode, 1 << 36);
                if i >= 5 {
                    writeln!(
                        csv,
                        "{name},{mode},{ns},{peak},{total},{host},{},{},{},{}",
                        w.used, w.physical, w.calls, w.reads
                    )
                    .unwrap();
                }
            }
        }
    }
    fs::write(root_for_results().join("samples.csv"), csv).unwrap();
}

fn root_for_results() -> std::path::PathBuf {
    env::var("RESULTS").unwrap().into()
}
