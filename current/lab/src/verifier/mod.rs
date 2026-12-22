//! Verifier rules, execution policy and the Kaspa boundary.
//! Keep the two upstream-facing module paths stable for existing callers.
mod adapters;
mod application;
mod domain;

pub(crate) use adapters::Dictionary;
pub(crate) use application::Execution;

pub mod block {
    pub use super::adapters::decode;
    pub use super::domain::Block;
    pub mod fast {
        pub use super::super::adapters::Machine;
        pub use super::super::application::Plan;
    }
}

pub mod fusion {
    pub use super::adapters::Work;
}
