from pathlib import Path
p=Path('Cargo.toml')
p.write_text(p.read_text()+'\n[dev-dependencies.p3-koala-bear]\nversion="=0.7.0"\n')
p=Path('src/lib.rs')
p.write_text(p.read_text()+'''
extern crate std;
pub static CAPTURE:core::sync::atomic::AtomicBool=core::sync::atomic::AtomicBool::new(false);
''')
p=Path('src/pcs/verifier/mod.rs')
s=p.read_text().replace('.map(|answer| Poly::new(answer).eval_ext::<F>(&query_randomness))','''.map(|answer|{
  if crate::CAPTURE.load(core::sync::atomic::Ordering::Relaxed){
    use std::io::Write;
    let mut file=std::fs::OpenOptions::new().append(true).create(true).open("folds.txt").unwrap();
    let n=answer.len();
    let mut values=vec![];
    for j in 0..n{
      let mut basis=vec![EF::ZERO;n];basis[j]=EF::ONE;
      values.push(Poly::new(basis).eval_ext::<F>(&query_randomness));
    }
    values.extend_from_slice(&answer);
    values.push(Poly::new(answer.clone()).eval_ext::<F>(&query_randomness));
    let words:Vec<_>=values.iter().flat_map(|a|<EF as p3_field::BasedVectorSpace<F>>::as_basis_coefficients_slice(a)).collect();
    writeln!(file,"{round_index} {n} {words:?}").unwrap();
  }
  Poly::new(answer).eval_ext::<F>(&query_randomness)
})''')
assert 'folds.txt' in s
p.write_text(s)
p=Path('examples/whir.rs')
s=p.read_text();s=s[:s.index('    // Verifier: independent')]+'''
    use std::io::Write;
    let verify=|proof:&_|{
        let mut verifier_challenger = challenger.clone();
        let mut domainsep = DomainSeparator::new(vec![]);
        pcs.add_domain_separator::<8>(&mut domainsep);
        domainsep.observe_domain_separator(&mut verifier_challenger);
        <MyPcs as MultilinearPcs<EF, MyChallenger>>::verify(
            &pcs,&commitment,proof,&mut verifier_challenger,protocol.clone()).is_ok()
    };
    let bytes=postcard::to_allocvec(&proof).unwrap();
    std::fs::write("proof.postcard",&bytes).unwrap();
    let _=std::fs::remove_file("folds.txt");
    p3_whir::CAPTURE.store(true,std::sync::atomic::Ordering::Relaxed);
    assert!(verify(&proof));
    p3_whir::CAPTURE.store(false,std::sync::atomic::Ordering::Relaxed);
    let mut bad=proof.clone();
    use p3_field::PrimeCharacteristicRing;
    bad.whir.initial_ood_answers[0]+=EF::ONE;
    assert!(!verify(&bad));
    let n=std::env::var("REPS").unwrap().parse::<usize>().unwrap();
    let mut file=std::fs::File::create("timing.csv").unwrap();
    writeln!(file,"rep,ns,peak_heap_bytes,allocation_bytes,proof_B").unwrap();
    for j in 0..n+5{
        let base=memory::begin();
        let t=Instant::now();
        let ok=std::hint::black_box(verify(&proof));
        let ns=t.elapsed().as_nanos();let (peak,total)=memory::end(base);
        assert!(ok);
        if j>=5{writeln!(file,"{},{ns},{peak},{total},{}",j-5,bytes.len()).unwrap();}
    }
}
#[cfg(feature="count")]mod memory;
#[cfg(not(feature="count"))]mod memory{pub fn begin()->usize{0}pub fn end(_:usize)->(usize,usize){(0,0)}}
'''
p.write_text(s)
p=Path('Cargo.toml');p.write_text(p.read_text().replace('[features]','[features]\ncount=[]'))
