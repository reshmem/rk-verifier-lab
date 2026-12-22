//! Live constraint callback for a complete verification of the pinned legacy seal.
//! All other RISC Zero phases remain native. Fixture adapter only.
use super::*;
use kaspa_r0_recursion_legacy::{CIRCUIT, CircuitImpl, control_id::ALLOWED_CONTROL_ROOT};
use risc0_core::field::baby_bear::{BabyBear, BabyBearElem as F, BabyBearExtElem as E};
use risc0_zkp::{
    adapter::{
        CircuitCoreDef, CircuitInfo, MixState, PolyExt, PolyExtStep, PolyExtStepDef, ProtocolInfo,
        TapsProvider,
    },
    core::{digest::Digest, hash::poseidon2::Poseidon2HashSuite},
    taps::TapSet,
    verify::VerificationError,
};
use std::cell::Cell;
struct Live<'a> {
    t: &'a Transaction,
    e: &'a UtxoEntry,
    called: Cell<usize>,
}
impl CircuitCoreDef<BabyBear> for Live<'_> {}
impl TapsProvider for Live<'_> {
    fn get_taps(&self) -> &'static TapSet<'static> {
        CIRCUIT.get_taps()
    }
}
impl CircuitInfo for Live<'_> {
    const CIRCUIT_INFO: ProtocolInfo = CircuitImpl::CIRCUIT_INFO;
    const MIX_SIZE: usize = CircuitImpl::MIX_SIZE;
    const OUTPUT_SIZE: usize = CircuitImpl::OUTPUT_SIZE;
}
impl PolyExt<BabyBear> for Live<'_> {
    fn poly_ext(&self, mix: &E, u: &[E], args: &[&[F]]) -> MixState<E> {
        self.called.set(self.called.get() + 1);
        let mut bytes = &self.t.payload[..];
        let mut consume = |f: F| {
            assert_eq!(&bytes[..4], &f.as_u32().to_le_bytes());
            bytes = &bytes[4..];
        };
        for z in u {
            for j in [0, 2, 1, 3] {
                consume(z.elems()[j])
            }
        }
        for a in args {
            for &x in *a {
                consume(x)
            }
        }
        for j in [0, 2, 1, 3] {
            consume(mix.elems()[j])
        }
        // Assert that the expected output and auxiliary witness satisfy the script.
        let t = self.t;
        let e = self.e;
        setup!(vm, t, e);
        vm.execute().unwrap();
        let f = |i: usize| {
            let v = u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
            assert!(v < 2013265921);
            F::new(v)
        };
        // Non-exhaustive type. verify_validity consumes only .tot.
        let mut state = PolyExtStepDef {
            block: &[PolyExtStep::True],
            ret: 0,
        }
        .step::<BabyBear>(mix, u, args);
        state.tot = E::new(f(0), f(2), f(1), f(3));
        state
    }
}
struct Receipt {
    seal: Vec<u32>,
    cid: Digest,
    idx: u32,
    siblings: Vec<Digest>,
    claim: Digest,
}
impl Receipt {
    fn load() -> Self {
        let read = |name: &str| {
            let file =
                fs::read_to_string(format!("src/zk_precompiles/tests/data/succinct.{name}.hex"))
                    .unwrap();
            let mut v = vec![0; file.trim().len() / 2];
            faster_hex::hex_decode(file.trim().as_bytes(), &mut v).unwrap();
            v
        };
        let digest = |s: &[u8]| Digest::try_from(s).unwrap();
        assert_eq!(read("hashfn"), [1]);
        Self {
            seal: read("seal")
                .chunks_exact(4)
                .map(|x| u32::from_le_bytes(x.try_into().unwrap()))
                .collect(),
            cid: digest(&read("control_id")),
            idx: u32::from_le_bytes(read("control_index").try_into().unwrap()),
            siblings: read("control_digests")
                .chunks_exact(32)
                .map(digest)
                .collect(),
            claim: digest(&read("claim")),
        }
    }
    fn verify<C: CircuitCoreDef<BabyBear>>(&self, c: &C) -> Result<(), VerificationError> {
        let suite = Poseidon2HashSuite::new_suite();
        risc0_zkp::verify::verify(c, &suite, &self.seal, |_, id| {
            let mut v = *id;
            let mut index = self.idx;
            for sibling in &self.siblings {
                v = if index & 1 == 0 {
                    *suite.hashfn.hash_pair(&v, sibling)
                } else {
                    *suite.hashfn.hash_pair(sibling, &v)
                };
                index >>= 1
            }
            if *id == self.cid && v == ALLOWED_CONTROL_ROOT {
                Ok(())
            } else {
                Err(VerificationError::ControlVerificationError { control_id: *id })
            }
        })?;
        let w = |i: usize| F::new_raw(self.seal[i]).as_u32();
        for i in 0..8 {
            if w(i * 2) != ALLOWED_CONTROL_ROOT.as_words()[i]
                || (w(16 + 2 * i) | (w(17 + 2 * i) << 16)) != self.claim.as_words()[i]
            {
                return Err(VerificationError::JournalDigestMismatch);
            }
        }
        Ok(())
    }
}
pub fn bench(dir: &str, count: usize, csv: &mut String) {
    let mut r = Receipt::load();
    let mut batch = vec![];
    for variant in [
        "ross",
        "hybrid_gather",
        "hybrid",
        "ross_no_gather",
        "v2",
        "ross_region",
        "native",
    ] {
        let k = usize::from(matches!(variant, "hybrid" | "ross_no_gather")) * 2;
        let stem = format!("{dir}/r0-Tower-poly-{k}");
        let data = fs::read(format!("{stem}.dat")).unwrap();
        let orig = fs::read(format!("{stem}.bin")).unwrap();
        let (new, dots, bits, table) = lower(&orig, &data, k == 2);
        let native = variant == "native";
        let s = if matches!(variant, "v2" | "ross_region") {
            regions::compile(&new, &table, &data, "r0-live", variant == "ross_region")
        } else if variant.starts_with("hybrid") {
            new
        } else {
            orig
        };
        let (t, e) = tx(&s, &data);
        let label = if native {
            "r0-live,native,0,0,0,0,1".to_string()
        } else {
            format!(
                "r0-live,{variant},{},{},{dots},{bits},1",
                s.len(),
                data.len()
            )
        };
        batch.push((label, native, t, e));
    }
    for j in 0..count + 5 {
        for i in 0..batch.len() {
            let (label, native, t, e) = &batch[(i + j) % batch.len()];
            let c = Live {
                t,
                e,
                called: Cell::new(0),
            };
            let check = |r: &Receipt| {
                if *native {
                    r.verify(&CIRCUIT)
                } else {
                    r.verify(&c)
                }
            };
            if j == 0 {
                r.claim = Digest::default();
                assert!(check(&r).is_err());
                r = Receipt::load();
                c.called.set(0);
            }
            let base = memory::begin();
            let t0 = Instant::now();
            let ok = black_box(check(&r));
            let ns = t0.elapsed().as_nanos();
            let (peak, total) = memory::end(base);
            ok.unwrap();
            assert_eq!(c.called.get(), usize::from(!native));
            if j >= 5 {
                csv.push_str(&format!("{label},{},{ns},{peak},{total}\n", j - 5))
            }
        }
    }
}
