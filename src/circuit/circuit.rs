use std::collections::{BTreeSet, HashSet};

use crate::base::{CircuitError, InstanceReferrer};
use crate::circuit::component_check::{check_display_footprints, check_input_targets};
use crate::circuit::console::{ConsoleLayout, check_console_refs};
use crate::circuit::{
    CircuitBody, ExpansionLimits, Input, InputComponent, ModuleInstance, Output, OutputComponent,
    OutputKind, Pos, Wire,
};

/// 実行できるルート回路。`CircuitBody`（セル・ワイヤ・モジュール）に入出力コンポーネントを加えたもの。
/// 構築後は不変。全セルの初期値は 0 (false) 固定。
///
/// 構築時に、コンポーネントの制約（入力の target・出力の重複・表示コンポーネントの占有マス）と、
/// 展開サイズの上限（`ExpansionLimits::DEFAULT`）を検証する。
/// 構築の入口は `from_parts` と `CircuitBuilder`（ワイヤからセルを推論する）の 2 つ。
///
/// GUI 向けの操作画面の配置（コンソール）を `with_console` で付けられる。シミュレーションには使わない
/// （表示用のデータも、cell_light と同じく `Circuit` に置く）。
#[derive(Debug, Clone)]
pub struct Circuit {
    body: CircuitBody,
    inputs: Vec<Input>,
    outputs: Vec<Output>,
    /// コンソール（GUI 向けの操作画面の配置）。シミュレーションには使わない。
    console: Option<ConsoleLayout>,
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
        // インスタンスの中を観測する Output の target は、そのインスタンスの定義のセルなので加えない（Output::cells）
        cells.extend(outputs.iter().flat_map(Output::cells));
        let body = CircuitBody::new(cells, wires, modules)?;

        check_input_targets(&body, inputs.iter().map(|i| i.target()))?;

        // 出力の重複は種類ごとに判定する。ライト（表示）とテスター（検証）は役割が違い、
        // 同じセルを表示しながら検証できるようにする（docs-ai/done-task/ui-components/data-model.md）
        let mut output_targets: HashSet<(OutputKind, &str, Pos)> = HashSet::new();
        for output in &outputs {
            let (instance, target) = (output.instance(), output.target());
            // instance が空でない出力は tester だけ（表示コンポーネントは instance を持たない）
            if let Output::Tester(_) = output
                && !instance.is_empty()
            {
                let def_body =
                    body.resolve_path(instance)
                        .ok_or_else(|| CircuitError::InstanceNotFound {
                            instance: instance.to_string(),
                            referrer: InstanceReferrer::Tester { target },
                        })?;
                if !def_body.contains_cell(target) {
                    return Err(CircuitError::InstanceCellNotFound {
                        instance: instance.to_string(),
                        pos: target,
                    });
                }
            }
            if !output_targets.insert((output.kind(), instance, target)) {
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
        // 表示コンポーネントはルートのセルだけを指す（instance を持たない）
        check_display_footprints(
            &body,
            outputs.iter().filter_map(|output| match output {
                Output::CellLight(light) => Some(light.target()),
                Output::Tester(_) | Output::CellColor3Light(_) => None,
            }),
            outputs.iter().filter_map(|output| match output {
                Output::CellColor3Light(light) => Some(light),
                Output::Tester(_) | Output::CellLight(_) => None,
            }),
        )?;

        ExpansionLimits::DEFAULT.check(body.expanded())?;

        Ok(Self {
            body,
            inputs,
            outputs,
            console: None,
        })
    }

    /// コンソールを付ける。コンソールの参照（ボタン・ライト・インスタンス）を検証する
    /// （幾何は `ConsoleLayout::new` で検証済み）。
    pub fn with_console(mut self, console: ConsoleLayout) -> Result<Self, CircuitError> {
        check_console_refs(&self, &console)?;
        self.console = Some(console);
        Ok(self)
    }

    /// コンソール。なければ `None`。
    pub fn console(&self) -> Option<&ConsoleLayout> {
        self.console.as_ref()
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
