//! Only this boundary knows Kaspa's stack, transaction, errors and field API.
use super::domain::ChargeError;
use crate::TxScriptError;

mod binary;
mod block;
#[cfg(test)]
mod boundaries;
mod compiled;
mod fusion;
mod kaspa;
mod recognition;
mod reference;
mod region;

pub use block::decode;
pub use compiled::Machine;
pub(crate) use kaspa::Dictionary;
pub use kaspa::Work;

type Result<T> = std::result::Result<T, TxScriptError>;

fn bad() -> TxScriptError {
    TxScriptError::InvalidState("invalid arithmetic block".into())
}

impl From<ChargeError> for TxScriptError {
    fn from(error: ChargeError) -> Self {
        match error {
            ChargeError::InvalidOperand | ChargeError::TotalOverflow => {
                Self::InvalidState("invalid fused operand".into())
            }
            ChargeError::VectorBudget => Self::InvalidState("vector budget".into()),
        }
    }
}
