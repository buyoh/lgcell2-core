mod error;
mod legacy;
mod simulator;
mod types;

pub use crate::parser::schema::{
    CircuitJson, ComponentJson, DefComponentJson, DefJson, ModuleJson, WireJson, WireKindJson,
};
pub use legacy::simulate;
pub use simulator::WasmSimulator;
pub use types::{
    WasmButtonKind, WasmCellState, WasmErrorInfo, WasmExpansionLimits, WasmInteractiveInput,
    WasmOutputComponent, WasmOutputKind, WasmStepRunResult, WasmTickResult,
};
