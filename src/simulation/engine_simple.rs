use std::collections::HashMap;

use crate::base::SimulationError;
use crate::circuit::flat::{CellAddr, FlatCellKind, FlatCircuit, flatten};
use crate::circuit::{Circuit, InputComponent, Output, OutputComponent, Pos};
use crate::simulation::engine::{OutputFormat, Simulator, StepResult, TesterResult, TickOutput};

/// 中断可能シミュレーションエンジン。
///
/// 構築時に回路を `FlatCircuit`（サブ回路をインライン展開した回路）に変換し、
/// 展開セルを 1 個ずつ（`step()`）処理する。外部 API はルートのセルだけを扱う。
///
/// tick 内の途中状態（`cell_index > 0`）を「更新中」と呼ぶ。
/// 更新中は一部のフィールドが不完全な値を持つため、
/// 状態の読み取りには注意が必要。
#[derive(Debug, Clone)]
pub struct SimulatorSimple {
    /// ルート回路。外部 API（circuit()、tester、generator）用。不変。
    circuit: Circuit,
    /// 展開済みの回路。不変。
    flat: FlatCircuit,
    /// 展開セルの前 tick の値（処理順で添字づけ）。
    prev_cell_values: Vec<bool>,
    /// 展開セルの現在の値（処理順で添字づけ）。
    cell_values: Vec<bool>,
    /// circuit.inputs() と同じ順の、generator の target の展開セル。不変。
    input_cells: Vec<usize>,
    /// circuit.outputs() と同じ順の、tester の対象の展開セル（インスタンスの中も含む）。不変。
    output_cells: Vec<usize>,
    tick: u64,
    cell_index: usize,
    last_output: TickOutput,
    output_format: OutputFormat,
}

impl SimulatorSimple {
    /// AllCell 形式でシミュレータを構築する。
    /// 構築直後は更新完了状態（`is_updating() == false`）。
    pub fn new(circuit: Circuit) -> Self {
        Self::with_output_format(circuit, OutputFormat::AllCell)
    }

    /// 出力形式を指定してシミュレータを構築する。
    /// 構築直後は更新完了状態（`is_updating() == false`）。
    pub fn with_output_format(circuit: Circuit, output_format: OutputFormat) -> Self {
        let flat = flatten(&circuit);
        let cell_count = flat.len();
        let input_cells = circuit
            .inputs()
            .iter()
            .map(|input| {
                flat.root_index(input.target())
                    .expect("generator target must be a root cell")
            })
            .collect();
        let output_cells = circuit
            .outputs()
            .iter()
            .map(|output| {
                // インスタンスパスとセルの存在は Circuit::from_parts で検証済み
                let instance = flat
                    .instance_by_path(output.instance())
                    .expect("output instance path must be valid");
                flat.index_of(CellAddr::new(instance, output.target()))
                    .expect("output target must be a cell of the instance")
            })
            .collect();

        let mut simulator = Self {
            circuit,
            flat,
            prev_cell_values: vec![false; cell_count],
            cell_values: vec![false; cell_count],
            input_cells,
            output_cells,
            tick: 0,
            cell_index: 0,
            last_output: TickOutput {
                tick: None,
                cells: HashMap::new(),
            },
            output_format,
        };
        // 初期出力は build_output() で構築する（出力形式ごとの構築ロジックを 1 箇所にまとめる）。
        // 構築直後は全セルが false、tick は未実行（None）なので、以前の個別の初期化と同じ結果になる。
        simulator.last_output = simulator.build_output(None);
        simulator
    }

    /// 展開済みの回路を返す。不変であるため更新中でも安全。
    pub fn flat(&self) -> &FlatCircuit {
        &self.flat
    }

    /// インスタンスパス（モジュール名を `/` でつないだもの。空ならルート）が指すインスタンスの、
    /// 定義のローカル座標 `pos` のセルの値を返す。セルがなければ `Ok(None)`。
    ///
    /// 値は直近に完了した tick のもの（更新中でも途中の値は返さない）。出力形式
    /// （`OutputFormat`）によらず読める。定義ポートのセルは、同一視した親側のセルの値になる。
    /// パスがどのインスタンスも指さないなら `UnknownInstance`。
    pub fn instance_cell(&self, path: &str, pos: Pos) -> Result<Option<bool>, SimulationError> {
        let instance = self
            .flat
            .instance_by_path(path)
            .ok_or_else(|| SimulationError::UnknownInstance(path.to_string()))?;
        // prev_cell_values は complete_tick() で直近の tick の値になり、set_cell() でも更新される
        Ok(self
            .flat
            .index_of(CellAddr::new(instance, pos))
            .map(|index| self.prev_cell_values[index]))
    }

    fn apply_inputs(&mut self) {
        for (input, &index) in self.circuit.inputs().iter().zip(&self.input_cells) {
            self.cell_values[index] = input.value_at(self.tick);
        }
    }

    fn complete_tick(&mut self) {
        self.prev_cell_values.copy_from_slice(&self.cell_values);
        // Bug fix: last_output used to be rebuilt after tick increment, which made snapshot
        // numbering 1-based and disconnected from verify_testers(). Rebuilding here keeps both
        // the cache and the completed tick index aligned.
        self.last_output = self.build_output(Some(self.tick));
        self.cell_index = 0;
        self.tick += 1;
    }

    /// 展開セル i の今 tick の値を計算する。
    fn compute_cell(&self, i: usize) -> bool {
        match self.flat.kind(i) {
            // 入力コンポーネント対象セルは apply_inputs() で既に値が設定されている
            FlatCellKind::External => self.cell_values[i],
            FlatCellKind::Held => self.prev_cell_values[i],
            FlatCellKind::Computed => self.flat.incoming(i).iter().any(|wire| {
                let src = wire.src as usize;
                let src_value = if wire.delayed {
                    self.prev_cell_values[src]
                } else {
                    self.cell_values[src]
                };
                wire.propagate(src_value)
            }),
        }
    }

    fn build_output(&self, tick: Option<u64>) -> TickOutput {
        let root_values = self
            .circuit
            .cells()
            .iter()
            .zip(self.flat.root_cells())
            .map(|(&pos, &index)| (pos, self.cell_values[index as usize]));
        let cells = match &self.output_format {
            OutputFormat::AllCell => root_values.collect(),
            OutputFormat::ViewPort(rects) => root_values
                .filter(|(pos, _)| rects.iter().any(|rect| rect.contains(*pos)))
                .collect(),
        };

        TickOutput { tick, cells }
    }
}

impl Simulator for SimulatorSimple {
    fn step(&mut self) -> StepResult {
        if self.cell_index == 0 {
            self.apply_inputs();
        }

        // Bug fix: セル数 0 の回路（例: `{"wires":[]}` や Web UI の空キャンバス）は
        // パーサ・Circuit ともに正しい値として受理されるが、以前は下の
        // `sorted_cells()[cell_idx]` が index out of bounds で panic していた
        // （WASM ではトラップし、wasm-bindgen の借用フラグが残ってオブジェクトがリークする）。
        // 評価するセルが無いので、何も変化しない tick として即座に完了させる。
        if self.flat.is_empty() {
            self.complete_tick();
            return StepResult::TickComplete;
        }

        let i = self.cell_index;
        self.cell_values[i] = self.compute_cell(i);

        self.cell_index += 1;
        if self.cell_index >= self.flat.len() {
            self.complete_tick();
            StepResult::TickComplete
        } else {
            StepResult::Continue
        }
    }

    /// 直近で完了した tick のテスター検証を行い、不一致を返す。
    ///
    /// 更新中に呼び出した場合、`cell_values` が不完全なため正しい結果が得られない。
    /// 更新完了状態（`is_updating() == false`）で呼び出すこと。
    fn verify_testers(&self) -> Vec<TesterResult> {
        if self.tick == 0 {
            return Vec::new();
        }

        let observed_tick = self.tick - 1;
        let mut mismatches = Vec::new();
        for (output, &index) in self.circuit.outputs().iter().zip(&self.output_cells) {
            match output {
                Output::Tester(tester) => {
                    if let Some(expected) = tester.expected_at(observed_tick) {
                        let actual = self.cell_values[index];
                        if actual != expected {
                            mismatches.push(TesterResult {
                                instance: tester.instance().to_string(),
                                target: tester.target(),
                                tick: observed_tick,
                                expected,
                                actual,
                            });
                        }
                    }
                }
            }
        }

        mismatches
    }

    /// 回路定義を取得する。不変であるため更新中でも安全。
    fn circuit(&self) -> &Circuit {
        &self.circuit
    }

    /// 指定セルの値を更新する。ルートのセルだけを指定できる。
    ///
    /// モジュールの出力ポートは、定義の出力ポートと同じ展開セルなので、
    /// 定義の中のワイヤからも書き込んだ値が見える（インライン展開と同じ動作）。
    fn set_cell(&mut self, pos: Pos, value: bool) -> Result<(), SimulationError> {
        let index = self
            .flat
            .root_index(pos)
            .ok_or(SimulationError::UnknownCell(pos))?;
        // Bug fix (code-review-2026-12-12/05): 以前は tick の途中でも受け付け、
        // replay_tick() が途中まで計算した値から出力を作り直していた。tick 番号は前の tick の
        // まま、どの tick にも存在しない組み合わせのセル値を出力していた。
        // tick の途中の書き込みは、その tick のどこまでに効くかも決まらないため拒否する。
        if self.is_updating() {
            return Err(SimulationError::SetCellWhileUpdating(pos));
        }
        self.cell_values[index] = value;
        self.prev_cell_values[index] = value;

        self.replay_tick();

        Ok(())
    }

    /// 現在の出力キャッシュを返す。
    ///
    /// 更新中は前回 complete_tick() 時点の値を返す（現 tick の途中経過は反映されない）。
    /// 更新完了状態では直近の tick 完了時の値を返す。
    fn last_output(&self) -> &TickOutput {
        &self.last_output
    }

    /// 現在の状態から出力キャッシュを再構築する。
    ///
    /// 更新中に呼び出した場合、不完全な `cell_values` から出力が構築されるため、
    /// 一部のセルが前 tick の値のままになる。
    fn replay_tick(&mut self) {
        // セルだけを作り直し、直近に完了した tick の番号は保つ
        self.last_output = self.build_output(self.last_output.tick);
    }

    /// 完了した tick 数を返す（次に実行される tick の 0-based 番号でもある）。
    ///
    /// 更新中は現在処理中の tick 番号を返す。
    /// 更新完了状態では、直近に完了した tick + 1 を返す。
    fn current_tick(&self) -> u64 {
        self.tick
    }

    /// 現在 tick 内で次に処理される展開セルを返す。
    ///
    /// 更新中は次の step() で処理されるセルを返す。
    /// 更新完了状態では最初のセルを返す（次の tick の先頭）。
    fn current_cell(&self) -> Option<CellAddr> {
        (self.cell_index < self.flat.len()).then(|| self.flat.addr(self.cell_index))
    }

    /// 出力形式を変更する。即時反映したい場合は `replay_tick()` を呼ぶ。
    /// 更新中でも安全に呼び出せる。
    fn set_output_format(&mut self, output_format: OutputFormat) {
        self.output_format = output_format;
    }

    /// tick 内の更新処理中かどうかを返す。
    ///
    /// `true` の場合、`cell_values` は部分的にしか更新されておらず、
    /// `last_output` は前 tick の値のまま。
    /// `false` の場合、全フィールドが整合した状態にある。
    fn is_updating(&self) -> bool {
        self.cell_index > 0
    }
}
