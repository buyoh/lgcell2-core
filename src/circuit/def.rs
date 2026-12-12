use crate::base::CircuitError;
use crate::circuit::{CircuitBody, ExpandedSize, ExpansionLimits, PortColumn, Pos};

/// サブ回路定義（再利用できる回路テンプレート）。構築後は不変で、インスタンス間で Arc により共有する。
///
/// 構築時に、定義ポートの制約・帯制約・展開サイズの上限（`ExpansionLimits::DEFAULT`）を検証する。
#[derive(Debug)]
pub struct SubCircuitDef {
    /// 定義名。展開後のインスタンス表とデバッグ表示に使う（エラーの包みには使わない）。
    name: String,
    body: CircuitBody,
    /// 定義の入力ポート（定義ローカル座標）。
    input: PortColumn,
    /// 定義の出力ポート（定義ローカル座標）。
    output: PortColumn,
}

impl SubCircuitDef {
    /// 定義を構築する。ポート配列が空の定義も受け付ける（インスタンス化は `ModuleInstance::new` が拒否する）。
    pub fn new(
        name: String,
        body: CircuitBody,
        input: Vec<Pos>,
        output: Vec<Pos>,
    ) -> Result<Self, CircuitError> {
        let input = PortColumn::new(input)?;
        let output = PortColumn::new(output)?;

        if let (Some(in_x), Some(out_x)) = (input.x(), output.x())
            && out_x <= in_x
        {
            return Err(CircuitError::SubOutputBeforeSubInput { in_x, out_x });
        }

        for &pos in input.as_slice().iter().chain(output.as_slice()) {
            if !body.cells().contains(&pos) {
                return Err(CircuitError::PortCellNotFound(pos));
            }
        }

        for &pos in input.as_slice() {
            if !body.incoming_indices(pos).is_empty() {
                return Err(CircuitError::SubInputHasIncomingWires(pos));
            }
        }

        let def = Self {
            name,
            body,
            input,
            output,
        };

        // 深さの上限により、定義の入れ子の解放（Drop）と flatten の再帰が stack overflow しない。
        // 未使用の定義にも課す。
        ExpansionLimits::DEFAULT.check(&def.instantiated_size())?;

        def.check_band()?;
        Ok(def)
    }

    /// 帯制約: 定義自身のポート以外のすべてのセル c が、辞書順で
    /// 「すべての入力ポート < c < すべての出力ポート」を満たすことを検証する。
    /// 違反したセルのうち辞書順で最小のものを返す。
    ///
    /// Bug fix (spec-review 01): 階層エンジンの `evaluate_module` は親の入力値をサブ回路の
    /// `cell_values` と `prev_cell_values` の両方に書いていた。そのため、入力ポートから辞書順で
    /// 手前のセルへ向かう逆方向（遅延）ワイヤが前 tick ではなく今 tick の値を読み、
    /// インライン展開した回路と結果が変わっていた。
    /// 帯制約で入力ポートより手前（および出力ポートより後ろ）にセルを置くこと自体を禁止し、
    /// 定義のローカル座標での遅延判定と、展開後の処理順を一致させる。
    /// 対象には、定義の中に置いたモジュールのポートセルも含む（含めないと、ネストした
    /// モジュールの出力を出力ポートより後ろに置けて、同じ食い違いが起こる）。
    fn check_band(&self) -> Result<(), CircuitError> {
        // ポート列は y 昇順の列なので、最後の入力ポートが最大、最初の出力ポートが最小
        let lower = self.input.last();
        let upper = self.output.first();
        for &cell in self.body.sorted_cells() {
            if self.input.contains(cell) || self.output.contains(cell) {
                continue;
            }
            let before_input = lower.is_some_and(|lo| cell <= lo);
            let after_output = upper.is_some_and(|hi| cell >= hi);
            if before_input || after_output {
                return Err(CircuitError::SubCellOutsideBand(cell));
            }
        }
        Ok(())
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn body(&self) -> &CircuitBody {
        &self.body
    }

    /// 定義の入力ポート（定義ローカル座標）。
    pub fn input(&self) -> &PortColumn {
        &self.input
    }

    /// 定義の出力ポート（定義ローカル座標）。
    pub fn output(&self) -> &PortColumn {
        &self.output
    }

    /// 1 回インスタンス化したときに増える展開セル数。
    /// 定義ポートは親のモジュールポートと同一視されるので数えない。
    pub fn inner_cells(&self) -> u64 {
        let ports = (self.input.len() + self.output.len()) as u64;
        self.body.expanded().cells.saturating_sub(ports)
    }

    /// この定義を 1 回インスタンス化したときの規模。上限の判定に使う。
    pub fn instantiated_size(&self) -> ExpandedSize {
        let body = self.body.expanded();
        ExpandedSize {
            cells: body.cells,
            wires: body.wires,
            instances: body.instances.saturating_add(1),
            depth: body.depth.saturating_add(1),
        }
    }
}
