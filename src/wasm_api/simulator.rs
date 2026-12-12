use wasm_bindgen::prelude::*;

use crate::base::{JsonError, ParseError, SimulationError};
use crate::circuit::{Circuit, Pos};
use crate::parser::json::parse_circuit_json;
use crate::parser::schema::CircuitJson;
use crate::simulation::{SimulatorSimple, Simulator, StepResult};

use super::error::to_js_error;
use super::types::{WasmCellState, WasmStepRunResult, WasmTickResult};

/// JavaScript から利用可能なステートフルシミュレータ。
/// 内部に `SimulatorSimple` を保持するオパーク型。
#[wasm_bindgen]
pub struct WasmSimulator {
    simulator: SimulatorSimple,
}

#[wasm_bindgen]
impl WasmSimulator {
    /// 回路 JSON と同じ形の JS オブジェクト（`CircuitJson`）から SimulatorSimple を構築する。
    ///
    /// tsify の `from_wasm_abi` は変換に失敗するとコードのないエラーを throw するため、
    /// `JsValue` で受け取って自分で変換し、`fromJson` と同じ構造化エラー（コード `json` など）にする。
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "CircuitJson")] input: JsValue,
    ) -> Result<WasmSimulator, JsValue> {
        let json = circuit_json_from_js(input).map_err(|e| to_js_error(e.info()))?;
        Self::from_circuit_json(json).map_err(|e| to_js_error(e.info()))
    }

    /// JSON 文字列から SimulatorSimple を構築する。
    #[wasm_bindgen(js_name = "fromJson")]
    pub fn from_json(circuit_json: &str) -> Result<WasmSimulator, JsValue> {
        let circuit = parse_circuit_json(circuit_json).map_err(|e| to_js_error(e.info()))?;
        Ok(WasmSimulator {
            simulator: SimulatorSimple::new(circuit),
        })
    }

    /// 指定 tick 数を実行し、最終状態を返す。
    /// `ticks` は `u64`（JavaScript `BigInt`）。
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

    /// 現在の tick 番号を返す（JavaScript `BigInt`）。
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

    /// 全セルの状態を返す。
    #[wasm_bindgen(js_name = "getState")]
    pub fn get_state(&self) -> Vec<WasmCellState> {
        self.build_cell_states()
    }

    /// 指定セルの値を取得する。
    #[wasm_bindgen(js_name = "getCell")]
    pub fn get_cell(&self, x: i32, y: i32) -> Option<bool> {
        let pos = Pos::new(x, y);
        self.simulator.last_output().cells.get(&pos).copied()
    }

    /// 指定セルの値を設定する（入力注入用）。
    #[wasm_bindgen(js_name = "setCell")]
    pub fn set_cell(&mut self, x: i32, y: i32, value: bool) -> Result<(), JsValue> {
        let pos = Pos::new(x, y);
        self.simulator
            .set_cell(pos, value)
            .map_err(|e: SimulationError| to_js_error(e.info()))
    }

    // ---- 内部ヘルパー ----

    fn build_cell_states(&self) -> Vec<WasmCellState> {
        let output = self.simulator.last_output();
        self.simulator
            .circuit()
            .sorted_cells()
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
    fn from_circuit_json(json: CircuitJson) -> Result<WasmSimulator, ParseError> {
        let circuit = Circuit::try_from(json)?;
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// 型付きコンストラクタと同じ入力（JS オブジェクトの代わりに serde_json の値）から構築する。
    fn typed(value: serde_json::Value) -> Result<WasmSimulator, ParseError> {
        let json: CircuitJson = serde_json::from_value(value).expect("valid CircuitJson");
        WasmSimulator::from_circuit_json(json)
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
        let mut b = WasmSimulator::from_json(&value.to_string()).unwrap();
        for _ in 0..4 {
            let (ra, rb) = (a.run(1), b.run(1));
            let cells = |r: &WasmTickResult| r.cells.iter().map(|c| (c.x, c.y, c.value)).collect::<Vec<_>>();
            assert_eq!(cells(&ra), cells(&rb));
        }
        assert!(a.simulator.verify_testers().is_empty());
    }

    #[test]
    fn from_json_creates_simulator() {
        let json = r#"{"wires":[{"src":[0,0],"dst":[1,0],"kind":"positive"}]}"#;
        let result = WasmSimulator::from_json(json);
        assert!(result.is_ok());
    }

    #[cfg(target_arch = "wasm32")]
    #[test]
    fn from_json_rejects_invalid_json() {
        let result = WasmSimulator::from_json("not json");
        assert!(result.is_err());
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
        let mut sim = WasmSimulator::from_json(r#"{"wires":[]}"#).unwrap();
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
            Err(ParseError::Circuit(crate::base::CircuitError::SubInputCountMismatch { .. }))
        ));
    }

    #[cfg(target_arch = "wasm32")]
    #[test]
    fn set_cell_fails_for_unknown_cell() {
        let mut sim = make_simple();
        let result = sim.set_cell(99, 99, true);
        assert!(result.is_err());
    }
}
