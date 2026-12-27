//! コンソール（回路のグリッドとは別の、GUI 向けの操作画面の配置）。
//!
//! 名前の規則は `name`、幾何の検証は `layout`（回路を見ない）、回路への参照の検証と参照先の種類の解決は
//! `refs` が行う。

pub mod layout;
pub mod name;
pub mod refs;

pub use layout::{
    ConsoleCellRef, ConsoleComponent, ConsoleComponentKind, ConsoleLayout, ConsoleLightShape,
    ConsoleRect, ConsoleSize,
};
pub use name::{ConsoleName, check_console_names};
pub use refs::{LightReferrer, UiComponentLookup, check_console_refs};
