use crate::base::{CircuitError, ExpansionKind};

/// 展開後の規模（サブ回路をすべてインライン展開した後のセル数など）。
///
/// `CircuitBody::new` が、子の定義の値から DAG 上のメモ化 DP で計算する。飽和加算で計算する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExpandedSize {
    /// 展開セル数。
    pub cells: u64,
    /// 展開後のワイヤ数。
    pub wires: u64,
    /// 展開後のインスタンス数（この本体自身を含まない）。
    pub instances: u64,
    /// モジュールのネストの深さ（モジュールを含まなければ 0）。
    pub depth: u32,
}

/// 展開サイズの上限。
///
/// `DEFAULT` はビルド定数で、`SubCircuitDef::new` とルートの `Circuit` の構築時に必ず判定する。
/// それより小さい上限は `lowered` で作り、parser（WASM API）から追加で判定する。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpansionLimits {
    pub cells: u64,
    pub wires: u64,
    pub instances: u64,
    pub depth: u32,
}

impl ExpansionLimits {
    /// ビルド定数の上限。これより大きい値は指定できない。
    /// 展開セル 100 万・ワイヤ 400 万・インスタンス 100 万で、シミュレータの常駐メモリは約 70MB。
    pub const DEFAULT: Self = Self {
        cells: 1_000_000,
        wires: 4_000_000,
        instances: 1_000_000,
        depth: 64,
    };

    /// 各値を DEFAULT 以下に切り詰めた上限を作る（引き下げのみ）。
    pub fn lowered(cells: u64, wires: u64, instances: u64, depth: u32) -> Self {
        let d = Self::DEFAULT;
        Self {
            cells: cells.min(d.cells),
            wires: wires.min(d.wires),
            instances: instances.min(d.instances),
            depth: depth.min(d.depth),
        }
    }

    /// size が上限を超えていればエラーを返す。
    /// 判定の順は cells → wires → instances → depth で、最初に超えた項目のエラーを返す。
    pub fn check(&self, size: &ExpandedSize) -> Result<(), CircuitError> {
        let counts = [
            (ExpansionKind::Cells, self.cells, size.cells),
            (ExpansionKind::Wires, self.wires, size.wires),
            (ExpansionKind::Instances, self.instances, size.instances),
        ];
        for (kind, limit, actual) in counts {
            if actual > limit {
                return Err(CircuitError::ExpansionLimitExceeded {
                    kind,
                    limit,
                    actual,
                });
            }
        }
        if size.depth > self.depth {
            return Err(CircuitError::NestingDepthLimitExceeded { limit: self.depth });
        }
        Ok(())
    }
}

impl Default for ExpansionLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}
