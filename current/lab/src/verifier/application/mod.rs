//! An execution lasts across script boundaries. It carries the charge ledger
//! and the choice of evaluator. Kaspa owns the script-local dictionaries.
use super::domain::Meter;

mod plan;
pub use plan::Plan;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "lab-bench"), allow(dead_code))]
pub(in crate::verifier) enum Mode {
    #[default]
    Reference,
    Interpreted,
    Fused,
    Recognized,
    V3,
    Control,
}

impl Mode {
    #[cfg(feature = "lab-bench")]
    pub(in crate::verifier) fn benchmark(name: &str) -> Self {
        match name {
            "ross" | "v2" => Self::Interpreted,
            "transparent" | "v2_fused" => Self::Fused,
            "auto" => Self::Recognized,
            "binary_native" | "direct" | "v3" => Self::V3,
            "ross_region" => Self::Control,
            _ => Self::Reference,
        }
    }

    pub(in crate::verifier) fn recognizes(self) -> bool {
        matches!(self, Self::Recognized | Self::V3)
    }

    pub(in crate::verifier) fn fuses(self) -> bool {
        matches!(self, Self::Fused | Self::V3)
    }
}

#[derive(Clone, Copy, Debug)]
pub(in crate::verifier) enum BinaryField {
    Gf128 = 1,
    Gf64Cubic = 2,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Execution {
    pub(crate) meter: Meter,
    pub(in crate::verifier) mode: Mode,
    pub(in crate::verifier) binary: Option<BinaryField>,
    pub(in crate::verifier) hits: u64,
    pub(in crate::verifier) groups: u64,
}

impl Execution {
    pub(crate) fn fuses(&self) -> bool {
        self.mode.fuses()
    }
}
