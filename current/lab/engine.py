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
 s=s.replace('opcodes::OpUnknown228::','opcodes::OpDefineBlocks::').replace('opcodes::OpUnknown229::','opcodes::OpEvalBlock::')
 p.write_text(s)
if not (d/'fast.rs').exists() or (d/'fast.rs').read_bytes()!=Path('../lab/src/fast.rs').read_bytes(): shutil.copy('../lab/src/fast.rs',d/'fast.rs')
p=d/'lib.rs'
s=p.read_text()
if 'fast: Option<Box<block::fast::Machine>>' not in s:
 s=s.replace('blocks: Vec<block::Block>,','blocks: Vec<block::Block>, fast: Option<Box<block::fast::Machine>>,').replace('blocks: vec![],','blocks: vec![], fast: None,').replace('self.blocks.clear();', 'self.blocks.clear(); self.fast = None;')
 p.write_text(s)
p=d/'opcodes/mod.rs'
s=p.read_text()
if 'opcode OpDefinePlans<' not in s:
 i=s.index('    opcode OpUnknown235<')
 j=s.index('    opcode OpUnknown238<',i)
 s=s[:i]+'''    opcode OpDefinePlans<0xeb, 1>(self, vm) {
        let data = vm.dstack.pop()?;
        vm.fast=Some(Box::new(crate::block::fast::Machine::new(&data)?));
        Ok(())
    }
    opcode OpRegion<0xec, 1>(self, vm) {
        let code=vm.dstack.pop()?;
        let payload=match vm.script_source {
            ScriptSource::TxInput{tx,..}=>&tx.tx().payload,
            _=>return Err(TxScriptError::InvalidState("missing payload".into())),
        };
        vm.fast.as_mut().ok_or_else(||TxScriptError::InvalidState("missing plans".into()))?.region(&code,&mut vm.dstack,payload,None)
    }
    opcode OpRegionControl<0xed, 1>(self, vm) {
        if !vm.work.control {
            return Err(TxScriptError::InvalidState("benchmark control disabled".into()));
        }
        let code=vm.dstack.pop()?;
        let payload=match vm.script_source {
            ScriptSource::TxInput{tx,..}=>&tx.tx().payload,
            _=>return Err(TxScriptError::InvalidState("missing payload".into())),
        };
        vm.fast.as_mut().ok_or_else(||TxScriptError::InvalidState("missing plans".into()))?.region(&code,&mut vm.dstack,payload,Some(vm.field.as_ref().ok_or_else(||TxScriptError::InvalidState("no field".into()))?))
    }
''' +s[j:]
 for i,name in [(235,'DefinePlans'),(236,'Region'),(237,'RegionControl')]:
  s=s.replace(f'opcodes::OpUnknown{i}::', f'opcodes::Op{name}::')
 p.write_text(s)
for name,dest in [('reference','reference'),('fusion','fusion'),('compiler','templates')]:
 src=Path('../lab/src')/(name+'.rs')
 out=d/(dest+'.rs')
 if not out.exists() or out.read_bytes()!=src.read_bytes(): shutil.copy(src,out)
p=d/'lib.rs'
s=p.read_text()
if 'pub mod fusion;' not in s:
 s=s.replace('pub mod block;', 'pub mod block;\npub mod fusion;\n#[allow(dead_code)] mod templates;').replace('    field: Option<field::Field>,','    work:fusion::Work,field: Option<field::Field>,').replace('field: None, blocks:', 'work: Default::default(), field: None, blocks:')
 s=s.replace('let script_result = parse_script(script).try_for_each', 'let script_result = if self.verifier_lab && self.work.fuse && !verify_only_push && self.opcode_execution_log_buffer.is_none(){ self.execute_fused(script) }else{parse_script(script).try_for_each').replace('        });\n\n        // Moving between scripts','        })};\n\n        // Moving between scripts')
 p.write_text(s)
p=d/'opcodes/mod.rs'
s=p.read_text()
if 'vm.work.vector(' not in s:
 s=s.replace('vm.consume_script_units(ScriptUnits(field.vec_units(VecOp::Dot,','if vm.verifier_lab { vm.work.vector(a.len(),b.len(),n,m,false)?; } vm.consume_script_units(ScriptUnits(field.vec_units(VecOp::Dot,')
 s=s.replace('vm.consume_script_units(ScriptUnits(field.vec_units(VecOp::BitProduct,','if vm.verifier_lab { vm.work.vector(init.len(),bases.len(),n,m,true)?; } vm.consume_script_units(ScriptUnits(field.vec_units(VecOp::BitProduct,')
 s=s.replace('vm.consume_script_units(ScriptUnits(GATHER_FIXED_UNITS.', 'if vm.verifier_lab { vm.work.read(count,width)?; }  vm.consume_script_units(ScriptUnits(GATHER_FIXED_UNITS.')
 s=s.replace('vm.fast=Some(Box::new(crate::block::fast::Machine::new(&data)?));','vm.work.guard(data.len())?;vm.fast=Some(Box::new(crate::block::fast::Machine::install(&data,vm.work.auto)?));')
 s=s.replace('dstack,payload,None)', 'dstack,payload,None,&mut vm.work)').replace('("no field".into()))?))','("no field".into()))?),&mut vm.work)')
 p.write_text(s)
s=p.read_text()
if 'vm.work.define(' not in s:
 s=s.replace('vm.field = Some(Field::define(&p, &levels)?);','vm.field = Some(Field::define(&p, &levels)?); vm.work.define(&p,&levels);')
 p.write_text(s)
# The reference evaluator owns an uncompiled dictionary. Keep V1's blocks
# separate because scripts can interleave both dictionary formats.
def patch(path, before, after):
    source = path.read_text()
    if after not in source:
        if before not in source:
            raise SystemExit(f"Missing reference hook in {path}: {before}")
        path.write_text(source.replace(before, after))

patch(d/'lib.rs', '    work:fusion::Work,', '''    #[cfg(feature = "lab-bench")]
    pub region_trace: Option<Vec<Vec<Vec<u8>>>>,
    work:fusion::Work,''')
patch(d/'lib.rs', 'work: Default::default(), field:', '''#[cfg(feature = "lab-bench")]
            region_trace: None,
            work: Default::default(), field:''')
patch(d/'lib.rs', 'fast: Option<Box<block::fast::Machine>>,',
      'fast: Option<Box<block::fast::Machine>>, reference_plans: Option<Vec<block::Block>>,')
patch(d/'lib.rs', 'fast: None,', 'fast: None, reference_plans: None,')
patch(d/'lib.rs', 'self.fast = None;', 'self.fast = None; self.reference_plans = None;')
patch(p, 'vm.fast=Some(Box::new(crate::block::fast::Machine::install(&data,vm.work.auto)?));',
      '''if vm.work.reference {
            vm.reference_plans = Some(crate::block::reference::install(&data)?);
        } else {
            vm.fast = Some(Box::new(crate::block::fast::Machine::install(&data,vm.work.auto)?));
        }''')
patch(p, 'vm.fast.as_mut().ok_or_else(||TxScriptError::InvalidState("missing plans".into()))?.region(&code,&mut vm.dstack,payload,None,&mut vm.work)',
      '''if let Some(blocks) = &vm.reference_plans {
            crate::block::reference::region(blocks, &code, &mut vm.dstack, payload, &mut vm.work)
        } else {
            vm.fast.as_mut().ok_or_else(||TxScriptError::InvalidState("missing plans".into()))?
                .region(&code,&mut vm.dstack,payload,None,&mut vm.work)
        }?;
        #[cfg(feature = "lab-bench")]
        if let Some(trace) = &mut vm.region_trace {
            let start = vm.dstack.len() - usize::from(code[1]);
            trace.push(vm.dstack.iter().skip(start).map(|v| v.to_vec()).collect());
        }
        Ok(())''')
# Upstream's test-only without_word_kernels changes the schedule as well.
# Drop only the dispatch object. The descriptor's word pricing must survive.
patch(d/'field.rs', 'impl Field {', '''impl Field {
    pub(crate) fn interpret(mut self) -> Self {
        self.1 = None;
        self
    }''')
patch(p, 'vm.field = Some(Field::define(&p, &levels)?); vm.work.define(&p,&levels);',
      '''let field = Field::define(&p, &levels)?;
        vm.field = Some(if vm.verifier_lab && vm.work.reference { field.interpret() } else { field });
        if vm.verifier_lab { vm.work.define(&p,&levels); }''')
patch(d.parent/'Cargo.toml', '[features]\n', '[features]\nlab-bench = []\n')
# The pinned measurement patch added a process-local override that also
# changed field prices. Remove it even when the benchmark wrapper is bypassed.
patch(d/'field/word.rs', '''        // Measurement copy: KASPA_NO_WORD=1 disables the 31-bit speedup (generic path and its prices).
        if std::env::var("KASPA_NO_WORD").is_ok_and(|v| v == "1") {
            return None;
        }''', '        // The field descriptor alone selects lab pricing.')
patch(p, 'vm.blocks.get(id as usize)', 'usize::try_from(id).ok().and_then(|i| vm.blocks.get(i))')


# Activation belongs to the supplied context, independently of execution mode.
ctx = d/'engine_context.rs'
patch(ctx, "pub struct EngineContext<'a, Reused> {", """pub struct EngineContext<'a, Reused> {
    pub(crate) verifier_lab: bool,""")
patch(ctx, "Self { reused_values: &Self::MISSING,", "Self { verifier_lab: false, reused_values: &Self::MISSING,")
patch(ctx, "            reused_values,", """            verifier_lab: self.verifier_lab,
            reused_values,""")
patch(ctx, "impl<'a, Reused> EngineContext<'a, Reused> {", """impl<'a, Reused> EngineContext<'a, Reused> {
    /// Explicit rules for the verifier lab. Never infer activation from the script.
    pub fn with_verifier_lab(mut self) -> Self {
        self.verifier_lab = true;
        self
    }
""")
for name, code in [('DefineBlocks',0xe4), ('EvalBlock',0xe5), ('DefinePlans',0xeb),
                   ('Region',0xec), ('RegionControl',0xed)]:
    header = f'    opcode Op{name}<0x{code:02x}, 1>(self, vm) {{'
    patch(p, header, header + """
        if !vm.verifier_lab {
            return Err(TxScriptError::InvalidOpcode(format!("{self:?}")));
        }""")
