use wasm_bindgen::prelude::*;

use crate::base::SimulationError;
use crate::circuit::{Circuit, Pos};
use crate::parser::json::{
    parse_circuit_json, CircuitJson, InputJson, ModuleJson, SubCircuitJson, WireJson,
};
use crate::simulation::{SimulatorSimple, Simulator, StepResult};

use super::error::to_js_error;
use super::types::{
    WasmCellState, WasmCircuitInput, WasmModuleInput, WasmStepRunResult, WasmSubCircuitInput,
    WasmTickResult, WasmWireKind,
};

/// JavaScript から利用可能なステートフルシミュレータ。
/// 内部に `SimulatorSimple` を保持するオパーク型。
#[wasm_bindgen]
pub struct WasmSimulator {
    simulator: SimulatorSimple,
}

#[wasm_bindgen]
impl WasmSimulator {
    /// 型付き回路データから SimulatorSimple を構築する。
    #[wasm_bindgen(constructor)]
    pub fn new(input: WasmCircuitInput) -> Result<WasmSimulator, JsValue> {
        let circuit = build_circuit_from_input(input).map_err(|e| to_js_error(e.info()))?;
        Ok(WasmSimulator {
            simulator: SimulatorSimple::new(circuit),
        })
    }

    /// JSON 文字列から SimulatorSimple を構築する（後方互換）。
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

    /// 最大 max_steps セル分だけ処理を進める。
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

/// `WasmCircuitInput` から内部 `Circuit` を構築する。
fn build_circuit_from_input(input: WasmCircuitInput) -> Result<Circuit, crate::base::ParseError> {
    let circuit_json = convert_to_circuit_json(input);
    Circuit::try_from(circuit_json)
}

fn convert_to_circuit_json(input: WasmCircuitInput) -> CircuitJson {
    let wires = input
        .wires
        .into_iter()
        .map(|wire| WireJson {
            src: wire.src,
            dst: wire.dst,
            kind: match wire.kind {
                WasmWireKind::Positive => "positive".to_string(),
                WasmWireKind::Negative => "negative".to_string(),
            },
        })
        .collect();

    let input_components = input
        .generators
        .into_iter()
        .map(|generator| InputJson::Generator {
            target: generator.target,
            pattern: generator.pattern,
            is_loop: generator.is_loop,
        })
        .collect();

    let modules = input
        .modules
        .into_iter()
        .map(convert_module)
        .collect();

    let subs = input
        .sub_circuits
        .into_iter()
        .map(|(name, sub)| (name, convert_sub_circuit(sub)))
        .collect();

    // Bug fix: CircuitJson から generators / testers を削除した際（7a12363）、
    // ここでの初期化が残ったため wasm feature のビルドが E0560 で失敗していた。
    // 既定の cargo test は wasm feature をビルドしないため検知できなかった。
    // 削除済みフィールドの初期化を除去する。
    CircuitJson {
        wires,
        input: input_components,
        output: Vec::new(),
        modules,
        subs,
    }
}

fn convert_module(module: WasmModuleInput) -> ModuleJson {
    ModuleJson {
        module_type: module.module_type,
        sub_circuit: module.sub_circuit,
        input: module.input,
        output: module.output,
    }
}

fn convert_sub_circuit(sub: WasmSubCircuitInput) -> SubCircuitJson {
    SubCircuitJson {
        wires: sub
            .wires
            .into_iter()
            .map(|wire| WireJson {
                src: wire.src,
                dst: wire.dst,
                kind: match wire.kind {
                    WasmWireKind::Positive => "positive".to_string(),
                    WasmWireKind::Negative => "negative".to_string(),
                },
            })
            .collect(),
        sub_input: sub.sub_input,
        sub_output: sub.sub_output,
        modules: sub.modules.into_iter().map(convert_module).collect(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::wasm_api::types::{
        WasmGeneratorInput, WasmModuleInput, WasmSubCircuitInput, WasmWireInput, WasmWireKind,
    };

    fn make_simple_input() -> WasmCircuitInput {
        WasmCircuitInput {
            wires: vec![WasmWireInput {
                src: [0, 0],
                dst: [1, 0],
                kind: WasmWireKind::Positive,
            }],
            generators: vec![],
            modules: vec![],
            sub_circuits: HashMap::new(),
        }
    }

    fn make_inverter_sub_input() -> WasmCircuitInput {
        let mut sub_circuits = HashMap::new();
        sub_circuits.insert(
            "inverter".to_string(),
            WasmSubCircuitInput {
                wires: vec![WasmWireInput {
                    src: [0, 0],
                    dst: [1, 0],
                    kind: WasmWireKind::Negative,
                }],
                sub_input: vec![[0, 0]],
                sub_output: vec![[1, 0]],
                modules: vec![],
            },
        );

        WasmCircuitInput {
            wires: vec![],
            generators: vec![],
            modules: vec![WasmModuleInput {
                module_type: "sub".to_string(),
                sub_circuit: Some("inverter".to_string()),
                input: vec![[2, 0]],
                output: vec![[3, 0]],
            }],
            sub_circuits,
        }
    }

    /// 型付き入力の generators が CircuitJson の input（InputJson::Generator）へ正しく変換されることを確認する。
    /// 03-wasm-build-broken: generators/testers の構造変更に convert_to_circuit_json が追従していなかったため追加。
    #[test]
    fn typed_generator_drives_target_cell() {
        let input = WasmCircuitInput {
            wires: vec![WasmWireInput {
                src: [0, 0],
                dst: [1, 0],
                kind: WasmWireKind::Positive,
            }],
            generators: vec![WasmGeneratorInput {
                target: [0, 0],
                pattern: "110".to_string(),
                is_loop: true,
            }],
            modules: vec![],
            sub_circuits: HashMap::new(),
        };
        let mut sim = WasmSimulator::new(input).unwrap();
        let mut observed = Vec::new();
        for _ in 0..6 {
            sim.run(1);
            observed.push(sim.get_cell(0, 0).unwrap());
        }
        assert_eq!(observed, vec![true, true, false, true, true, false]);
    }

    #[test]
    fn new_creates_simulator_from_typed_input() {
        let input = make_simple_input();
        let result = WasmSimulator::new(input);
        assert!(result.is_ok());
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
        let input = make_simple_input();
        let mut sim = WasmSimulator::new(input).unwrap();
        let result = sim.run(3);
        assert_eq!(result.tick, 3);
        assert!(!result.cells.is_empty());
    }

    #[test]
    fn run_steps_completes_a_tick() {
        let input = make_simple_input();
        let mut sim = WasmSimulator::new(input).unwrap();
        // 十分なステップ数を与えれば 1 tick が完了する
        let result = sim.run_steps(1000);
        assert!(result.completed);
        assert_eq!(result.ticks_completed, 1);
        assert!(result.steps_executed > 0);
    }

    #[test]
    fn run_steps_with_zero_max_returns_no_progress() {
        let input = make_simple_input();
        let mut sim = WasmSimulator::new(input).unwrap();
        let result = sim.run_steps(0);
        assert!(!result.completed);
        assert_eq!(result.steps_executed, 0);
        assert_eq!(result.ticks_completed, 0);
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
        let input = make_simple_input();
        let mut sim = WasmSimulator::new(input).unwrap();
        assert_eq!(sim.current_tick(), 0);
        sim.run(2);
        assert_eq!(sim.current_tick(), 2);
    }

    #[test]
    fn current_tick_returns_u64_matching_tick_result() {
        // 回帰テスト: current_tick は以前 `as u32` で切り捨てていた。
        // 戻り値を u64 で受けることで、型が u32 に戻るとコンパイルエラーになる。
        let input = make_simple_input();
        let mut sim = WasmSimulator::new(input).unwrap();
        let result = sim.run(3);
        let tick: u64 = sim.current_tick();
        assert_eq!(tick, 3);
        assert_eq!(tick, result.tick);
        assert_eq!(tick, sim.build_tick_result().tick);
    }

    #[test]
    fn get_state_returns_all_cells() {
        let input = make_simple_input();
        let sim = WasmSimulator::new(input).unwrap();
        let state = sim.get_state();
        // ワイヤの src/dst から 2 セル
        assert_eq!(state.len(), 2);
    }

    #[test]
    fn get_cell_returns_value() {
        let input = make_simple_input();
        let sim = WasmSimulator::new(input).unwrap();
        assert_eq!(sim.get_cell(0, 0), Some(false));
        assert_eq!(sim.get_cell(1, 0), Some(false));
    }

    #[test]
    fn get_cell_returns_none_for_unknown() {
        let input = make_simple_input();
        let sim = WasmSimulator::new(input).unwrap();
        assert_eq!(sim.get_cell(99, 99), None);
    }

    #[test]
    fn set_cell_updates_value() {
        let input = make_simple_input();
        let mut sim = WasmSimulator::new(input).unwrap();
        sim.set_cell(0, 0, true).unwrap();
        assert_eq!(sim.get_cell(0, 0), Some(true));
    }

    #[test]
    fn new_supports_sub_circuit_modules() {
        let input = make_inverter_sub_input();
        let result = WasmSimulator::new(input);
        assert!(result.is_ok());
    }

    #[test]
    fn from_json_supports_sub_circuit_modules() {
        let json = r#"{
            "wires":[],
            "modules":[{
                "type":"sub",
                "sub_circuit":"inverter",
                "input":[[2,0]],
                "output":[[3,0]]
            }],
            "subs":{
                "inverter":{
                    "wires":[{"src":[0,0],"dst":[1,0],"kind":"negative"}],
                    "sub_input":[[0,0]],
                    "sub_output":[[1,0]],
                    "modules":[]
                }
            }
        }"#;
        let result = WasmSimulator::from_json(json);
        assert!(result.is_ok());
    }

    #[test]
    fn run_with_sub_module_reflects_output_cell() {
        let input = make_inverter_sub_input();
        let mut sim = WasmSimulator::new(input).unwrap();
        sim.set_cell(2, 0, false).unwrap();
        sim.run(1);
        assert_eq!(sim.get_cell(3, 0), Some(true));
    }

    #[test]
    fn new_rejects_unknown_sub_circuit() {
        let input = WasmCircuitInput {
            wires: vec![],
            generators: vec![],
            modules: vec![WasmModuleInput {
                module_type: "sub".to_string(),
                sub_circuit: Some("missing_sub".to_string()),
                input: vec![[0, 0]],
                output: vec![[1, 0]],
            }],
            sub_circuits: HashMap::new(),
        };

        let result = build_circuit_from_input(input);
        assert!(matches!(
            result,
            Err(crate::base::ParseError::SubCircuitNotFound(_))
        ));
    }

    #[test]
    fn new_rejects_sub_input_count_mismatch() {
        let mut sub_circuits = HashMap::new();
        sub_circuits.insert(
            "inverter".to_string(),
            WasmSubCircuitInput {
                wires: vec![WasmWireInput {
                    src: [0, 0],
                    dst: [1, 0],
                    kind: WasmWireKind::Negative,
                }],
                sub_input: vec![[0, 0]],
                sub_output: vec![[1, 0]],
                modules: vec![],
            },
        );

        let input = WasmCircuitInput {
            wires: vec![],
            generators: vec![],
            modules: vec![WasmModuleInput {
                module_type: "sub".to_string(),
                sub_circuit: Some("inverter".to_string()),
                input: vec![[2, 0], [2, 1]],
                output: vec![[3, 0]],
            }],
            sub_circuits,
        };

        let result = build_circuit_from_input(input);
        assert!(matches!(
            result,
            Err(crate::base::ParseError::Circuit(
                crate::base::CircuitError::SubInputCountMismatch { .. }
            ))
        ));
    }

    #[cfg(target_arch = "wasm32")]
    #[test]
    fn set_cell_fails_for_unknown_cell() {
        let input = make_simple_input();
        let mut sim = WasmSimulator::new(input).unwrap();
        let result = sim.set_cell(99, 99, true);
        assert!(result.is_err());
    }
}
