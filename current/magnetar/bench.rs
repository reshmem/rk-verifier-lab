#[cfg(feature = "count")]
mod memory;
#[cfg(not(feature = "count"))]
mod memory {
    pub fn begin() -> usize {
        0
    }
    pub fn end(_: usize) -> (usize, usize) {
        (0, 0)
    }
}
use om_sumcheck::adapter::*;
use std::{fs, hint::black_box, time::Instant};
fn main() {
    let count = std::env::var("REPS").unwrap().parse::<usize>().unwrap();
    println!(
        "fixture,variant,rep,ns,peak_heap_bytes,allocation_bytes,proof_B,callback_B,calls,logical_gates,invalid_rejected"
    );
    for name in ["fib", "keccak-f1600"] {
        let read = |ext: &str| fs::read(format!("bench/{name}.{ext}")).unwrap();
        let (vk, inst, proof) = (read("vk"), read("inst"), read("pf"));
        let verify = |p: &[u8]| om_sdk::verify_bytes(&vk, &inst, p).is_ok();
        begin(1, &[], false);
        assert!(verify(&proof));
        fs::write(format!("bench/{name}.trace"), trace()).unwrap();
        let (sizes, calls, _) = end();
        assert!(calls > 0);
        let code = source(&sizes);
        fs::write(format!("bench/{name}.dag"), &code).unwrap();
        eprintln!("{name}: {sizes:?}, {calls} calls, {} B", code.len());
        let variants = [
            (0, "native", &[][..]),
            (2, "gf_dag", &code[..]),
            (3, "gf_auto", &code[..]),
        ];
        for (mode, _, src) in variants {
            begin(mode, src, true);
            assert!(verify(&proof));
            end();
            for off in [0, proof.len() / 2, proof.len() - 1] {
                let mut bad = proof.clone();
                bad[off] ^= 1;
                begin(mode, src, false);
                assert!(!verify(&bad));
                end();
            }
        }
        for j in 0..count + 5 {
            for i in 0..3 {
                let (mode, label, src) = variants[(j + i) % 3];
                let base = memory::begin();
                let t = Instant::now();
                begin(mode, src, false);
                let ok = black_box(verify(&proof));
                let (_, c, w) = end();
                let ns = t.elapsed().as_nanos();
                let (peak, total) = memory::end(base);
                assert!(ok);
                if mode > 0 {
                    assert_eq!(calls, c);
                }
                if j >= 5 {
                    println!(
                        "{name},{label},{},{ns},{peak},{total},{},{},{c},{w},3",
                        j - 5,
                        proof.len(),
                        src.len()
                    )
                }
            }
        }
    }
}
