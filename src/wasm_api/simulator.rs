use wasm_bindgen::prelude::*;

use crate::base::{JsonError, ParseError};
use crate::circuit::{
    ConsoleComponentKind, ConsoleLayout, ExpansionLimits, LightReferrer, Pos, UiComponentLookup,
};
use crate::parser::json::{circuit_from_json, parse_circuit_json_with_limits};
use crate::parser::schema::CircuitJson;
use crate::simulation::clock::duration_from_millis;
use crate::simulation::{Simulator, SimulatorSimple, StepResult};

use super::coord::pos_from_js;
use super::error::to_js_error;
use super::number::steps_from_js;
use super::types::{
    WasmCellState, WasmConsole, WasmConsoleComponent, WasmConsoleLightRef, WasmConsoleRegion,
    WasmExpansionLimits, WasmInteractiveInput, WasmOutputComponent, WasmStepRunResult,
    WasmTickResult,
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
            Self::from_circuit_json(from_js(input)?, &limits)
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
        WasmTickResult {
            tick: self.simulator.current_tick(),
            cells: self.get_state(),
        }
    }

    /// 最大 max_steps セル分だけ処理を進める。1 ステップはサブ回路を展開した後のセル 1 個
    /// （モジュールの内部セルも 1 個ずつ数える）なので、1 回の呼び出しのコストは max_steps に比例する。
    /// tick が完了すれば `completed: true` を返す。
    /// 完了しなければ `completed: false` を返し、JS 側で
    /// `setTimeout` 後に再呼び出しすることで UI フリーズを防ぐ。
    /// セル数 0 の回路では 1 ステップで tick が完了する（`steps_executed: 1`）。
    /// `max_steps` が 0〜2^32−1 の整数でなければ `invalid-max-steps` のエラーを throw する。
    #[wasm_bindgen(js_name = "runSteps")]
    pub fn run_steps(&mut self, max_steps: f64) -> Result<WasmStepRunResult, JsValue> {
        let max_steps = steps_from_js(max_steps).map_err(|e| to_js_error(e.info()))?;
        let mut steps_executed = 0u32;
        let mut ticks_completed = 0u32;
        for _ in 0..max_steps {
            let result = self.simulator.step();
            steps_executed += 1;
            if result == StepResult::TickComplete {
                ticks_completed += 1;
                break;
            }
        }
        Ok(WasmStepRunResult {
            steps_executed,
            ticks_completed,
            completed: ticks_completed > 0,
        })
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

    /// 指定セルの値を取得する。セルがなければ `undefined`（整数でない・i32 の範囲外の座標も同じ）。
    #[wasm_bindgen(js_name = "getCell")]
    pub fn get_cell(&self, x: f64, y: f64) -> Option<bool> {
        let pos = pos_from_js(x, y).ok()?;
        self.simulator.last_output().cells.get(&pos).copied()
    }

    /// インスタンスパス（モジュール名を `/` でつないだもの。例: `"adder0/ha1"`。空文字列はルート）が
    /// 指すインスタンスの、定義のローカル座標 (x, y) のセルの値を返す。セルがなければ `undefined`
    /// （整数でない・i32 の範囲外の座標も同じ）。
    /// 値は直近に完了した tick のもの。パスがどのインスタンスも指さないなら `unknown-instance` を throw する。
    #[wasm_bindgen(js_name = "getInstanceCell")]
    pub fn get_instance_cell(&self, path: &str, x: f64, y: f64) -> Result<Option<bool>, JsValue> {
        let pos = pos_from_js(x, y).ok();
        // 座標が不正でもパスの誤りは unknown-instance にするため、パスは必ず引く
        self.simulator
            .instance_cell(path, pos.unwrap_or(Pos::new(0, 0)))
            .map(|value| pos.and(value))
            .map_err(|e| to_js_error(e.info()))
    }

    /// 指定セルの値を設定する（入力注入用）。
    /// 座標が整数でないか i32 の範囲外なら `invalid-coordinate`、存在しないセルなら `unknown-cell`、
    /// tick の途中（`isUpdating`）なら `set-cell-while-updating` のエラーを throw する。
    #[wasm_bindgen(js_name = "setCell")]
    pub fn set_cell(&mut self, x: f64, y: f64, value: bool) -> Result<(), JsValue> {
        pos_from_js(x, y)
            .and_then(|pos| self.simulator.set_cell(pos, value))
            .map_err(|e| to_js_error(e.info()))
    }

    /// インスタンスパス `path`（空文字列はルート）の、定義のローカル座標 (x, y) のボタンの値を設定する。
    /// 値は次の tick の開始時に対象セルへ書き込まれる（tick の途中でも呼べ、次の tick から効く）。
    /// 座標が整数でないか i32 の範囲外なら `invalid-coordinate`、パスがどのインスタンスも指さないなら
    /// `unknown-instance`、ボタンでないなら `not-interactive-input` を throw する。
    #[wasm_bindgen(js_name = "setInteractiveInput")]
    pub fn set_interactive_input(
        &mut self,
        path: &str,
        x: f64,
        y: f64,
        value: bool,
    ) -> Result<(), JsValue> {
        pos_from_js(x, y)
            .and_then(|pos| self.simulator.set_button(path, pos, value))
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

    /// 出力コンポーネント（tester・cell_light・cell_color3_light）の一覧を返す。
    /// ルートの出力、続いて各インスタンスの定義の表示コンポーネント（パス, 座標の順）。
    /// cell_color3_light の座標は左上（R 端子）。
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

    /// 回路のコンソール（GUI 向けの操作画面）の配置を、回路 JSON の `consoles` の順で返す。
    /// コンソールがなければ空の配列。回路は不変なので、構築後に 1 回取得すればよい。
    /// button・light の `kind` は参照先の種類。
    #[wasm_bindgen(js_name = "getConsoles")]
    pub fn get_consoles(&self) -> Vec<WasmConsole> {
        let circuit = self.simulator.circuit();
        // 種類は参照の検証と同じ UiComponentLookup で引く（構築時に同じ関数で成功しているので失敗しない）。
        // シミュレータの buttons() と突き合わせると、パスの解釈の違い（例: "/a"）で見つからず panic しうる。
        // インスタンスの表は全コンソールで共有する
        let mut lookup = UiComponentLookup::new(circuit);
        circuit
            .consoles()
            .iter()
            .map(|console| to_wasm_console(console, &mut lookup))
            .collect()
    }

    /// rand_in のシードを設定する（JavaScript `BigInt`）。次の tick の開始時から効く
    /// （tick の途中でも呼べ、次の tick から効く）。既定値は 0。
    #[wasm_bindgen(js_name = "setRandomSeed")]
    pub fn set_random_seed(&mut self, seed: u64) {
        self.simulator.set_random_seed(seed);
    }

    /// rand_in の現在のシードを返す（JavaScript `BigInt`。0〜2^64−1）。
    #[wasm_bindgen(js_name = "getRandomSeed")]
    pub fn get_random_seed(&self) -> u64 {
        self.simulator.random_seed()
    }

    /// 経過時間を `ms` ミリ秒進める。tick は進めない。次の tick の開始時から clock に効く
    /// （tick の途中でも呼べ、次の tick から効く）。負・NaN・無限大・大きすぎる値は例外（`invalid-time-advance`）。
    #[wasm_bindgen(js_name = "advanceTime")]
    pub fn advance_time(&mut self, ms: f64) -> Result<(), JsValue> {
        let delta = duration_from_millis(ms).map_err(|e| to_js_error(e.info()))?;
        self.simulator.advance_time(delta);
        Ok(())
    }

    /// 経過時間（ミリ秒）。初期値は 0。
    #[wasm_bindgen(js_name = "elapsedTime", getter)]
    pub fn elapsed_time(&self) -> f64 {
        // as_secs_f64() * 1000.0 だと 33.3ms が 33.300000000000004 になるので、ナノ秒から割る
        self.simulator.elapsed_time().as_nanos() as f64 / 1e6
    }
}

impl WasmSimulator {
    /// 型付きコンストラクタの本体。
    fn from_circuit_json(
        json: CircuitJson,
        limits: &ExpansionLimits,
    ) -> Result<WasmSimulator, ParseError> {
        let circuit = circuit_from_json(json, limits)?;
        Ok(WasmSimulator {
            simulator: SimulatorSimple::new(circuit),
        })
    }

    /// `fromJson` の本体。
    fn from_json_str(text: &str, limits: &ExpansionLimits) -> Result<WasmSimulator, ParseError> {
        let circuit = parse_circuit_json_with_limits(text, limits)?;
        Ok(WasmSimulator {
            simulator: SimulatorSimple::new(circuit),
        })
    }
}

/// JS の値を変換する。失敗はコード `json`（行・列番号なし）のエラーにする。
fn from_js<T: serde::de::DeserializeOwned>(value: JsValue) -> Result<T, ParseError> {
    serde_wasm_bindgen::from_value(value)
        .map_err(|e| ParseError::Json(JsonError::Value(e.to_string())))
}

/// `limits` 引数を上限に変換する。省略（`undefined` / `null`）ならビルド定数の上限。
fn limits_from_js(limits: Option<JsValue>) -> Result<ExpansionLimits, ParseError> {
    match limits {
        Some(value) if !value.is_undefined() && !value.is_null() => {
            from_js::<WasmExpansionLimits>(value).map(ExpansionLimits::from)
        }
        _ => Ok(ExpansionLimits::DEFAULT),
    }
}

/// コンソール 1 つを `WasmConsole` にする（参照先の種類を lookup で解決する）。
fn to_wasm_console(console: &ConsoleLayout, lookup: &mut UiComponentLookup) -> WasmConsole {
    let name = console.name();
    let components = console
        .components()
        .iter()
        .enumerate()
        .map(|(index, component)| {
            let pos = [component.rect.x, component.rect.y];
            let size = [component.rect.size.width, component.rect.size.height];
            let label = component.label.clone();
            match &component.kind {
                ConsoleComponentKind::Button { button, light } => WasmConsoleComponent::Button {
                    pos,
                    size,
                    label,
                    instance: button.instance.clone(),
                    target: [button.target.x, button.target.y],
                    kind: lookup
                        .button_kind(name, index, button)
                        .expect("console refs are validated when the circuit is built")
                        .into(),
                    light: light.as_ref().map(|light| WasmConsoleLightRef {
                        instance: light.instance.clone(),
                        target: [light.target.x, light.target.y],
                        kind: lookup
                            .light_kind(name, index, LightReferrer::Button, light)
                            .expect("console refs are validated when the circuit is built")
                            .into(),
                    }),
                },
                ConsoleComponentKind::Light { light, shape } => WasmConsoleComponent::Light {
                    pos,
                    size,
                    label,
                    instance: light.instance.clone(),
                    target: [light.target.x, light.target.y],
                    kind: lookup
                        .light_kind(name, index, LightReferrer::Light, light)
                        .expect("console refs are validated when the circuit is built")
                        .into(),
                    shape: (*shape).into(),
                },
                ConsoleComponentKind::Window(region) => WasmConsoleComponent::Window {
                    pos,
                    size,
                    label,
                    region: WasmConsoleRegion {
                        min: [region.min.x, region.min.y],
                        max: [region.max.x, region.max.y],
                    },
                },
            }
        })
        .collect();
    let viewport = console.viewport();
    WasmConsole {
        name: name.as_str().to_string(),
        title: console.title().map(str::to_string),
        viewport: [viewport.width, viewport.height],
        components,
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

    fn inverter_module_circuit() -> serde_json::Value {
        json!({
            "wires": [],
            "modules": [{ "def": "inverter", "in": [[2, 0]], "out": [[3, 0]] }],
            "defs": {
                "inverter": {
                    "wires": [{ "s": [0, 0], "d": [1, 0], "k": "n" }],
                    "in": [[0, 0]],
                    "out": [[1, 0]]
                }
            }
        })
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
                        { "s": [0, 0], "d": [1, 0], "k": "n" },
                        { "s": [1, 0], "d": [2, 0], "k": "p" }
                    ],
                    "in": [[0, 0]],
                    "out": [[2, 0]]
                }
            }
        }))
        .unwrap();
        assert_eq!(sim.get_instance_cell("n", 1.0, 0.0).ok(), Some(Some(false)));

        sim.run(1);
        assert_eq!(sim.get_instance_cell("n", 1.0, 0.0).ok(), Some(Some(true)));
        assert_eq!(sim.get_instance_cell("n", 9.0, 9.0).ok(), Some(None));
        assert_eq!(sim.get_cell(4.0, 0.0), Some(true));
    }

    /// 以前は座標が ToInt32 でラップ・切り捨てされ、別のセルの値を返していた。
    /// （書き込みのエラーは JsValue を作るため、tools/wasm-test と coord_tests で確かめる）
    #[test]
    fn getters_return_none_for_coordinates_outside_i32() {
        let sim = typed(json!({
            "wires": [{ "s": [0, 0], "d": [1, 0], "k": "p" }]
        }))
        .unwrap();
        assert_eq!(sim.get_cell(0.0, 0.0), Some(false));
        for x in [4294967296.0, 0.5, f64::NAN] {
            assert_eq!(sim.get_cell(x, 0.0), None, "{x}");
            assert_eq!(sim.get_instance_cell("", x, 0.0).ok(), Some(None), "{x}");
        }
    }

    /// 03-wasm-build-broken: 型付き入力の generator が target に反映されることを確認する。
    /// 型付き入力は回路 JSON と同じ DTO になり、components で generator を渡す。
    #[test]
    fn typed_generator_drives_target_cell() {
        let mut sim = typed(json!({
            "wires": [{ "s": [0, 0], "d": [1, 0], "k": "p" }],
            "components": [{ "type": "generator", "target": [0, 0], "pattern": "110", "loop": true }]
        }))
        .unwrap();
        let mut observed = Vec::new();
        for _ in 0..6 {
            sim.run(1);
            observed.push(sim.get_cell(0.0, 0.0).unwrap());
        }
        assert_eq!(observed, vec![true, true, false, true, true, false]);
    }

    /// 型付き入力と fromJson は、同じ回路から同じ結果になる（同じ DTO・同じ変換）。
    #[test]
    fn typed_input_and_from_json_give_same_result() {
        let value = json!({
            "wires": [{ "s": [0, 0], "d": [2, 0], "k": "p" }],
            "components": [
                { "type": "generator", "target": [0, 0], "pattern": "0110" },
                { "type": "tester", "target": [3, 0], "expected": "1001" }
            ],
            "modules": [{ "def": "inverter", "in": [[2, 0]], "out": [[3, 0]] }],
            "defs": {
                "inverter": {
                    "wires": [{ "s": [0, 0], "d": [1, 0], "k": "n" }],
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

    // エラーの throw は JsValue を作るため native では呼べないので、`fromJson` の本体で確かめる。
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

    /// 1 ステップは展開後のセル 1 個で、モジュールの内部セルも数える。
    #[test]
    fn run_steps_counts_expanded_cells() {
        let mut sim = typed(json!({
            "wires": [],
            "modules": [{ "def": "inv2", "in": [[0, 0]], "out": [[1, 0]] }],
            "defs": {
                "inv2": {
                    "wires": [
                        { "s": [0, 0], "d": [1, 0], "k": "n" },
                        { "s": [1, 0], "d": [2, 0], "k": "n" }
                    ],
                    "in": [[0, 0]],
                    "out": [[2, 0]]
                }
            }
        }))
        .unwrap();
        // ルート 2 セル + 内部 1 セル
        let result = sim.run_steps(1000.0).unwrap();
        assert_eq!(result.steps_executed, 3);
        assert!(result.completed);
    }

    /// 01-empty-circuit-step-panic: 空キャンバス相当の回路で runSteps が panic（WASM ではトラップ）していた。
    #[test]
    fn empty_circuit_from_json_runs_steps() {
        let mut sim = WasmSimulator::from_json(r#"{"wires":[]}"#, None).unwrap();
        let result = sim.run_steps(10.0).unwrap();
        assert!(result.completed);
        assert_eq!(result.steps_executed, 1);
        assert_eq!(result.ticks_completed, 1);
        assert_eq!(sim.current_tick(), 1);
        assert!(!sim.is_updating());
        assert_eq!(sim.run(2).tick, 3);
    }

    #[test]
    fn current_tick_returns_u64_matching_tick_result() {
        // 回帰テスト: current_tick は以前 `as u32` で切り捨てていた。
        // 戻り値を u64 で受けることで、型が u32 に戻るとコンパイルエラーになる。
        let mut sim = typed(json!({
            "wires": [{ "s": [0, 0], "d": [1, 0], "k": "p" }]
        }))
        .unwrap();
        assert_eq!(sim.current_tick(), 0);
        let result = sim.run(3);
        let tick: u64 = sim.current_tick();
        assert_eq!(tick, 3);
        assert_eq!(tick, result.tick);
    }

    #[test]
    fn cell_positions_and_values_follow_cells_order() {
        let mut sim = typed(json!({
            "wires": [
                { "s": [1, -1], "d": [0, 2], "k": "n" },
                { "s": [0, 2], "d": [3, 0], "k": "n" }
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
            "wires": [{ "s": [0, 0], "d": [1, 0], "k": "p" }],
            "components": [
                { "type": "toggle_btn", "target": [0, 0] },
                { "type": "cell_light", "target": [1, 0] },
                { "type": "tester", "target": [1, 0], "expected": "x" }
            ],
            "modules": [{ "name": "p", "def": "panel", "in": [[0, 2]], "out": [[1, 2]] }],
            "defs": {
                "panel": {
                    "wires": [{ "s": [1, 0], "d": [2, 0], "k": "p" }],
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

        assert!(sim.set_interactive_input("", 0.0, 0.0, true).is_ok());
        assert!(sim.set_interactive_input("p", 1.0, 0.0, true).is_ok());
        assert!(sim.get_interactive_inputs()[0].value);
        sim.run(1);
        assert_eq!(sim.get_cell(1.0, 0.0), Some(true));
        assert_eq!(sim.get_cell(1.0, 2.0), Some(true));
        // pulse は 1 tick だけ
        assert!(!sim.get_interactive_inputs()[1].value);
        sim.run(1);
        assert_eq!(sim.get_cell(1.0, 0.0), Some(true));
        assert_eq!(sim.get_cell(1.0, 2.0), Some(false));
    }

    /// advanceTime / elapsedTime: 経過時間の合計を返し、次の tick から clock の値に効く。
    /// （エラーの throw は JsValue を作るため、wasm32 以外では確かめない。変換は duration_from_millis のテスト）
    #[test]
    fn advance_time_accumulates_and_drives_clock() {
        let mut sim = typed(json!({
            "wires": [{ "s": [0, 0], "d": [1, 0], "k": "p" }],
            "components": [{ "type": "clock", "target": [0, 0], "interval": "1" }]
        }))
        .unwrap();
        assert_eq!(sim.elapsed_time(), 0.0);
        sim.advance_time(16.5).unwrap();
        sim.advance_time(16.5).unwrap();
        assert_eq!(sim.elapsed_time(), 33.0);

        let mut sim2 = typed(json!({
            "wires": [{ "s": [0, 0], "d": [1, 0], "k": "p" }],
            "components": [{ "type": "clock", "target": [0, 0], "interval": "1" }]
        }))
        .unwrap();
        sim2.advance_time(33.3).unwrap();
        assert_eq!(sim2.elapsed_time(), 33.3);

        sim.run(1);
        assert_eq!(sim.get_cell(0.0, 0.0), Some(false));
        sim.advance_time(1000.0).unwrap();
        sim.run(1);
        assert_eq!(sim.get_cell(0.0, 0.0), Some(true));
        assert_eq!(sim.get_cell(1.0, 0.0), Some(true));
    }

    /// getRandomSeed の既定値は 0。setRandomSeed の値が読め、次の tick の rand_in の値になる。
    #[test]
    fn random_seed_is_settable_and_drives_rand_in() {
        use crate::circuit::Pos;
        use crate::simulation::random_bits::{random_bit, stream_id, stream_key};

        let mut sim = typed(json!({
            "wires": [],
            "components": [{ "type": "rand_in", "target": [0, 0] }]
        }))
        .unwrap();
        assert_eq!(sim.get_random_seed(), 0);
        sim.set_random_seed(u64::MAX);
        assert_eq!(sim.get_random_seed(), u64::MAX);

        let key = stream_key(u64::MAX, stream_id("", Pos::new(0, 0)));
        for tick in 0..32 {
            sim.run(1);
            assert_eq!(sim.get_cell(0.0, 0.0), Some(random_bit(key, tick)));
        }
    }

    /// getOutputComponents は cell_color3_light を kind `cell_color3_light`・左上の座標で返す。
    /// インスタンスの cell_light と cell_color3_light は（パス, 座標）の順に並ぶ。
    #[test]
    fn output_components_include_color_lights() {
        use super::super::types::WasmOutputKind;

        let sim = typed(json!({
            "wires": [],
            "components": [{ "type": "cell_color3_light", "target": [4, 0] }],
            "modules": [{ "name": "p", "def": "panel", "in": [[0, 0]], "out": [[1, 0]] }],
            "defs": {
                "panel": {
                    "wires": [],
                    "in": [[0, 0]],
                    "out": [[5, 0]],
                    "components": [
                        { "type": "cell_light", "target": [3, 0] },
                        { "type": "cell_color3_light", "target": [1, 0] }
                    ]
                }
            }
        }))
        .unwrap();
        let outputs: Vec<_> = sim
            .get_output_components()
            .into_iter()
            .map(|o| (o.instance, o.x, o.y, o.kind))
            .collect();
        assert_eq!(
            outputs,
            vec![
                (String::new(), 4, 0, WasmOutputKind::CellColor3Light),
                ("p".to_string(), 1, 0, WasmOutputKind::CellColor3Light),
                ("p".to_string(), 3, 0, WasmOutputKind::CellLight),
            ]
        );
        // ルートの 3 端子はセルになり、右下はならない
        for (x, y) in [(4.0, 0.0), (5.0, 0.0), (4.0, 1.0)] {
            assert_eq!(sim.get_cell(x, y), Some(false), "({x}, {y})");
        }
        assert_eq!(sim.get_cell(5.0, 1.0), None);
        assert_eq!(
            serde_json::to_value(WasmOutputKind::CellColor3Light).unwrap(),
            json!("cell_color3_light")
        );
    }

    fn console_circuit() -> serde_json::Value {
        json!({
            "wires": [{ "s": [0, 0], "d": [1, 0], "k": "p" }],
            "components": [
                { "type": "toggle_btn", "target": [0, 0] },
                { "type": "cell_light", "target": [1, 0] },
                { "type": "cell_color3_light", "target": [4, 0] }
            ],
            "modules": [{ "name": "p", "def": "panel", "in": [[0, 2]], "out": [[1, 2]] }],
            "defs": {
                "panel": {
                    "wires": [{ "s": [1, 0], "d": [2, 0], "k": "p" }],
                    "in": [[0, 0]],
                    "out": [[2, 0]],
                    "components": [
                        { "type": "push_btn", "target": [1, 0] },
                        { "type": "cell_light", "target": [2, 0] }
                    ]
                }
            },
            "consoles": [{
                "name": "main",
                "title": "Main panel",
                "viewport": [16, 9.5],
                "components": [
                    { "type": "button", "pos": [1, 1], "size": [3, 2], "target": [0, 0], "label": "A" },
                    { "type": "button", "pos": [1, 4], "size": [3, 2], "target": [1, 0], "instance": "p",
                      "light": { "target": [4, 0] } },
                    { "type": "light", "pos": [5, 1], "size": [1.5, 1.5], "target": [1, 0], "instance": "" },
                    { "type": "light", "pos": [5, 4], "size": [1, 1], "target": [2, 0], "instance": "p", "label": "Q", "shape": "rect" },
                    { "type": "light", "pos": [5, 6], "size": [2, 2], "target": [4, 0], "shape": null },
                    { "type": "window", "pos": [8, 0], "size": [8, 9.5], "region": { "min": [0, 0], "max": [3, 3] } }
                ]
            }, {
                "name": "debug",
                "viewport": [4, 4],
                "components": [
                    { "type": "button", "pos": [0, 0], "size": [2, 2], "target": [0, 0] }
                ]
            }]
        })
    }

    /// コンソールのない回路では空の配列。
    #[test]
    fn get_consoles_is_empty_without_consoles() {
        let sim = typed(inverter_module_circuit()).unwrap();
        assert!(sim.get_consoles().is_empty());
    }

    /// コンソールの順・name・title の有無（なければキーがない）・部品の順・instance の正規化（省略 → ""）・
    /// kind の解決・label の有無・light の shape（省略と null は circle）が回路 JSON と一致する。
    /// 型付き入力と fromJson で同じ結果になる。
    #[test]
    fn get_consoles_returns_layouts_with_resolved_kinds() {
        let value = console_circuit();
        let expected = json!([
            {
                "name": "main",
                "title": "Main panel",
                "viewport": [16.0, 9.5],
                "components": [
                    { "type": "button", "pos": [1.0, 1.0], "size": [3.0, 2.0], "label": "A",
                      "instance": "", "target": [0, 0], "kind": "toggle_btn" },
                    { "type": "button", "pos": [1.0, 4.0], "size": [3.0, 2.0],
                      "instance": "p", "target": [1, 0], "kind": "push_btn",
                      "light": { "instance": "", "target": [4, 0], "kind": "cell_color3_light" } },
                    { "type": "light", "pos": [5.0, 1.0], "size": [1.5, 1.5],
                      "instance": "", "target": [1, 0], "kind": "cell_light", "shape": "circle" },
                    { "type": "light", "pos": [5.0, 4.0], "size": [1.0, 1.0], "label": "Q",
                      "instance": "p", "target": [2, 0], "kind": "cell_light", "shape": "rect" },
                    { "type": "light", "pos": [5.0, 6.0], "size": [2.0, 2.0],
                      "instance": "", "target": [4, 0], "kind": "cell_color3_light", "shape": "circle" },
                    { "type": "window", "pos": [8.0, 0.0], "size": [8.0, 9.5],
                      "region": { "min": [0, 0], "max": [3, 3] } }
                ]
            },
            {
                "name": "debug",
                "viewport": [4.0, 4.0],
                "components": [
                    { "type": "button", "pos": [0.0, 0.0], "size": [2.0, 2.0],
                      "instance": "", "target": [0, 0], "kind": "toggle_btn" }
                ]
            }
        ]);
        let typed_consoles = typed(value.clone()).unwrap().get_consoles();
        assert_eq!(serde_json::to_value(&typed_consoles).unwrap(), expected);
        let text_consoles = WasmSimulator::from_json(&value.to_string(), None)
            .unwrap()
            .get_consoles();
        assert_eq!(serde_json::to_value(&text_consoles).unwrap(), expected);
    }
}
