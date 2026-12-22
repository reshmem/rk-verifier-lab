use crate::MAX_SCRIPT_ELEMENT_SIZE;

pub(crate) const MAX_BLOCKS: usize = 256;
pub(crate) const MAX_REGISTERS: usize = 256;
pub(crate) const MAX_STATE_WORDS: usize = 16;
const MAX_PAIRS: usize = 1_000_000;
const MAX_VISITS: usize = 32_000_000;

/// A block describes one row recurrence. The two decoders construct the
/// same data independently, including their own checks on register wiring.
#[derive(Debug)]
pub struct Block {
    pub(in crate::verifier) modulus: u32,
    pub(in crate::verifier) flags: u8,
    // A compiled plan has physical output IDs and no executable V1 gates.
    pub(in crate::verifier) compiled: bool,
    pub(in crate::verifier) left_width: usize,
    pub(in crate::verifier) right_width: usize,
    pub(in crate::verifier) state_width: usize,
    pub(in crate::verifier) constants: Vec<u32>,
    pub(in crate::verifier) gates: Vec<[u8; 3]>,
    pub(in crate::verifier) outputs: Vec<u8>,
    pub(in crate::verifier) first_gate: usize,
}

impl Block {
    pub fn mask(&self) -> bool {
        self.flags & 4 != 0
    }
    pub(in crate::verifier) fn initializes_state(&self) -> bool {
        self.flags & 1 != 0
    }
    pub(in crate::verifier) fn shares_right(&self) -> bool {
        self.flags & 2 != 0
    }
    pub(in crate::verifier) fn shares_left(&self) -> bool {
        self.flags & 8 != 0
    }

    pub(in crate::verifier) fn register_count(&self) -> usize {
        self.first_gate + self.gates.len()
    }

    /// V1 and compiled V2 bound visits using the logical count, even when a
    /// plan reuses storage. The scalar reference checks dimensions separately.
    pub(in crate::verifier) fn accepts(
        &self,
        left_bytes: usize,
        right_bytes: usize,
        columns: usize,
        rows: usize,
        virtual_registers: usize,
    ) -> bool {
        if columns == 0 || rows == 0 || columns > MAX_PAIRS / rows || (self.mask() && columns > 63)
        {
            return false;
        }
        // All products fit even a 32-bit target after the pair bound.
        if 4 * rows * self.state_width > MAX_SCRIPT_ELEMENT_SIZE
            || columns * rows * virtual_registers > MAX_VISITS
        {
            return false;
        }
        let left_rows = if self.shares_left() { 1 } else { rows };
        let right_rows = if self.shares_right() { 1 } else { rows };
        let left_columns = if self.initializes_state() { 1 } else { columns };
        left_bytes == 4 * self.left_width * left_rows * left_columns
            && right_bytes == 4 * self.right_width * columns * right_rows
    }
}
