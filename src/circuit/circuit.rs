use std::collections::{BTreeSet, HashSet};

use crate::base::CircuitError;
use crate::circuit::{
    CircuitBody, ExpansionLimits, Input, InputComponent, ModuleInstance, Output, OutputComponent,
    Pos, Wire,
};

/// 実行できるルート回路。`CircuitBody`（セル・ワイヤ・モジュール）に入出力コンポーネントを加えたもの。
/// 構築後は不変。全セルの初期値は 0 (false) 固定。
///
/// 構築時に、コンポーネントの制約と、展開サイズの上限（`ExpansionLimits::DEFAULT`）を検証する。
/// 構築の入口は `from_parts` と `CircuitBuilder`（ワイヤからセルを推論する）の 2 つ。
#[derive(Debug, Clone)]
pub struct Circuit {
    body: CircuitBody,
    /// 全 Input コンポーネント。
    inputs: Vec<Input>,
    /// 全 Output コンポーネント。
    outputs: Vec<Output>,
}

impl Circuit {
    /// セル定義、ワイヤ定義、Input/Output コンポーネント定義、モジュールから回路を構築する。
    /// コンポーネントの target と、モジュールのポートは `cells` に加える。
    pub fn from_parts(
        mut cells: BTreeSet<Pos>,
        wires: Vec<Wire>,
        inputs: Vec<Input>,
        outputs: Vec<Output>,
        modules: Vec<ModuleInstance>,
    ) -> Result<Self, CircuitError> {
        cells.extend(inputs.iter().map(|i| i.target()));
        // インスタンスの中を観測する Output の target は、そのインスタンスの定義のセルなので加えない
        cells.extend(
            outputs
                .iter()
                .filter(|o| o.instance().is_empty())
                .map(|o| o.target()),
        );
        let body = CircuitBody::new(cells, wires, modules)?;

        let mut input_targets: HashSet<Pos> = HashSet::new();
        for input in &inputs {
            let target = input.target();
            if !body.incoming_indices(target).is_empty() {
                return Err(CircuitError::InputTargetHasIncomingWires(target));
            }
            if !input_targets.insert(target) {
                return Err(CircuitError::DuplicateInputTarget(target));
            }
        }

        let mut output_targets: HashSet<(&str, Pos)> = HashSet::new();
        for output in &outputs {
            let (instance, target) = (output.instance(), output.target());
            if !instance.is_empty() {
                let def_body = body
                    .resolve_path(instance)
                    .ok_or_else(|| CircuitError::InstanceNotFound(instance.to_string()))?;
                if !def_body.contains_cell(target) {
                    return Err(CircuitError::InstanceCellNotFound {
                        instance: instance.to_string(),
                        pos: target,
                    });
                }
            }
            if !output_targets.insert((instance, target)) {
                return Err(if instance.is_empty() {
                    CircuitError::DuplicateOutputTarget(target)
                } else {
                    // target はインスタンスのローカル座標なので、ルートの座標としては報告しない
                    CircuitError::DuplicateInstanceOutputTarget {
                        instance: instance.to_string(),
                        pos: target,
                    }
                });
            }
        }

        for module in body.modules() {
            for &pos in module.output().as_slice() {
                if input_targets.contains(&pos) {
                    return Err(CircuitError::ModuleOutputIsInputTarget(pos));
                }
            }
        }

        ExpansionLimits::DEFAULT.check(body.expanded())?;

        Ok(Self {
            body,
            inputs,
            outputs,
        })
    }

    /// 回路の構造（セル・ワイヤ・モジュール）を返す。
    pub fn body(&self) -> &CircuitBody {
        &self.body
    }

    /// 全セルの座標を、処理順（座標の辞書順）で返す。
    pub fn cells(&self) -> &[Pos] {
        self.body.cells()
    }

    /// 指定座標のセルがあるかを返す。
    pub fn contains_cell(&self, pos: Pos) -> bool {
        self.body.contains_cell(pos)
    }

    /// 全ワイヤを返す。
    pub fn wires(&self) -> &[Wire] {
        self.body.wires()
    }

    /// 全 Input コンポーネントを返す。
    pub fn inputs(&self) -> &[Input] {
        &self.inputs
    }

    /// 全モジュールを返す。
    pub fn modules(&self) -> &[ModuleInstance] {
        self.body.modules()
    }

    /// 全 Output コンポーネントを返す。
    pub fn outputs(&self) -> &[Output] {
        &self.outputs
    }

    /// 指定セルに入るワイヤインデックス一覧を返す。
    pub fn incoming_indices(&self, dst: Pos) -> &[usize] {
        self.body.incoming_indices(dst)
    }
}

#[cfg(test)]
#[path = "circuit_tests.rs"]
mod circuit_tests;
