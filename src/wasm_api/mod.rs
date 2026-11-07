mod error;
mod legacy;
mod simulator;
mod types;

pub use legacy::simulate;
pub use simulator::WasmSimulator;
pub use types::{WasmCellState, WasmCircuitInput, WasmErrorInfo, WasmStepRunResult, WasmTickResult};
