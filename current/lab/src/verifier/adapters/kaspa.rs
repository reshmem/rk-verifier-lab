//! Translate host operations and expose the original benchmark snapshot.
use super::{Machine, Result, reference};
use crate::{
    ScriptSource, SigHashReusedValues, TxScriptEngine, TxScriptError, VerifiableTransaction,
    field::Field,
    verifier::{Execution, application::Mode, domain::Block},
};

/// The harness may switch modes between opcodes. Each evaluator retains
/// its last successful installation until the script ends.
#[derive(Default)]
pub(crate) struct Dictionary {
    reference: Option<Vec<Block>>,
    compiled: Option<Box<Machine>>,
}

/// Compatibility snapshot. No code executing a script reads back these flags.
#[derive(Debug, Clone, Copy)]
pub struct Work {
    #[expect(dead_code, reason = "retain the original Work debug output")]
    binary: u8,
    pub used: u64,
    pub limit: u64,
    pub calls: u64,
    pub hits: u64,
    pub groups: u64,
    pub reads: u64,
    pub reference: bool,
    #[expect(dead_code, reason = "retain the original Work debug output")]
    control: bool,
    pub auto: bool,
    pub fuse: bool,
    pub physical: u64,
}

impl Default for Work {
    fn default() -> Self {
        Execution::default().snapshot()
    }
}

impl Execution {
    fn snapshot(&self) -> Work {
        Work {
            binary: self.binary.map_or(0, |field| field as u8),
            used: self.meter.used,
            limit: self.meter.limit,
            calls: self.meter.calls,
            hits: self.hits,
            groups: self.groups,
            reads: self.meter.reads,
            reference: self.mode == Mode::Reference,
            control: self.mode == Mode::Control,
            auto: self.mode.recognizes(),
            fuse: self.mode.fuses(),
            physical: self.meter.plan_guard,
        }
    }
}

impl<'a, T: VerifiableTransaction, Reused: SigHashReusedValues> TxScriptEngine<'a, T, Reused> {
    #[cfg(feature = "lab-bench")]
    pub fn bench_mode(&mut self, mode: &str, limit: u64) {
        self.execution.mode = Mode::benchmark(mode);
        self.execution.meter.limit = limit;
    }

    #[cfg(feature = "lab-bench")]
    pub fn bench_guard_used(&mut self, used: u64) {
        self.execution.meter.plan_guard = used;
    }

    pub fn bench_work(&self) -> Work {
        self.execution.snapshot()
    }

    pub(crate) fn install_field(&mut self, field: Field, p: &[u8], levels: &[u8]) {
        self.field = Some(
            if self.verifier_lab && self.execution.mode == Mode::Reference {
                field.interpret()
            } else {
                field
            },
        );
        if self.verifier_lab {
            self.execution.define(p, levels);
        }
    }

    pub(crate) fn define_plans(&mut self) -> Result<()> {
        let data = self.dstack.pop()?;
        self.execution.meter.guard(data.len())?;
        let mode = self.execution.mode;
        if mode == Mode::Reference {
            self.dictionary.reference = Some(reference::install(&data)?);
        } else {
            self.dictionary.compiled = Some(Box::new(Machine::install(&data, mode.recognizes())?));
        }
        Ok(())
    }

    pub(crate) fn execute_region(&mut self, control: bool) -> Result<()> {
        if control && self.execution.mode != Mode::Control {
            return Err(TxScriptError::InvalidState(
                "benchmark control disabled".into(),
            ));
        }
        let code = self.dstack.pop()?;
        let ScriptSource::TxInput { tx, .. } = self.script_source else {
            return Err(TxScriptError::InvalidState("missing payload".into()));
        };
        let payload = &tx.tx().payload;
        // Ordinary regions prefer the reference dictionary when both are
        // installed. Control opcodes always require the compiled dictionary.
        if let Some(blocks) = self.dictionary.reference.as_deref().filter(|_| !control) {
            reference::region(
                blocks,
                &code,
                &mut self.dstack,
                payload,
                &mut self.execution.meter,
            )?;
        } else {
            let machine = self
                .dictionary
                .compiled
                .as_mut()
                .ok_or_else(|| TxScriptError::InvalidState("missing plans".into()))?;
            let field = if control {
                Some(
                    self.field
                        .as_ref()
                        .ok_or_else(|| TxScriptError::InvalidState("no field".into()))?,
                )
            } else {
                None
            };
            machine.region(&code, &mut self.dstack, payload, field, &mut self.execution)?;
        }
        #[cfg(feature = "lab-bench")]
        if !control {
            if let Some(trace) = &mut self.region_trace {
                let start = self.dstack.len() - usize::from(code[1]);
                trace.push(self.dstack.iter().skip(start).map(|v| v.to_vec()).collect());
            }
        }
        Ok(())
    }
}
