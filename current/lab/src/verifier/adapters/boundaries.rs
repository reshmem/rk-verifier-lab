use super::{Machine, reference};
use crate::{
    TxScriptError,
    data_stack::Stack,
    templates,
    verifier::{Execution, domain::Meter},
};

#[test]
fn debit_boundaries() {
    let inputs = Stack::from(vec![
        4u32.to_le_bytes().to_vec(),
        7u32.to_le_bytes().to_vec(),
    ]);
    check_debit(inputs, &[2, 1, 16, 129, 128, 1, 1, 0], 41);
    check_debit(
        Stack::from(vec![vec![7u8], vec![0u8]]),
        &[2, 1, 5, 129, 128, 1, 0],
        35,
    );
}

#[test]
fn original_host_preserves_its_overflow_error() {
    let mut meter = Meter {
        used: u64::MAX - 34,
        limit: u64::MAX,
        ..Meter::default()
    };
    let error = meter.read(1, 1).unwrap_err();
    assert_eq!(
        TxScriptError::from(error),
        TxScriptError::InvalidState("invalid fused operand".into())
    );
    assert_eq!((meter.used, meter.reads), (u64::MAX - 34, 0));
}

fn check_debit(inputs: Stack, region: &[u8], cost: u64) {
    let descriptor = templates::program(2147483647, true, 1, 1, false, true);
    let blocks = reference::install(&descriptor).unwrap();
    let mut compiled = Machine::install(&descriptor, true).unwrap();
    for (used, limit, valid) in [
        (u64::MAX - cost, u64::MAX, true),
        (u64::MAX - cost + 1, u64::MAX, false),
        (cost, cost - 1, false),
    ] {
        let mut meter = Meter {
            used,
            limit,
            ..Meter::default()
        };
        let mut execution = Execution {
            meter,
            ..Execution::default()
        };
        let mut expected = inputs.clone();
        let mut actual = inputs.clone();
        let result = reference::region(&blocks, region, &mut expected, &[], &mut meter);
        if valid {
            assert_eq!(result, Ok(()));
            assert_eq!(meter.used, u64::MAX);
        } else {
            assert_eq!(
                result,
                Err(TxScriptError::InvalidState("vector budget".into()))
            );
            assert_eq!(meter.used, used);
            assert_eq!(expected, inputs);
        }
        assert_eq!(
            compiled.region(region, &mut actual, &[], None, &mut execution),
            result
        );
        assert_eq!(actual, expected);
        assert_eq!(actual.pop_pushed_bytes(), expected.pop_pushed_bytes());
        assert_eq!(execution.meter.reads, meter.reads);
        assert_eq!(execution.meter.used, meter.used);
        assert_eq!(execution.meter.calls, meter.calls);
        assert_eq!(execution.meter.plan_guard, meter.plan_guard);
    }
}

#[test]
fn compiled_registers_cannot_be_executed_as_v1_gates() {
    let desc = templates::program(2147483647, true, 1, 1, false, true);
    let machine = Machine::new(&desc).unwrap();
    let plan = &machine.plans[0];
    // Plan publicly dereferences to Block. Its gate outputs now address
    // the compiled register bank, which V1 execution cannot access.
    assert_eq!(
        crate::block::Block::run(plan, &4u32.to_le_bytes(), &7u32.to_le_bytes(), 1, 1, 0),
        Err(TxScriptError::InvalidState(
            "invalid arithmetic block".into()
        ))
    );
}

#[test]
fn compiled_outputs_that_alias_inputs_still_require_the_plan() {
    // The output names the left input. Dropping 27 unused gates must not
    // turn a 33-million-visit rejection into a six-million-visit success.
    let mut desc = 2147483647u32.to_le_bytes().to_vec();
    desc.extend([10, 1, 1, 1, 0, 27]);
    desc.extend([0, 0, 1].repeat(27));
    desc.push(4);
    let mut machine = Machine::new(&desc).unwrap();
    let row = 1u32.to_le_bytes().repeat(4);
    assert!(machine.run(0, &row, &row, 4, 250000, 0).is_err());
    assert!(crate::block::Block::run(&machine.plans[0], &row, &row, 4, 250000, 0).is_err());
}
