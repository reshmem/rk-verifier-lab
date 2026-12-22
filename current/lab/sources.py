"""Install source frontends into upstream test modules, only on fixture regeneration."""
from pathlib import Path
import shutil
d=Path('crypto/txscript/tests')
src=Path('../pqhf/bench')
shutil.copy(src/'common/bench_common.rs',d)
s=(src/'sp1/kaspa/sp1_parts.rs').read_text()
s+="""
#[test]
fn export_sp1(){
    let d=Dump::load();
    let p=P2::load(&d);
    let inputs=openings(&d,"basefold: Merkle, input openings");
    let q=fold_query(&d);
    fold_native(&q);
    let coeffs=exts(&d.stash("basefold batching coefficients")[0].1);
    let values:Vec<u64>=[inputs[0].leaf.clone(),inputs[1].leaf.clone()].concat();
    let sc=sumcheck(&d,"sumcheck_jagged");
    sumcheck_native(&sc);
    let save=|id:&str,(s,p,t):(Vec<u8>,Vec<u8>,Vec<usize>)|{
        accept_reject(id,&s,&p,&t);
        let base=format!("{}/sp1-{id}-0",std::env::var("EXTRA").unwrap());
        std::fs::write(format!("{base}.bin"),s).unwrap();
        std::fs::write(format!("{base}.dat"),p).unwrap();
        std::fs::write(format!("{base}.tamper"),t.iter().map(usize::to_string).collect::<Vec<_>>().join(",")).unwrap();
    };
    for m in [Mode::Tower,Mode::Deg4]{
        save(&format!("{m:?}-fold"),fold_script(m,true,&q));
        save(&format!("{m:?}-batch"),batch_script(m,true,&coeffs,&values,q.reduced));
        save(&format!("{m:?}-sumcheck"),sumcheck_script(m,true,&sc));
    }
    let (s,p,_)=merkle_script(&p,P2Form::Vector,&inputs[1]);
    let n=p.len();save("merkle",(s,p,vec![0,n-1,n-40]));
}
"""
(d/'sp1_export.rs').write_text(s)
s=(d/'stwo_cairo_verifier.rs').read_text()
s=s.replace('struct G {','struct G {\n    sites: Vec<(usize,usize,usize,bool)>,').replace('impl G {','impl G {').replace('        Self {\n            s:', '        Self {\n            sites:vec![], s:',1)
s=s.replace('        let gather_prov = match code {','''
        if code==OpFieldDot || code==OpFieldBitProduct {
            let bit=code==OpFieldBitProduct;
            let at=|i:usize|&self.st[self.st.len()-1-i];
            let n=at(1).val.unwrap() as usize;
            let m=at(0).val.unwrap() as usize;
            let a=at(pops-1).width / (4*m*if bit{1}else{n});
            let b=at(pops-2).width / (4*n*if bit{m}else{1});
            self.sites.push((self.s.len(),a,b,bit));
        }
        let gather_prov = match code {''')
s=s.replace('    (Built { redeem: g.s, payload, checks: g.checks }, marks)', '''
    if let Ok(path)=std::env::var("DIRECT"){
      use std::io::Write;
      let mut f=std::fs::File::create(format!("{path}.ir")).unwrap();
      // Source generator supplies typed vector sites and opaque host fragments.
      // The export never infers a shape by executing the finished verifier.
      let mut prev=0;
      for (off,a,b,bit) in g.sites{
          assert_eq!(g.s[off],if bit{OpFieldBitProduct}else{OpFieldDot});
          f.write_all(&((off-prev) as u32).to_le_bytes()).unwrap();
          f.write_all(&g.s[prev..off]).unwrap();
          f.write_all(&[a.try_into().unwrap(),b.try_into().unwrap(),bit as u8]).unwrap();
          prev=off+1;
      }
      f.write_all(&((g.s.len()-prev) as u32).to_le_bytes()).unwrap();
      f.write_all(&g.s[prev..]).unwrap();
      assert_eq!(g.s,std::fs::read(format!("{path}-0.bin")).unwrap());
      assert_eq!(payload,std::fs::read(format!("{path}-0.dat")).unwrap());
    }
    (Built { redeem: g.s, payload, checks: g.checks }, marks)''')
(d/'source_stwo.rs').write_text(s)
