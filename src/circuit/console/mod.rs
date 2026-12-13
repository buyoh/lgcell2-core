//! コンソール（回路のグリッドとは別の、GUI 向けの操作画面の配置）。
//!
//! 幾何の検証は `layout`（回路を見ない）、回路への参照の検証と参照先の種類の解決は `refs` が行う。

pub mod layout;
pub mod refs;

pub use layout::{
    ConsoleCellRef, ConsoleComponent, ConsoleComponentKind, ConsoleLayout, ConsoleRect, ConsoleSize,
};
pub use refs::{UiComponentLookup, check_console_refs};
