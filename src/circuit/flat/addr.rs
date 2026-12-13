use std::sync::Arc;

use crate::circuit::{Pos, SubCircuitDef};

/// インスタンス木の節点の ID。ROOT は 0。構築時の深さ優先の行きがけ順で振る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstanceId(u32);

impl InstanceId {
    /// ルート回路のインスタンス。
    pub const ROOT: Self = Self(0);

    pub(crate) fn new(index: u32) -> Self {
        Self(index)
    }

    /// インスタンス表（`FlatCircuit::instances()`）の添字。
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// 展開前のセルの位置（インスタンスと、そのインスタンスの定義のローカル座標）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CellAddr {
    pub instance: InstanceId,
    pub pos: Pos,
}

impl CellAddr {
    pub fn new(instance: InstanceId, pos: Pos) -> Self {
        Self { instance, pos }
    }
}

/// インスタンス木の節点の情報。
#[derive(Debug, Clone)]
pub struct InstanceInfo {
    /// 親のインスタンス。ROOT は None。
    pub parent: Option<InstanceId>,
    /// 親の本体の modules[] における添字。ROOT は 0。
    pub module_index: u32,
    /// インスタンスの定義。ROOT は None。
    pub def: Option<Arc<SubCircuitDef>>,
    /// モジュールの名前（インスタンスパスの 1 段）。ROOT と名前のないモジュールは None。
    pub name: Option<Box<str>>,
}
