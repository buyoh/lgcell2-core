use std::collections::HashMap;

use crate::circuit::Pos;
use crate::circuit::flat::{CellAddr, InstanceInfo};

/// 展開済みの回路。展開セルを処理順に並べ、入力ワイヤを CSR で持つ。構築後は不変。
///
/// 展開セルは、サブ回路のモジュールを名前空間付きで親に埋め込んだあとのセルである。
/// 定義ポートのセルは親側のポートセルと同一視され、最も外側のアドレス（正規アドレス）で表す。
/// 意味の定義は docs/spec/sub-circuit.md の「シミュレーション動作」を参照。
#[derive(Debug, Clone)]
pub struct FlatCircuit {
    /// 展開セル（処理順）→ 正規アドレス。
    pub(super) addrs: Vec<CellAddr>,
    /// 展開セルの種類。
    pub(super) kinds: Vec<FlatCellKind>,
    /// CSR: 展開セル i の入力ワイヤは incoming[incoming_start[i]..incoming_start[i + 1]]。
    pub(super) incoming_start: Vec<u32>,
    pub(super) incoming: Vec<FlatWire>,
    /// インスタンス表（InstanceId の値が添字）。
    pub(super) instances: Vec<InstanceInfo>,
    /// ルートのセル（Circuit::sorted_cells() の順）→ 展開セル。
    pub(super) root_cells: Vec<u32>,
    /// ルートのセルの座標 → 展開セル（set_cell・tester・generator 用）。
    pub(super) root_index: HashMap<Pos, u32>,
}

/// 展開後のワイヤ（dst は CSR の位置で表す）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlatWire {
    /// 入力元の展開セル。
    pub src: u32,
    /// 反転して伝搬するなら true。
    pub negative: bool,
    /// ワイヤを含む定義のローカル座標で dst < src なら true（前 tick の値を読む）。
    pub delayed: bool,
}

impl FlatWire {
    /// ワイヤ極性を適用した伝搬値を返す。
    pub fn propagate(&self, src_value: bool) -> bool {
        src_value != self.negative
    }
}

/// 展開セルの値の決め方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlatCellKind {
    /// 入力ワイヤがある。OR 合成で計算する。
    Computed,
    /// 外部駆動セル（generator の target）。tick の開始時に書き込まれた値のまま。
    External,
    /// 入力ワイヤがなく、外部駆動でもない。前 tick の値を保持する。
    Held,
}

impl FlatCircuit {
    /// 展開セル数。
    pub fn len(&self) -> usize {
        self.addrs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.addrs.is_empty()
    }

    /// 展開セル（処理順の添字）の正規アドレス。
    pub fn addr(&self, index: usize) -> CellAddr {
        self.addrs[index]
    }

    /// 全展開セルの正規アドレス（処理順）。
    pub fn addrs(&self) -> &[CellAddr] {
        &self.addrs
    }

    /// 展開セルの種類。
    pub fn kind(&self, index: usize) -> FlatCellKind {
        self.kinds[index]
    }

    /// 展開セルへの入力ワイヤ。
    pub fn incoming(&self, index: usize) -> &[FlatWire] {
        let start = self.incoming_start[index] as usize;
        let end = self.incoming_start[index + 1] as usize;
        &self.incoming[start..end]
    }

    /// 展開後のワイヤ数。
    pub fn wire_count(&self) -> usize {
        self.incoming.len()
    }

    /// インスタンス表（`InstanceId::index()` が添字。先頭は ROOT）。
    pub fn instances(&self) -> &[InstanceInfo] {
        &self.instances
    }

    /// ルートのセル（`Circuit::sorted_cells()` の順）に対応する展開セル。
    pub fn root_cells(&self) -> &[u32] {
        &self.root_cells
    }

    /// ルートのセルの座標から展開セルを引く。
    pub fn root_index(&self, pos: Pos) -> Option<usize> {
        self.root_index.get(&pos).map(|&i| i as usize)
    }
}
