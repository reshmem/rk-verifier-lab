from pathlib import Path
import shutil
d=Path('rk/crypto/txscript/tests')
shutil.copy('pqhf/bench/common/bench_common.rs',d)
s=Path('pqhf/bench/leanvm/kaspa/leanvm_field.rs').read_text()
s=s.replace('        let used = check_added(','''        let tag=match label{"eq evaluation, one BitProduct"=>"eq","fold weights"=>"tensor","row fold"=>"row",_=>unreachable!()};
        let f=format!("{}/lean-{tag}-0",std::env::var("EXTRA").unwrap());
        std::fs::write(format!("{f}.bin"),&s).unwrap();
        std::fs::write(format!("{f}.dat"),&p).unwrap();
        std::fs::write(format!("{f}.tamper"),tamper.iter().map(usize::to_string).collect::<Vec<_>>().join(",")).unwrap();
        let used = check_added(''')
i=s.index('    let mut lines = vec![];',s.index('fn leanvm_field()'))
s=s[:i]+'''    eq_part_bitproduct_e(&l,&r,&eq_out);
    tensor_part(Form::Vector,&alphas,&w);
    row_part(Form::Vector,&words,&alphas,&w,&fold_out);
}'''
(d/'lean_export.rs').write_text(s)
