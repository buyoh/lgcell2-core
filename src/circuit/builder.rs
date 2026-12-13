use std::collections::BTreeSet;

use crate::base::CircuitError;
use crate::circuit::{Circuit, CircuitBody, Input, ModuleInstance, Output, Pos, Wire, WireKind};

/// ワイヤの追加時にセルを自動推論するビルダー。
///
/// `Circuit::from_parts()` を直接呼ぶ際に手動管理が必要な
/// `BTreeSet<Pos>` の構築を担い、ワイヤ端点からのセル自動登録を提供する。
/// ルート回路（`build`）と、定義の本体（`build_body`）の両方を組み立てる。
pub struct CircuitBuilder {
    cells: BTreeSet<Pos>,
    wires: Vec<Wire>,
    inputs: Vec<Input>,
    outputs: Vec<Output>,
    modules: Vec<ModuleInstance>,
}

impl CircuitBuilder {
    /// 空のビルダーを作成する。
    pub fn new() -> Self {
        Self {
            cells: BTreeSet::new(),
            wires: Vec::new(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            modules: Vec::new(),
        }
    }

    /// ワイヤを追加し、src/dst をセルとして自動登録する。
    pub fn add_wire(&mut self, src: Pos, dst: Pos, kind: WireKind) -> &mut Self {
        self.cells.insert(src);
        self.cells.insert(dst);
        self.wires.push(Wire::new(src, dst, kind));
        self
    }

    /// ワイヤでつながっていないセルを追加する（定義ポート用）。
    pub fn add_cell(&mut self, pos: Pos) -> &mut Self {
        self.cells.insert(pos);
        self
    }

    /// Input コンポーネントを追加する。
    pub fn add_input(&mut self, input: Input) -> &mut Self {
        self.inputs.push(input);
        self
    }

    /// Output コンポーネントを追加する。
    pub fn add_output(&mut self, output: Output) -> &mut Self {
        self.outputs.push(output);
        self
    }

    /// モジュールインスタンスを追加する。
    pub fn add_module(&mut self, module: ModuleInstance) -> &mut Self {
        self.modules.push(module);
        self
    }

    /// 回路を構築する。
    pub fn build(self) -> Result<Circuit, CircuitError> {
        Circuit::from_parts(
            self.cells,
            self.wires,
            self.inputs,
            self.outputs,
            self.modules,
        )
    }

    /// 定義の本体を構築する。コンポーネントは使わない（定義の UI コンポーネントは
    /// `SubCircuitDef::with_components` で足す。target のセルは `add_cell` で先に加えておく）。
    pub fn build_body(self) -> Result<CircuitBody, CircuitError> {
        debug_assert!(
            self.inputs.is_empty() && self.outputs.is_empty(),
            "build_body() discards components; use build() for a root circuit"
        );
        CircuitBody::new(self.cells, self.wires, self.modules)
    }
}

impl Default for CircuitBuilder {
    fn default() -> Self {
        Self::new()
    }
}
