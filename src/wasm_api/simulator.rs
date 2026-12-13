use wasm_bindgen::prelude::*;

use crate::base::{JsonError, ParseError, SimulationError};
use crate::circuit::{ExpansionLimits, Pos};
use crate::parser::json::{circuit_from_json, parse_circuit_json_with_limits};
use crate::parser::schema::CircuitJson;
use crate::simulation::{Simulator, SimulatorSimple, StepResult};

use super::error::to_js_error;
use super::types::{
    WasmCellState, WasmExpansionLimits, WasmInteractiveInput, WasmOutputComponent,
    WasmStepRunResult, WasmTickResult,
};

/// JavaScript から利用可能なステートフルシミュレータ。
/// 内部に `SimulatorSimple` を保持するオパーク型。
#[wasm_bindgen]
pub struct WasmSimulator {
    simulator: SimulatorSimple,
}

#[wasm_bindgen]
impl WasmSimulator {
    /// 回路 JSON と同じ形の JS オブジェクト（`CircuitJson`）から SimulatorSimple を構築する。
    /// `limits` で展開サイズの上限を引き下げられる（省略時はビルド定数の上限）。
    ///
    /// tsify の `from_wasm_abi` は変換に失敗するとコードのないエラーを throw するため、
    /// `JsValue` で受け取って自分で変換し、`fromJson` と同じ構造化エラー（コード `json` など）にする。
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "CircuitJson")] input: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "WasmExpansionLimits")] limits: Option<
            JsValue,
        >,
    ) -> Result<WasmSimulator, JsValue> {
        let build = || {
            let limits = limits_from_js(limits)?;
            let json = circuit_json_from_js(input)?;
            Self::from_circuit_json(json, &limits)
        };
        build().map_err(|e| to_js_error(e.info()))
    }

    /// JSON 文字列から SimulatorSimple を構築する。
    /// `limits` で展開サイズの上限を引き下げられる（省略時はビルド定数の上限）。
    #[wasm_bindgen(js_name = "fromJson")]
    pub fn from_json(
        circuit_json: &str,
        #[wasm_bindgen(unchecked_optional_param_type = "WasmExpansionLimits")] limits: Option<
            JsValue,
        >,
    ) -> Result<WasmSimulator, JsValue> {
        let build = || {
            let limits = limits_from_js(limits)?;
            Self::from_json_str(circuit_json, &limits)
        };
        build().map_err(|e| to_js_error(e.info()))
    }

    /// 指定 tick 数を実行し、最終状態を返す。
    /// `ticks` は `u64`（JavaScript `BigInt`）。
    /// tick の途中（`isUpdating`）で呼ぶと、最初の 1 tick は残りのセルだけを処理して完了させる。
    pub fn run(&mut self, ticks: u64) -> WasmTickResult {
        self.simulator.run(ticks);
        self.build_tick_result()
    }

    /// 最大 max_steps セル分だけ処理を進める。1 ステップはサブ回路を展開した後のセル 1 個
    /// （モジュールの内部セルも 1 個ずつ数える）なので、1 回の呼び出しのコストは max_steps に比例する。
    /// tick が完了すれば `completed: true` を返す。
    /// 完了しなければ `completed: false` を返し、JS 側で
    /// `setTimeout` 後に再呼び出しすることで UI フリーズを防ぐ。
    /// セル数 0 の回路では 1 ステップで tick が完了する（`steps_executed: 1`）。
    #[wasm_bindgen(js_name = "runSteps")]
    pub fn run_steps(&mut self, max_steps: u32) -> WasmStepRunResult {
        let mut steps_executed = 0u32;
        let mut ticks_completed = 0u32;
        for _ in 0..max_steps {
            let result = self.simulator.step();
            steps_executed += 1;
            if result == StepResult::TickComplete {
                ticks_completed += 1;
                break; // tick 完了で抜けることで、呼び出し側が状態を確認する機会を提供
            }
        }
        WasmStepRunResult {
            steps_executed,
            ticks_completed,
            completed: ticks_completed > 0,
        }
    }

    /// 完了した tick 数を返す（JavaScript `BigInt`。tick 番号ではない）。
    /// 次に実行する tick の番号でもある。初期状態は 0。
    #[wasm_bindgen(js_name = "currentTick", getter)]
    pub fn current_tick(&self) -> u64 {
        // Bug fix: 以前は u32 を返し、内部の u64 を `as u32` で黙って切り捨てていたため、
        // 2^32 tick 以降に誤った値を返していた。
        // tick は u64 のまま JS の BigInt として返す（docs-ai/done-task/wasm-tick-u64）。
        self.simulator.current_tick()
    }

    /// tick 内の更新処理中かどうかを返す。
    /// `true` の場合、内部状態は不完全であり `getState()` / `getCell()` は
    /// 前 tick の値を返す可能性がある。
    #[wasm_bindgen(js_name = "isUpdating", getter)]
    pub fn is_updating(&self) -> bool {
        self.simulator.is_updating()
    }

    /// 全セルの状態を返す。毎フレーム取得する用途では `getValues()` を使う
    /// （セルの数だけ JS オブジェクトを作らずに済む）。
    #[wasm_bindgen(js_name = "getState")]
    pub fn get_state(&self) -> Vec<WasmCellState> {
        self.build_cell_states()
    }

    /// ルート回路のセルの座標を `[x0, y0, x1, y1, ...]` で返す（`Int32Array`）。
    /// 順序は処理順（座標の辞書順）で、`getValues()` と同じ。回路は不変なので、構築後に 1 回取得すればよい。
    /// サブ回路の内部セルは含まない。
    #[wasm_bindgen(js_name = "getCellPositions")]
    pub fn get_cell_positions(&self) -> Vec<i32> {
        self.simulator
            .circuit()
            .cells()
            .iter()
            .flat_map(|pos| [pos.x, pos.y])
            .collect()
    }

    /// `getCellPositions()` と同じ順のセルの値を 0 / 1 で返す（`Uint8Array`）。
    /// `getState()` と同じく、直近に完了した tick の値を返す。
    #[wasm_bindgen(js_name = "getValues")]
    pub fn get_values(&self) -> Vec<u8> {
        let cells = &self.simulator.last_output().cells;
        self.simulator
            .circuit()
            .cells()
            .iter()
            .map(|pos| u8::from(cells.get(pos).copied().unwrap_or(false)))
            .collect()
    }

    /// 指定セルの値を取得する。
    #[wasm_bindgen(js_name = "getCell")]
    pub fn get_cell(&self, x: i32, y: i32) -> Option<bool> {
        let pos = Pos::new(x, y);
        self.simulator.last_output().cells.get(&pos).copied()
    }

    /// インスタンスパス（モジュール名を `/` でつないだもの。例: `"adder0/ha1"`。空文字列はルート）が
    /// 指すインスタンスの、定義のローカル座標 (x, y) のセルの値を返す。セルがなければ `undefined`。
    /// 値は直近に完了した tick のもの。パスがどのインスタンスも指さないなら `unknown-instance` を throw する。
    #[wasm_bindgen(js_name = "getInstanceCell")]
    pub fn get_instance_cell(&self, path: &str, x: i32, y: i32) -> Result<Option<bool>, JsValue> {
        self.simulator
            .instance_cell(path, Pos::new(x, y))
            .map_err(|e| to_js_error(e.info()))
    }

    /// 指定セルの値を設定する（入力注入用）。
    /// 存在しないセルなら `unknown-cell`、tick の途中（`isUpdating`）なら
    /// `set-cell-while-updating` のエラーを throw する。
    #[wasm_bindgen(js_name = "setCell")]
    pub fn set_cell(&mut self, x: i32, y: i32, value: bool) -> Result<(), JsValue> {
        self.try_set_cell(x, y, value)
            .map_err(|e| to_js_error(e.info()))
    }

    /// インスタンスパス `path`（空文字列はルート）の、定義のローカル座標 (x, y) のボタンの値を設定する。
    /// 値は次の tick の開始時に対象セルへ書き込まれる（tick の途中でも呼べ、次の tick から効く）。
    /// パスがどのインスタンスも指さないなら `unknown-instance`、ボタンでないなら
    /// `not-interactive-input` を throw する。
    #[wasm_bindgen(js_name = "setInteractiveInput")]
    pub fn set_interactive_input(
        &mut self,
        path: &str,
        x: i32,
        y: i32,
        value: bool,
    ) -> Result<(), JsValue> {
        self.simulator
            .set_button(path, Pos::new(x, y), value)
            .map_err(|e| to_js_error(e.info()))
    }

    /// ボタンの一覧と現在の値（次の tick で書き込まれる値）を返す。
    /// ルートのボタン、続いて各インスタンスの定義のボタン。
    #[wasm_bindgen(js_name = "getInteractiveInputs")]
    pub fn get_interactive_inputs(&self) -> Vec<WasmInteractiveInput> {
        self.simulator
            .buttons()
            .map(|b| WasmInteractiveInput {
                instance: b.instance.to_string(),
                x: b.target.x,
                y: b.target.y,
                kind: b.kind.into(),
                value: b.value,
            })
            .collect()
    }

    /// 出力コンポーネント（tester・ライト）の一覧を返す。
    /// ルートの出力、続いて各インスタンスの定義のライト。
    #[wasm_bindgen(js_name = "getOutputComponents")]
    pub fn get_output_components(&self) -> Vec<WasmOutputComponent> {
        self.simulator
            .output_components()
            .map(|c| WasmOutputComponent {
                instance: c.instance.to_string(),
                x: c.target.x,
                y: c.target.y,
                kind: c.kind.into(),
            })
            .collect()
    }

    // ---- 内部ヘルパー ----

    fn build_cell_states(&self) -> Vec<WasmCellState> {
        let output = self.simulator.last_output();
        self.simulator
            .circuit()
            .cells()
            .iter()
            .filter_map(|pos| {
                output.cells.get(pos).map(|&value| WasmCellState {
                    x: pos.x,
                    y: pos.y,
                    value,
                })
            })
            .collect()
    }

    fn build_tick_result(&self) -> WasmTickResult {
        WasmTickResult {
            tick: self.simulator.current_tick(),
            cells: self.build_cell_states(),
        }
    }
}

impl WasmSimulator {
    /// 回路 JSON モデルからシミュレータを構築する（型付きコンストラクタの本体）。
    fn from_circuit_json(
        json: CircuitJson,
        limits: &ExpansionLimits,
    ) -> Result<WasmSimulator, ParseError> {
        let circuit = circuit_from_json(json, limits)?;
        Ok(WasmSimulator {
            simulator: SimulatorSimple::new(circuit),
        })
    }

    /// セルの値を設定する（`setCell` の本体）。`JsValue` を作らないので native のテストから呼べる。
    fn try_set_cell(&mut self, x: i32, y: i32, value: bool) -> Result<(), SimulationError> {
        self.simulator.set_cell(Pos::new(x, y), value)
    }

    /// JSON 文字列からシミュレータを構築する（`fromJson` の本体）。
    fn from_json_str(text: &str, limits: &ExpansionLimits) -> Result<WasmSimulator, ParseError> {
        let circuit = parse_circuit_json_with_limits(text, limits)?;
        Ok(WasmSimulator {
            simulator: SimulatorSimple::new(circuit),
        })
    }
}

/// JS の値を回路 JSON モデルに変換する。失敗はコード `json`（行・列番号なし）のエラーにする。
fn circuit_json_from_js(input: JsValue) -> Result<CircuitJson, ParseError> {
    serde_wasm_bindgen::from_value(input)
        .map_err(|e| ParseError::Json(JsonError::Value(e.to_string())))
}

/// `limits` 引数を上限に変換する。省略（`undefined` / `null`）ならビルド定数の上限。
/// 失敗はコード `json`（行・列番号なし）のエラーにする。
fn limits_from_js(limits: Option<JsValue>) -> Result<ExpansionLimits, ParseError> {
    match limits {
        Some(value) if !value.is_undefined() && !value.is_null() => {
            serde_wasm_bindgen::from_value::<WasmExpansionLimits>(value)
                .map(ExpansionLimits::from)
                .map_err(|e| ParseError::Json(JsonError::Value(e.to_string())))
        }
        _ => Ok(ExpansionLimits::DEFAULT),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// 型付きコンストラクタと同じ入力（JS オブジェクトの代わりに serde_json の値）から構築する。
    fn typed(value: serde_json::Value) -> Result<WasmSimulator, ParseError> {
        let json: CircuitJson = serde_json::from_value(value).expect("valid CircuitJson");
        WasmSimulator::from_circuit_json(json, &ExpansionLimits::DEFAULT)
    }

    fn simple_circuit() -> serde_json::Value {
        json!({ "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "positive" }] })
    }

    fn inverter_module_circuit() -> serde_json::Value {
        json!({
            "wires": [],
            "modules": [{ "def": "inverter", "in": [[2, 0]], "out": [[3, 0]] }],
            "defs": {
                "inverter": {
                    "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
                    "in": [[0, 0]],
                    "out": [[1, 0]]
                }
            }
        })
    }

    fn make_simple() -> WasmSimulator {
        typed(simple_circuit()).unwrap()
    }

    /// getInstanceCell: 名前を付けたモジュールの内部セルを、インスタンスパスで読む。
    /// （エラーの throw は JsValue を作るため、wasm32 以外では確かめない）
    #[test]
    fn get_instance_cell_reads_inner_cell_of_named_module() {
        let mut sim = typed(json!({
            "wires": [],
            "modules": [{ "name": "n", "def": "inverter", "in": [[2, 0]], "out": [[4, 0]] }],
            "defs": {
                "inverter": {
                    "wires": [
                        { "src": [0, 0], "dst": [1, 0], "kind": "negative" },
                        { "src": [1, 0], "dst": [2, 0], "kind": "positive" }
                    ],
                    "in": [[0, 0]],
                    "out": [[2, 0]]
                }
            }
        }))
        .unwrap();
        assert_eq!(sim.get_instance_cell("n", 1, 0).ok(), Some(Some(false)));

        sim.run(1);
        assert_eq!(sim.get_instance_cell("n", 1, 0).ok(), Some(Some(true)));
        assert_eq!(sim.get_instance_cell("n", 9, 9).ok(), Some(None));
        assert_eq!(sim.get_cell(4, 0), Some(true));
    }

    /// 03-wasm-build-broken: 型付き入力の generator が target に反映されることを確認する。
    /// 型付き入力は回路 JSON と同じ DTO になり、components で generator を渡す。
    #[test]
    fn typed_generator_drives_target_cell() {
        let mut sim = typed(json!({
            "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "positive" }],
            "components": [{ "type": "generator", "target": [0, 0], "pattern": "110", "loop": true }]
        }))
        .unwrap();
        let mut observed = Vec::new();
        for _ in 0..6 {
            sim.run(1);
            observed.push(sim.get_cell(0, 0).unwrap());
        }
        assert_eq!(observed, vec![true, true, false, true, true, false]);
    }

    /// 型付き入力と fromJson は、同じ回路から同じ結果になる（同じ DTO・同じ変換）。
    #[test]
    fn typed_input_and_from_json_give_same_result() {
        let value = json!({
            "wires": [{ "src": [0, 0], "dst": [2, 0], "kind": "positive" }],
            "components": [
                { "type": "generator", "target": [0, 0], "pattern": "0110" },
                { "type": "tester", "target": [3, 0], "expected": "1001" }
            ],
            "modules": [{ "def": "inverter", "in": [[2, 0]], "out": [[3, 0]] }],
            "defs": {
                "inverter": {
                    "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
                    "in": [[0, 0]],
                    "out": [[1, 0]]
                }
            }
        });
        let mut a = typed(value.clone()).unwrap();
        let mut b = WasmSimulator::from_json(&value.to_string(), None).unwrap();
        for _ in 0..4 {
            let (ra, rb) = (a.run(1), b.run(1));
            let cells = |r: &WasmTickResult| {
                r.cells
                    .iter()
                    .map(|c| (c.x, c.y, c.value))
                    .collect::<Vec<_>>()
            };
            assert_eq!(cells(&ra), cells(&rb));
        }
        assert!(a.simulator.verify_testers().is_empty());
    }

    #[test]
    fn from_json_creates_simulator() {
        let json = r#"{"wires":[{"src":[0,0],"dst":[1,0],"kind":"positive"}]}"#;
        let result = WasmSimulator::from_json(json, None);
        assert!(result.is_ok());
    }

    // 以前は `#[cfg(target_arch = "wasm32")] #[test]` で、native では除外され wasm32 でも
    // 実行されていなかった（libtest は wasm32-unknown-unknown で動かない）。
    // エラーの throw は JsValue を作るため native では呼べないので、`fromJson` の本体
    // （`from_json_str`）が返すエラーを native で確かめる。
    #[test]
    fn from_json_rejects_invalid_json() {
        let err = WasmSimulator::from_json_str("not json", &ExpansionLimits::DEFAULT)
            .err()
            .expect("invalid JSON must be rejected");
        assert!(
            matches!(err, ParseError::Json(_)),
            "unexpected error: {err:?}"
        );
        assert_eq!(err.info().code, "json");
    }

    #[test]
    fn run_returns_tick_result() {
        let mut sim = make_simple();
        let result = sim.run(3);
        assert_eq!(result.tick, 3);
        assert!(!result.cells.is_empty());
    }

    #[test]
    fn run_steps_completes_a_tick() {
        let mut sim = make_simple();
        // 十分なステップ数を与えれば 1 tick が完了する
        let result = sim.run_steps(1000);
        assert!(result.completed);
        assert_eq!(result.ticks_completed, 1);
        assert!(result.steps_executed > 0);
    }

    #[test]
    fn run_steps_with_zero_max_returns_no_progress() {
        let mut sim = make_simple();
        let result = sim.run_steps(0);
        assert!(!result.completed);
        assert_eq!(result.steps_executed, 0);
        assert_eq!(result.ticks_completed, 0);
    }

    /// 1 ステップは展開後のセル 1 個で、モジュールの内部セルも数える。
    #[test]
    fn run_steps_counts_expanded_cells() {
        let mut sim = typed(json!({
            "wires": [],
            "modules": [{ "def": "inv2", "in": [[0, 0]], "out": [[1, 0]] }],
            "defs": {
                "inv2": {
                    "wires": [
                        { "src": [0, 0], "dst": [1, 0], "kind": "negative" },
                        { "src": [1, 0], "dst": [2, 0], "kind": "negative" }
                    ],
                    "in": [[0, 0]],
                    "out": [[2, 0]]
                }
            }
        }))
        .unwrap();
        // ルート 2 セル + 内部 1 セル
        let result = sim.run_steps(1000);
        assert_eq!(result.steps_executed, 3);
        assert!(result.completed);
    }

    /// 01-empty-circuit-step-panic: 空キャンバス相当の回路で runSteps が panic（WASM ではトラップ）していた。
    #[test]
    fn empty_circuit_from_json_runs_steps() {
        let mut sim = WasmSimulator::from_json(r#"{"wires":[]}"#, None).unwrap();
        let result = sim.run_steps(10);
        assert!(result.completed);
        assert_eq!(result.steps_executed, 1);
        assert_eq!(result.ticks_completed, 1);
        assert_eq!(sim.current_tick(), 1);
        assert!(!sim.is_updating());
        assert_eq!(sim.run(2).tick, 3);
    }

    #[test]
    fn current_tick_increments_after_run() {
        let mut sim = make_simple();
        assert_eq!(sim.current_tick(), 0);
        sim.run(2);
        assert_eq!(sim.current_tick(), 2);
    }

    #[test]
    fn current_tick_returns_u64_matching_tick_result() {
        // 回帰テスト: current_tick は以前 `as u32` で切り捨てていた。
        // 戻り値を u64 で受けることで、型が u32 に戻るとコンパイルエラーになる。
        let mut sim = make_simple();
        let result = sim.run(3);
        let tick: u64 = sim.current_tick();
        assert_eq!(tick, 3);
        assert_eq!(tick, result.tick);
        assert_eq!(tick, sim.build_tick_result().tick);
    }

    #[test]
    fn get_state_returns_all_cells() {
        let sim = make_simple();
        let state = sim.get_state();
        // ワイヤの src/dst から 2 セル
        assert_eq!(state.len(), 2);
    }

    #[test]
    fn get_cell_returns_value() {
        let sim = make_simple();
        assert_eq!(sim.get_cell(0, 0), Some(false));
        assert_eq!(sim.get_cell(1, 0), Some(false));
    }

    #[test]
    fn get_cell_returns_none_for_unknown() {
        let sim = make_simple();
        assert_eq!(sim.get_cell(99, 99), None);
    }

    #[test]
    fn set_cell_updates_value() {
        let mut sim = make_simple();
        sim.set_cell(0, 0, true).unwrap();
        assert_eq!(sim.get_cell(0, 0), Some(true));
    }

    #[test]
    fn run_with_sub_module_reflects_output_cell() {
        let mut sim = typed(inverter_module_circuit()).unwrap();
        sim.set_cell(2, 0, false).unwrap();
        sim.run(1);
        assert_eq!(sim.get_cell(3, 0), Some(true));
    }

    #[test]
    fn typed_input_rejects_unknown_definition() {
        let result = typed(json!({
            "wires": [],
            "modules": [{ "def": "missing_def", "in": [[0, 0]], "out": [[1, 0]] }]
        }));
        assert!(matches!(result, Err(ParseError::SubCircuitNotFound(_))));
    }

    #[test]
    fn typed_input_rejects_port_count_mismatch() {
        let mut value = inverter_module_circuit();
        value["modules"][0]["in"] = json!([[2, 0], [2, 1]]);
        let result = typed(value);
        assert!(matches!(
            result,
            Err(ParseError::Circuit(
                crate::base::CircuitError::SubInputCountMismatch { .. }
            ))
        ));
    }

    // from_json_rejects_invalid_json と同じ理由で、`setCell` の本体（`try_set_cell`）を native で確かめる。
    #[test]
    fn set_cell_fails_for_unknown_cell() {
        let mut sim = make_simple();
        let err = sim.try_set_cell(99, 99, true).unwrap_err();
        assert!(
            matches!(err, SimulationError::UnknownCell(pos) if pos == Pos::new(99, 99)),
            "unexpected error: {err:?}"
        );
        assert_eq!(err.info().code, "unknown-cell");
    }

    #[test]
    fn cell_positions_and_values_follow_cells_order() {
        let mut sim = typed(json!({
            "wires": [
                { "src": [1, -1], "dst": [0, 2], "kind": "negative" },
                { "src": [0, 2], "dst": [3, 0], "kind": "negative" }
            ]
        }))
        .unwrap();
        // cells() の順（辞書順）: (0,2), (1,-1), (3,0)
        assert_eq!(sim.get_cell_positions(), vec![0, 2, 1, -1, 3, 0]);
        assert_eq!(sim.get_values(), vec![0, 0, 0]);

        sim.run(1);
        let from_state: Vec<u8> = sim.get_state().iter().map(|c| u8::from(c.value)).collect();
        assert_eq!(sim.get_values(), from_state);
        assert_eq!(sim.get_values(), vec![1, 0, 0]);
    }

    /// 内部セルは含まず、ルートのセルだけを返す。
    #[test]
    fn cell_positions_exclude_module_internal_cells() {
        let sim = typed(inverter_module_circuit()).unwrap();
        assert_eq!(sim.get_cell_positions(), vec![2, 0, 3, 0]);
    }

    #[test]
    fn lowered_limits_reject_circuit_accepted_by_default() {
        let value = inverter_module_circuit();
        assert!(typed(value.clone()).is_ok());

        let limits = ExpansionLimits::from(WasmExpansionLimits {
            cells: Some(1),
            ..Default::default()
        });
        let json: CircuitJson = serde_json::from_value(value.clone()).unwrap();
        let err = WasmSimulator::from_circuit_json(json, &limits)
            .err()
            .expect("must reject");
        assert_eq!(err.info().code, "expansion-limit-exceeded");

        let err = WasmSimulator::from_json_str(&value.to_string(), &limits)
            .err()
            .expect("must reject");
        assert_eq!(err.info().code, "expansion-limit-exceeded");

        // 定義の深さ 1 は、深さの上限 0 で拒否される（sub_circuit_path は定義名）
        let limits = ExpansionLimits::from(WasmExpansionLimits {
            depth: Some(0),
            ..Default::default()
        });
        let err = WasmSimulator::from_json_str(&value.to_string(), &limits)
            .err()
            .expect("must reject");
        let info = err.info();
        assert_eq!(info.code, "nesting-depth-limit-exceeded");
        assert_eq!(info.sub_circuit_path, vec!["inverter".to_string()]);
    }

    /// 上限は引き下げだけができる。DEFAULT を超える値は DEFAULT に切り詰める。
    #[test]
    fn limits_above_default_are_clamped_to_default() {
        let limits = ExpansionLimits::from(WasmExpansionLimits {
            cells: Some(u64::MAX),
            wires: Some(u64::MAX),
            instances: Some(u64::MAX),
            depth: Some(u32::MAX),
        });
        assert_eq!(limits, ExpansionLimits::DEFAULT);
        assert_eq!(
            ExpansionLimits::from(WasmExpansionLimits::default()),
            ExpansionLimits::DEFAULT
        );
    }

    /// ボタン・ライトを含む回路（ルートと、定義の中をインスタンスごと）のメタデータと、ボタンの操作。
    /// （エラーの throw は JsValue を作るため、wasm32 以外では確かめない）
    #[test]
    fn interactive_inputs_and_output_components_are_listed_and_operable() {
        use super::super::types::{WasmButtonKind, WasmOutputKind};

        let mut sim = typed(json!({
            "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "positive" }],
            "components": [
                { "type": "toggle_btn", "target": [0, 0] },
                { "type": "cell_light", "target": [1, 0] },
                { "type": "tester", "target": [1, 0], "expected": "x" }
            ],
            "modules": [{ "name": "p", "def": "panel", "in": [[0, 2]], "out": [[1, 2]] }],
            "defs": {
                "panel": {
                    "wires": [{ "src": [1, 0], "dst": [2, 0], "kind": "positive" }],
                    "in": [[0, 0]],
                    "out": [[2, 0]],
                    "components": [
                        { "type": "pulse_btn", "target": [1, 0] },
                        { "type": "cell_light", "target": [2, 0] }
                    ]
                }
            }
        }))
        .unwrap();

        let inputs: Vec<_> = sim
            .get_interactive_inputs()
            .into_iter()
            .map(|i| (i.instance, i.x, i.y, i.kind, i.value))
            .collect();
        assert_eq!(
            inputs,
            vec![
                (String::new(), 0, 0, WasmButtonKind::ToggleBtn, false),
                ("p".to_string(), 1, 0, WasmButtonKind::PulseBtn, false),
            ]
        );
        let outputs: Vec<_> = sim
            .get_output_components()
            .into_iter()
            .map(|o| (o.instance, o.x, o.y, o.kind))
            .collect();
        assert_eq!(
            outputs,
            vec![
                (String::new(), 1, 0, WasmOutputKind::CellLight),
                (String::new(), 1, 0, WasmOutputKind::Tester),
                ("p".to_string(), 2, 0, WasmOutputKind::CellLight),
            ]
        );

        assert!(sim.set_interactive_input("", 0, 0, true).is_ok());
        assert!(sim.set_interactive_input("p", 1, 0, true).is_ok());
        assert!(sim.get_interactive_inputs()[0].value);
        sim.run(1);
        assert_eq!(sim.get_cell(1, 0), Some(true));
        assert_eq!(sim.get_cell(1, 2), Some(true));
        // pulse は 1 tick だけ
        assert!(!sim.get_interactive_inputs()[1].value);
        sim.run(1);
        assert_eq!(sim.get_cell(1, 0), Some(true));
        assert_eq!(sim.get_cell(1, 2), Some(false));
    }
}
