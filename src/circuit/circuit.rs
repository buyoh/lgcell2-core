use std::collections::{BTreeSet, HashSet};

use crate::base::CircuitError;
use crate::circuit::{
    CircuitBody, ExpansionLimits, Generator, Input, InputComponent, ModuleInstance, Output,
    OutputComponent, Pos, Wire,
};

/// 実行できるルート回路。`CircuitBody`（セル・ワイヤ・モジュール）に入出力コンポーネントを加えたもの。
/// 構築後は不変。全セルの初期値は 0 (false) 固定。
///
/// 構築時に、コンポーネントの制約と、展開サイズの上限（`ExpansionLimits::DEFAULT`）を検証する。
#[derive(Debug, Clone)]
pub struct Circuit {
    body: CircuitBody,
    /// 全 Input コンポーネント。
    inputs: Vec<Input>,
    /// 全 Output コンポーネント。
    outputs: Vec<Output>,
}

impl Circuit {
    /// Input/Output なしで回路を構築する（既存互換）。
    pub fn new(cells: BTreeSet<Pos>, wires: Vec<Wire>) -> Result<Self, CircuitError> {
        Self::with_components(cells, wires, Vec::new(), Vec::new())
    }

    /// セル定義、ワイヤ定義、Input/Output コンポーネント定義、モジュールから回路を構築する。
    /// コンポーネントの target は `cells` に加える。
    pub fn with_modules(
        mut cells: BTreeSet<Pos>,
        wires: Vec<Wire>,
        inputs: Vec<Input>,
        outputs: Vec<Output>,
        modules: Vec<ModuleInstance>,
    ) -> Result<Self, CircuitError> {
        cells.extend(inputs.iter().map(|i| i.target()));
        cells.extend(outputs.iter().map(|o| o.target()));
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

        let mut output_targets: HashSet<Pos> = HashSet::new();
        for output in &outputs {
            let target = output.target();
            if !output_targets.insert(target) {
                return Err(CircuitError::DuplicateOutputTarget(target));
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

    /// セル定義とワイヤ定義、Input/Output コンポーネント定義から回路を構築する。
    pub fn with_components(
        cells: BTreeSet<Pos>,
        wires: Vec<Wire>,
        inputs: Vec<Input>,
        outputs: Vec<Output>,
    ) -> Result<Self, CircuitError> {
        Self::with_modules(cells, wires, inputs, outputs, Vec::new())
    }

    /// セル定義とワイヤ定義、ジェネレーター定義から回路を構築する。
    /// 既存互換 API として残している。
    pub fn with_generators(
        cells: BTreeSet<Pos>,
        wires: Vec<Wire>,
        generators: Vec<Generator>,
    ) -> Result<Self, CircuitError> {
        let inputs = generators
            .into_iter()
            .map(Input::Generator)
            .collect::<Vec<_>>();
        Self::with_components(cells, wires, inputs, Vec::new())
    }

    /// 回路の構造（セル・ワイヤ・モジュール）を返す。
    pub fn body(&self) -> &CircuitBody {
        &self.body
    }

    /// 全セルの座標一覧を返す。
    pub fn cells(&self) -> &BTreeSet<Pos> {
        self.body.cells()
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

    /// 伝搬順にソート済みのセル一覧を返す。
    pub fn sorted_cells(&self) -> &[Pos] {
        self.body.sorted_cells()
    }

    /// 指定セルに入るワイヤインデックス一覧を返す。
    pub fn incoming_indices(&self, dst: Pos) -> &[usize] {
        self.body.incoming_indices(dst)
    }
}

#[cfg(test)]
#[path = "circuit_tests.rs"]
mod circuit_tests;
