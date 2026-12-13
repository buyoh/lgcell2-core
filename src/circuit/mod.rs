pub mod body;
pub mod builder;
// `circuit::circuit::Circuit` の形だが、外部には `circuit::Circuit` として再エクスポートしている。
// 改名は影響範囲が大きいため、clippy::module_inception を許可する。
#[allow(clippy::module_inception)]
pub mod circuit;
pub mod component;
mod component_check;
pub mod def;
pub mod flat;
pub mod input_com;
pub mod limits;
pub mod module;
pub mod output_com;
pub mod port;
pub mod wire;

pub use crate::base::Pos;
pub use body::CircuitBody;
pub use builder::CircuitBuilder;
pub use circuit::Circuit;
pub use component::{Input, InputComponent, Output, OutputComponent, OutputKind};
pub use def::SubCircuitDef;
pub use input_com::button::{Button, ButtonKind, DEFAULT_BUTTON_VALUE};
pub use input_com::generator::Generator;
pub use limits::{ExpandedSize, ExpansionLimits};
pub use module::{ModuleInstance, PATH_SEPARATOR};
pub use output_com::cell_light::CellLight;
pub use output_com::tester::Tester;
pub use port::PortColumn;
pub use wire::{Wire, WireKind};
