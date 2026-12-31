mod coord;
mod error;
mod legacy;
mod number;
mod simulator;
mod types;

pub use crate::parser::schema::{
    CircuitJson, ComponentJson, ConsoleComponentJson, ConsoleJson, ConsoleRegionJson,
    DefComponentJson, DefJson, ModuleJson, WireJson, WireKindJson,
};
pub use legacy::simulate;
pub use simulator::WasmSimulator;
pub use types::{
    WasmButtonKind, WasmCellState, WasmConsole, WasmConsoleComponent, WasmConsoleRegion,
    WasmErrorInfo, WasmExpansionLimits, WasmInteractiveInput, WasmOutputComponent, WasmOutputKind,
    WasmStepRunResult, WasmTickResult,
};
