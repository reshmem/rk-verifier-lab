from pathlib import Path
d=Path('crypto/txscript/tests')
s=d/'stwo_cairo_verifier.rs'
r=d/'risc0_parts.rs'
s.write_text(s.read_text().replace('for (k, built) in &b.onetx {\n        let (tx, entry)', '''for (k, built) in &b.onetx {
        if let Ok(name) = std::env::var("EXPORT_FILE") {
            std::fs::write(format!("{name}.bin"),&built.redeem).unwrap();
            std::fs::write(format!("{name}.dat"),&built.payload).unwrap();
        }
        let (tx, entry)'''))
r.write_text(r.read_text()+'''
#[test]
fn export_sections(){
 let d=Dump::load(); let tp=taps(&d);let poly=poly_native(&d);
 let dir=std::env::var("FIXTURES").unwrap();
 for mode in [Mode::Tower,Mode::Deg4] {
 for k in [0,2] {
 set_without(k);
 let store=|name:&str,(s,p,t):(Vec<u8>,Vec<u8>,Vec<usize>)|{
 let name=format!("{dir}/r0-{mode:?}-{name}-{k}");
 accept_reject(&name,&s,&p,&t);
 std::fs::write(format!("{name}.bin"),s).unwrap();
 std::fs::write(format!("{name}.dat"),p).unwrap();
 std::fs::write(format!("{name}.tamper"),t.iter().map(usize::to_string).collect::<Vec<_>>().join(",")).unwrap();
 };
 store("deep",deep_script(mode,true,false,&d,&tp,&d.j["queries"][0]));
 for j in 0..3 { store(&format!("fold{j}"),fold_script(mode,true,false,&d,&d.j["folds"][j])); }
 store("final",final_script(mode,true,&d,&d.j["finals"][0]));
 store("evalu",evalu_script(mode,true,&d,&tp));
 store("poly",poly_script(mode,true,&d,&poly));
 }}
}
''')
