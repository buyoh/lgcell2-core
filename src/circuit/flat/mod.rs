//! サブ回路を名前空間付きでインライン展開した回路（`FlatCircuit`）と、その構築。

mod addr;
mod flat_circuit;
mod flatten;
mod merge;

pub use addr::{CellAddr, InstanceId, InstanceInfo};
pub use flat_circuit::{FlatCellKind, FlatCircuit, FlatWire};
pub use flatten::flatten;
