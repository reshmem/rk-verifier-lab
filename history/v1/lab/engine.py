from pathlib import Path
import shutil
d=Path('crypto/txscript/src')
if not (d/'block.rs').exists() or (d/'block.rs').read_bytes()!=Path('../lab/src/block.rs').read_bytes(): shutil.copy('../lab/src/block.rs',d/'block.rs')
p=d/'lib.rs'
s=p.read_text()
if 'pub mod block;' not in s:
 s=s.replace('mod field;', 'mod field;\npub mod block;').replace('field: Option<field::Field>,','field: Option<field::Field>,\n    blocks: Vec<block::Block>,').replace('field: None,','field: None, blocks: vec![],').replace('self.field = None;', 'self.field = None; self.blocks.clear();')
 p.write_text(s)
p=d/'opcodes/mod.rs'
s=p.read_text()
if 'opcode OpEvalBlock<' not in s:
 i=s.index('    opcode OpUnknown228<')
 j=s.index('    opcode OpFieldFold<',i)
 s=s[:i]+'''    opcode OpDefineBlocks<0xe4, 1>(self, vm) {
        let [data] = vm.dstack.pop_raw()?;
        vm.blocks = crate::block::decode(&data)?;
        Ok(())
    }
    opcode OpEvalBlock<0xe5, 1>(self, vm) {
        let [n, m, id]: [i64; 3] = vm.dstack.pop_items()?;
        let (n,m)=(vec_count(n)?,vec_count(m)?);
        let block = vm.blocks.get(id as usize).ok_or_else(|| TxScriptError::InvalidState("block id".into()))?;
        let bits = if block.mask(){
            let [q, lo]:[i64;2] = vm.dstack.pop_items()?;
            if q < 0 || !(0..63).contains(&lo) || lo as usize + n > 63 || q as u64 >> (lo as usize+n) != 0 {
                return Err(TxScriptError::InvalidState("mask".into()));
            }
            (q as u64) >> lo
        } else {0};
        let [a,b] = vm.dstack.pop_raw()?;
        let out=block.run(&a,&b,n,m,bits)?;
        vm.dstack.push(out.into())
    }
''' +s[j:]
 s=s.replace('opcodes::OpUnknown228::empty().expect("Should accept empty"),','').replace('opcodes::OpUnknown229::empty().expect("Should accept empty"),','')
 p.write_text(s)
