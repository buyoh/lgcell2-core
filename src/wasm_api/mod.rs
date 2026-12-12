mod error;
mod legacy;
mod simulator;
mod types;

pub use legacy::simulate;
pub use simulator::WasmSimulator;
pub use crate::parser::schema::{CircuitJson, ComponentJson, DefJson, ModuleJson, WireJson, WireKindJson};
pub use types::{
    WasmCellState, WasmErrorInfo, WasmExpansionLimits, WasmStepRunResult, WasmTickResult,
};
