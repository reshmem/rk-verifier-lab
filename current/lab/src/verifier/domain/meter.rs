use crate::MAX_SCRIPT_ELEMENT_SIZE;

const VECTOR_LIMIT: u64 = 1 << 36;
const PLAN_LIMIT: u64 = 1 << 32;
const FIXED_TICKS: u64 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChargeError {
    InvalidOperand,
    TotalOverflow,
    VectorBudget,
}

/// Cumulative per execution. Prices are independent of the selected implementation.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Meter {
    pub(in crate::verifier) used: u64,
    pub(in crate::verifier) limit: u64,
    pub(in crate::verifier) calls: u64,
    pub(in crate::verifier) reads: u64,
    pub(in crate::verifier) plan_guard: u64,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            used: 0,
            limit: VECTOR_LIMIT,
            calls: 0,
            reads: 0,
            plan_guard: 0,
        }
    }
}

impl Meter {
    fn debit(&mut self, ticks: u64) -> Result<(), ChargeError> {
        let total = self
            .used
            .checked_add(ticks)
            .ok_or(ChargeError::TotalOverflow)?;
        if total > self.limit {
            return Err(ChargeError::VectorBudget);
        }
        self.used = total;
        Ok(())
    }

    pub(crate) fn vector(
        &mut self,
        left_bytes: usize,
        right_bytes: usize,
        columns: usize,
        rows: usize,
        masked: bool,
    ) -> Result<(), ChargeError> {
        // The host charges before its shape check. Each count can reach
        // one million independently, so form the product in u64.
        if columns == 0
            || rows == 0
            || columns > MAX_SCRIPT_ELEMENT_SIZE
            || rows > MAX_SCRIPT_ELEMENT_SIZE
            || left_bytes > MAX_SCRIPT_ELEMENT_SIZE
            || right_bytes > MAX_SCRIPT_ELEMENT_SIZE
        {
            return Err(ChargeError::InvalidOperand);
        }
        let pairs = columns as u64 * rows as u64;
        let left = (left_bytes as u64).div_ceil(if masked { rows as u64 } else { pairs });
        let right = (right_bytes as u64).div_ceil(if masked { pairs } else { columns as u64 });
        let words = left.max(right).div_ceil(4);
        let cost = pairs
            .checked_mul(words)
            .and_then(|n| n.checked_mul(words))
            .and_then(|n| n.checked_add(FIXED_TICKS + (left_bytes + right_bytes) as u64))
            .ok_or(ChargeError::InvalidOperand)?;
        self.debit(cost)?;
        self.calls += 1;
        Ok(())
    }

    pub(crate) fn read(&mut self, count: usize, width: usize) -> Result<(), ChargeError> {
        if width == 0 || count == 0 || count > MAX_SCRIPT_ELEMENT_SIZE / width {
            return Err(ChargeError::InvalidOperand);
        }
        self.debit(FIXED_TICKS + (count * (width + 2)) as u64)?;
        self.reads += 1;
        Ok(())
    }

    pub(in crate::verifier) fn guard(&mut self, cost: usize) -> Result<(), ChargeError> {
        // Unlike a failed vector debit, the guard records the attempted total.
        self.plan_guard = self
            .plan_guard
            .checked_add(cost as u64)
            .ok_or(ChargeError::InvalidOperand)?;
        if self.plan_guard > PLAN_LIMIT {
            return Err(ChargeError::InvalidOperand);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_debits_preserve_spend_but_guard_records_attempt() {
        let mut meter = Meter {
            limit: 41,
            ..Meter::default()
        };
        assert_eq!(meter.vector(4, 4, 1, 1, false), Ok(()));
        assert_eq!(meter.read(1, 4), Err(ChargeError::VectorBudget));
        assert_eq!(meter.read(0, 4), Err(ChargeError::InvalidOperand));
        assert_eq!((meter.used, meter.calls, meter.reads), (41, 1, 0));
        meter.plan_guard = PLAN_LIMIT - 1;
        assert_eq!(meter.guard(1), Ok(()));
        assert_eq!(meter.guard(1), Err(ChargeError::InvalidOperand));
        assert_eq!(meter.plan_guard, PLAN_LIMIT + 1);
    }
}
