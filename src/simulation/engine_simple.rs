use std::sync::OnceLock;
use std::time::Duration;

use crate::base::SimulationError;
use crate::circuit::flat::{CellAddr, FlatCellKind, FlatCircuit, flatten};
use crate::circuit::{Circuit, Generator, Input, Pos};
use crate::simulation::button::{ButtonInputs, ButtonState};
use crate::simulation::clock::ClockInputs;
use crate::simulation::engine::{OutputFormat, Simulator, StepResult, TesterResult, TickOutput};
use crate::simulation::input_override::InputOverrides;
use crate::simulation::output::OutputProjector;
use crate::simulation::output_components::{OutputComponentInfo, OutputComponents};
use crate::simulation::random::RandomInputs;
use crate::simulation::tester::TesterVerifier;

/// 中断可能シミュレーションエンジン。
///
/// 構築時に回路を `FlatCircuit`（サブ回路をインライン展開した回路）に変換し、
/// 展開セルを 1 個ずつ（`step()`）処理する。`Simulator` の API と出力はルートのセルだけを扱い、
/// インスタンスの中はインスタンスパスで指すメソッド（`instance_cell` など）で扱う。
/// 出力の切り出しは `OutputProjector`、テスター検証は `TesterVerifier`、ボタンの値は `ButtonInputs`、
/// rand_in の値は `RandomInputs`、clock の値は `ClockInputs`、入力の強制は `InputOverrides`、出力コンポーネントの一覧は `OutputComponents` に任せ、
/// このエンジンは展開セルの値の計算と、tick・経過時間の進行だけを持つ。
///
/// tick 内の途中状態（`cell_index > 0`）を「更新中」と呼ぶ。
/// 更新中は一部のフィールドが不完全な値を持つため、
/// 状態の読み取りには注意が必要。
#[derive(Debug, Clone)]
pub struct SimulatorSimple {
    /// ルート回路。外部 API（circuit()、入出力コンポーネント）用。不変。
    circuit: Circuit,
    /// 展開済みの回路。不変。
    flat: FlatCircuit,
    /// 展開セルの前 tick の値（処理順で添字づけ）。
    prev_cell_values: Vec<bool>,
    /// 展開セルの現在の値（処理順で添字づけ）。
    cell_values: Vec<bool>,
    /// generator ごとの（generator, target の展開セル）。不変。
    /// tick ごとの分岐をなくすため、`circuit.inputs()` の添字ではなく generator を複製して持つ。
    /// ボタン・rand_in・clock のセルは ButtonInputs・RandomInputs・ClockInputs だけが書く（同じセルを 2 か所から書かない）。
    generator_cells: Vec<(Generator, usize)>,
    /// ボタンの値と対象の展開セル（定義の中のボタンはインスタンスごと）。値は set_button で変わる。
    buttons: ButtonInputs,
    /// rand_in の対象の展開セルとシード（定義の中の rand_in はインスタンスごと）。シードは set_random_seed で変わる。
    random: RandomInputs,
    /// clock の対象の展開セルと状態（定義の中の clock はインスタンスごと）。状態は tick の開始時に経過時間で進む。
    clocks: ClockInputs,
    /// 強制した入力の値。set_input_override で変わる。
    overrides: InputOverrides,
    /// 経過時間（初期値 0）。advance_time で増える。clock の値を決める。
    elapsed: Duration,
    /// テスター検証（対象の展開セルを解決済み）。不変。
    testers: TesterVerifier,
    /// 出力コンポーネント（tester・ライト）の一覧。GUI 向け。不変。
    output_components: OutputComponents,
    tick: u64,
    cell_index: usize,
    /// 出力キャッシュ。空なら、`last_output()` で読まれたときに直近に完了した tick の値
    /// （`prev_cell_values`）から作る。tick の完了・`set_cell`・更新中でない `replay_tick` で空にする。
    /// 遅延させるのは、tick ごとに全セルぶんの `HashMap` を作ると、結果を読まない `run(n)` でも
    /// 1 tick の時間の 2 割近くを占めるため（code-review-2026-12-12/07）。
    /// `SimulatorSimple` を `Sync` のまま保つため、`OnceCell` ではなく `OnceLock` を使う。
    last_output: OnceLock<TickOutput>,
    /// 出力形式に合わせた出力の切り出し。`set_output_format` で作り直す。
    projector: OutputProjector,
}

impl SimulatorSimple {
    /// AllCell 形式でシミュレータを構築する。
    pub fn new(circuit: Circuit) -> Self {
        Self::with_output_format(circuit, OutputFormat::AllCell)
    }

    /// 出力形式を指定してシミュレータを構築する。
    /// 構築直後は更新完了状態（`is_updating() == false`）。
    pub fn with_output_format(circuit: Circuit, output_format: OutputFormat) -> Self {
        let flat = flatten(&circuit);
        let cell_count = flat.len();
        let generator_cells = circuit
            .inputs()
            .iter()
            .filter_map(|input| match input {
                Input::Generator(generator) => Some(generator),
                Input::Button(_) | Input::Random(_) | Input::Clock(_) => None,
            })
            .map(|generator| {
                let cell = flat
                    .root_index(generator.target())
                    .expect("generator target must be a root cell");
                (generator.clone(), cell)
            })
            .collect();
        let buttons = ButtonInputs::new(circuit.inputs(), &flat);
        let random = RandomInputs::new(circuit.inputs(), &flat);
        let clocks = ClockInputs::new(circuit.inputs(), &flat);
        let testers = TesterVerifier::new(circuit.outputs(), &flat);
        let output_components = OutputComponents::new(circuit.outputs(), &flat);
        let projector = OutputProjector::new(circuit.cells(), flat.root_cells(), &output_format);

        Self {
            circuit,
            flat,
            prev_cell_values: vec![false; cell_count],
            cell_values: vec![false; cell_count],
            generator_cells,
            buttons,
            random,
            clocks,
            overrides: InputOverrides::default(),
            elapsed: Duration::ZERO,
            testers,
            output_components,
            tick: 0,
            cell_index: 0,
            last_output: OnceLock::new(),
            projector,
        }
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
        Ok(self
            .flat
            .index_of(self.addr_by_path(path, pos)?)
            .map(|index| self.prev_cell_values[index]))
    }

    /// 直近に完了した tick の、全展開セルの値（初期状態では `set_cell` 後の値）。添字は展開セル（`flat()`）。
    /// 更新中でも途中の値は返さない。値は `instance_cell` と同じで、解決済みの添字で繰り返し読むために使う。
    pub fn completed_values(&self) -> &[bool] {
        &self.prev_cell_values
    }

    /// インスタンスパス `path`（空ならルート）の、定義のローカル座標 `pos` のセルの値を設定する。
    /// 規則は `Simulator::set_cell` と同じ（現在の値と前 tick の値の両方を設定し、更新中は拒否する）。
    /// 定義ポートのセルは、同一視した親側のセルを設定する（`instance_cell` の読み出しと同じ）。
    ///
    /// パスがどのインスタンスも指さないなら `UnknownInstance`、セルがなければ `UnknownCell`、
    /// 更新中なら `SetCellWhileUpdating`。
    pub fn set_instance_cell(
        &mut self,
        path: &str,
        pos: Pos,
        value: bool,
    ) -> Result<(), SimulationError> {
        let index = self
            .flat
            .index_of(self.addr_by_path(path, pos)?)
            .ok_or(SimulationError::UnknownCell(pos))?;
        self.set_cell_at(index, pos, value)
    }

    /// インスタンスパスとローカル座標のアドレス。パスがどのインスタンスも指さないなら `UnknownInstance`。
    fn addr_by_path(&self, path: &str, pos: Pos) -> Result<CellAddr, SimulationError> {
        self.flat
            .instance_by_path(path)
            .map(|instance| CellAddr::new(instance, pos))
            .ok_or_else(|| SimulationError::UnknownInstance(path.to_string()))
    }

    /// 入力コンポーネントを指す参照の展開セル。正規アドレスが指定と一致するセルだけを返す。
    ///
    /// 定義ポートのセルは親側の展開セルに解決される（`index_of`）。親側のセルの入力コンポーネントを
    /// 子のローカル座標で操作できないようにするため、一致を確かめる（入力コンポーネントは定義ポートに
    /// 置けないので、その正規アドレスは自分のアドレス）。
    fn canonical_cell(&self, path: &str, pos: Pos) -> Result<Option<usize>, SimulationError> {
        let addr = self.addr_by_path(path, pos)?;
        Ok(self
            .flat
            .index_of(addr)
            .filter(|&cell| self.flat.addr(cell) == addr))
    }

    /// インスタンスパス `path`（空ならルート）の、定義のローカル座標 `pos` のボタンの値を設定する。
    ///
    /// 値は次の tick の開始時（apply_inputs）に対象セルへ書き込まれる。出力キャッシュ
    /// （last_output）とセルの値はすぐには変わらない。tick の途中（is_updating）でも呼べ、
    /// そのときも次の tick から効く（現在の tick の apply_inputs は済んでいるため）。
    /// `set_cell` と違い途中を拒否しないのは、値を保持するだけで、効く tick が一意に決まるため。
    ///
    /// パスがどのインスタンスも指さないなら `UnknownInstance`、
    /// 指したセルがボタンでなければ（セルがない場合も）`NotInteractiveInput`。
    pub fn set_button(&mut self, path: &str, pos: Pos, value: bool) -> Result<(), SimulationError> {
        let found = self
            .canonical_cell(path, pos)?
            .is_some_and(|cell| self.set_button_at(cell, value));
        if found {
            Ok(())
        } else {
            Err(SimulationError::NotInteractiveInput {
                instance: path.to_string(),
                pos,
            })
        }
    }

    /// インスタンスパス `path`（空ならルート）の、定義のローカル座標 `pos` のボタンの状態。ボタンでなければ `None`。
    /// パスがどのインスタンスも指さないなら `UnknownInstance`。
    pub fn button(&self, path: &str, pos: Pos) -> Result<Option<ButtonState<'_>>, SimulationError> {
        Ok(self
            .canonical_cell(path, pos)?
            .and_then(|cell| self.button_at(cell)))
    }

    /// 入力コンポーネント（generator・ボタン・rand_in・clock）の target の展開セル。target でなければ `None`。
    /// 解決した添字は `set_input_override_at` に渡せる。
    /// パスがどのインスタンスも指さないなら `UnknownInstance`。
    pub(crate) fn input_cell(
        &self,
        path: &str,
        pos: Pos,
    ) -> Result<Option<usize>, SimulationError> {
        Ok(self
            .canonical_cell(path, pos)?
            .filter(|&cell| self.flat.kind(cell) == FlatCellKind::External))
    }

    /// 入力コンポーネント（generator・ボタン・rand_in・clock）の出力を `value` に固定する。
    /// `None` で固定を解除し、コンポーネント本来の値に戻す。
    ///
    /// 値は次の tick の開始時（apply_inputs）から効く。tick の途中（is_updating）でも呼べ、そのときも次の tick から効く。
    /// コンポーネント自身の状態は変えない（pulse ボタンは強制中も 1 tick で `false` に戻り、clock は経過時間どおりに
    /// 進む）ので、解除した後の最初の tick から、そのときのコンポーネントの値が出る。
    ///
    /// パスがどのインスタンスも指さないなら `UnknownInstance`、入力コンポーネントの target でなければ `NotInputTarget`。
    pub fn set_input_override(
        &mut self,
        path: &str,
        pos: Pos,
        value: Option<bool>,
    ) -> Result<(), SimulationError> {
        let cell = self
            .input_cell(path, pos)?
            .ok_or_else(|| SimulationError::NotInputTarget {
                instance: path.to_string(),
                pos,
            })?;
        self.set_input_override_at(cell, value);
        Ok(())
    }

    /// `set_input_override` の、解決済みの展開セル（`input_cell`）を指す版。
    pub(crate) fn set_input_override_at(&mut self, cell: usize, value: Option<bool>) {
        self.overrides.set(cell, value);
    }

    /// ボタンの展開セル。ボタンでなければ `None`。解決した添字は `button_at` と `set_button_at` に渡せる。
    /// パスがどのインスタンスも指さないなら `UnknownInstance`。
    pub(crate) fn button_cell(
        &self,
        path: &str,
        pos: Pos,
    ) -> Result<Option<usize>, SimulationError> {
        Ok(self
            .canonical_cell(path, pos)?
            .filter(|&cell| self.buttons.get(cell).is_some()))
    }

    /// `button` の、展開セルを指す版。ボタンでなければ `None`。
    pub(crate) fn button_at(&self, cell: usize) -> Option<ButtonState<'_>> {
        self.buttons.get(cell)
    }

    /// `set_button` の、展開セルを指す版。ボタンでなければ何もせず false を返す。
    pub(crate) fn set_button_at(&mut self, cell: usize, value: bool) -> bool {
        self.buttons.set(cell, value)
    }

    /// ボタンの一覧と現在の値（次の tick で書き込まれる値）。
    /// ルートのボタン、続いて各インスタンスの定義のボタン（パス, 座標の順）。
    pub fn buttons(&self) -> impl Iterator<Item = ButtonState<'_>> {
        self.buttons.iter()
    }

    /// 出力コンポーネント（tester・cell_light・cell_color3_light）の一覧。
    /// ルートの出力、続いて各インスタンスの定義の表示コンポーネント（パス, 座標の順）。
    pub fn output_components(&self) -> impl Iterator<Item = OutputComponentInfo<'_>> {
        self.output_components.iter()
    }

    /// rand_in のシードを設定する。次の tick の開始時（apply_inputs）から効く。
    /// tick の途中（is_updating）でも呼べ、そのときも次の tick から効く（現在の tick の apply_inputs は済んでいるため）。
    /// 完了した tick の値・出力キャッシュは変わらない。
    pub fn set_random_seed(&mut self, seed: u64) {
        self.random.set_seed(seed);
    }

    /// rand_in の現在のシード。既定値は `DEFAULT_RANDOM_SEED`。
    pub fn random_seed(&self) -> u64 {
        self.random.seed()
    }

    /// 経過時間を `delta` だけ進める（飽和する）。tick は進めない。次の tick の開始時（apply_inputs）の clock の値に効く。
    /// tick の途中（is_updating）でも呼べ、そのときも次の tick から効く（現在の tick の apply_inputs は済んでいるため）。
    /// 完了した tick の値・出力キャッシュは変わらない。
    pub fn advance_time(&mut self, delta: Duration) {
        self.elapsed = self.elapsed.saturating_add(delta);
    }

    /// 経過時間（初期値 0）。
    pub fn elapsed_time(&self) -> Duration {
        self.elapsed
    }

    fn apply_inputs(&mut self) {
        for (generator, cell) in &self.generator_cells {
            self.cell_values[*cell] = generator.value_at(self.tick);
        }
        // ボタン・rand_in・clock のセルは generator のセル・互いのセルと重ならない（DuplicateInputTarget）
        self.buttons.apply(&mut self.cell_values);
        self.random.apply(&mut self.cell_values, self.tick);
        self.clocks.apply(&mut self.cell_values, self.elapsed);
        // 強制した値は、コンポーネント本来の値を上書きする
        self.overrides.apply(&mut self.cell_values);
    }

    /// 展開セル `index` の現在の値と前 tick の値を設定する。`pos` はエラー用の、呼び出し側が指定した座標。
    pub(crate) fn set_cell_at(
        &mut self,
        index: usize,
        pos: Pos,
        value: bool,
    ) -> Result<(), SimulationError> {
        // Bug fix (code-review-2026-12-12/05): 以前は tick の途中でも受け付け、
        // replay_tick() が途中まで計算した値から出力を作り直していた。tick 番号は前の tick の
        // まま、どの tick にも存在しない組み合わせのセル値を出力していた。
        // tick の途中の書き込みは、その tick のどこまでに効くかも決まらないため拒否する。
        if self.is_updating() {
            return Err(SimulationError::SetCellWhileUpdating(pos));
        }
        self.cell_values[index] = value;
        self.prev_cell_values[index] = value;

        // 出力キャッシュは次に読まれたときに作り直す（set_cell を続けて呼んでも 1 回で済む）。
        // 更新中でないので prev_cell_values は cell_values と同じ値
        self.last_output.take();

        Ok(())
    }

    fn complete_tick(&mut self) {
        self.prev_cell_values.copy_from_slice(&self.cell_values);
        self.last_output.take();
        self.cell_index = 0;
        self.tick += 1;
    }

    /// 直近に完了した tick の番号。tick を 1 つも完了していなければ `None`。
    /// 更新中も、処理中の tick の 1 つ前を返す。
    fn completed_tick(&self) -> Option<u64> {
        self.tick.checked_sub(1)
    }

    /// 展開セル i の今 tick の値。
    fn compute_cell(&self, i: usize) -> bool {
        match self.flat.kind(i) {
            // 入力コンポーネント対象セルは apply_inputs() で既に値が設定されている
            FlatCellKind::External => self.cell_values[i],
            FlatCellKind::Held => self.prev_cell_values[i],
            // 入力元と同じ等価グループ。入力元は即時ワイヤなので今 tick の値が確定している
            FlatCellKind::Alias => self.cell_values[self.flat.incoming(i)[0].src as usize],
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
}

impl Simulator for SimulatorSimple {
    fn step(&mut self) -> StepResult {
        if self.cell_index == 0 {
            self.apply_inputs();
        }

        // Bug fix: セル数 0 の回路（例: `{"wires":[]}` や Web UI の空キャンバス）は
        // パーサ・Circuit ともに正しい値として受理されるが、以前は下の
        // セルの添字アクセスが index out of bounds で panic していた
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

    /// 更新中に呼び出した場合、`cell_values` が不完全なため正しい結果が得られない。
    /// 更新完了状態（`is_updating() == false`）で呼び出すこと。
    fn verify_testers(&self) -> Vec<TesterResult> {
        let Some(tick) = self.completed_tick() else {
            return Vec::new();
        };
        self.testers
            .verify(self.circuit.outputs(), &self.cell_values, tick)
    }

    /// 不変であるため更新中でも安全。
    fn circuit(&self) -> &Circuit {
        &self.circuit
    }

    /// ルートのセルだけを指定できる。
    ///
    /// モジュールの出力ポートは、定義の出力ポートと同じ展開セルなので、
    /// 定義の中のワイヤからも書き込んだ値が見える（インライン展開と同じ動作）。
    fn set_cell(&mut self, pos: Pos, value: bool) -> Result<(), SimulationError> {
        let index = self
            .flat
            .root_index(pos)
            .ok_or(SimulationError::UnknownCell(pos))?;
        self.set_cell_at(index, pos, value)
    }

    /// キャッシュが空なら、ここで作る。
    ///
    /// 更新中は前回 complete_tick() 時点の値を返す（現 tick の途中経過は反映されない）。
    /// 更新完了状態では直近の tick 完了時の値を返す。
    fn last_output(&self) -> &TickOutput {
        self.last_output.get_or_init(|| {
            self.projector
                .project(&self.prev_cell_values, self.completed_tick())
        })
    }

    /// 更新中に呼び出した場合、不完全な `cell_values` から出力が構築されるため、
    /// 一部のセルが前 tick の値のままになる。
    fn replay_tick(&mut self) {
        if self.is_updating() {
            // 途中まで計算した cell_values から作る（prev_cell_values からは作れないので、すぐ作る）
            let output = self
                .projector
                .project(&self.cell_values, self.completed_tick());
            self.last_output = OnceLock::from(output);
        } else {
            // 更新中でなければ cell_values と prev_cell_values は同じなので、読まれたときに作る
            self.last_output.take();
        }
    }

    /// 次に実行される tick の 0-based 番号でもある（更新中は処理中の tick の番号）。
    fn current_tick(&self) -> u64 {
        self.tick
    }

    /// 更新完了状態では最初のセル（次の tick の先頭）を返す。
    fn current_cell(&self) -> Option<CellAddr> {
        (self.cell_index < self.flat.len()).then(|| self.flat.addr(self.cell_index))
    }

    /// 即時反映したい場合は `replay_tick()` を呼ぶ。更新中でも安全に呼び出せる。
    fn set_output_format(&mut self, output_format: OutputFormat) {
        // 出力キャッシュは、作り直すまで（replay_tick・set_cell・tick の完了）変更前の形式のまま。
        // キャッシュが空のときは、変更前の形式でここで作っておき、この契約を保つ。
        // 直後に replay_tick() を呼ぶと、ここで作った分は捨てられる（変更前の形式の大きさぶんの無駄）
        let _ = self.last_output();
        self.projector =
            OutputProjector::new(self.circuit.cells(), self.flat.root_cells(), &output_format);
    }

    /// `true` の場合、`cell_values` は部分的にしか更新されておらず、
    /// `last_output` は前 tick の値のまま。
    /// `false` の場合、全フィールドが整合した状態にある。
    fn is_updating(&self) -> bool {
        self.cell_index > 0
    }
}
