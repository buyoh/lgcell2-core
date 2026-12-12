use wasm_bindgen::prelude::*;

use super::error::to_js_error;

use crate::base::{ErrorInfo, SimulationError};
use crate::parser::json::parse_circuit_json;
use crate::simulation::report::write_simulation_output;

/// `simulate` が返す出力の大きさ（tick 数 × ルートのセル数。セル数 0 なら tick 数）の上限。
/// 出力 JSON は 1 セルあたり 20 バイト程度なので、上限ちょうどで 200 MB 程度になる。
pub const SIMULATE_OUTPUT_LIMIT: u64 = 10_000_000;

/// 回路 JSON をシミュレーションし、出力履歴 JSON を返す。
///
/// `ticks` は `u64`（JavaScript `BigInt`）。出力の大きさが `SIMULATE_OUTPUT_LIMIT` を超えるなら、
/// 実行せずに `output-limit-exceeded` のエラーを throw する。
#[wasm_bindgen]
pub fn simulate(circuit_json: &str, ticks: u64) -> Result<String, JsValue> {
    let circuit = parse_circuit_json(circuit_json).map_err(|e| to_js_error(e.info()))?;
    check_output_size(circuit.cells().len(), ticks).map_err(|e| to_js_error(e.info()))?;

    let mut out = Vec::new();
    write_simulation_output(&mut out, circuit, ticks)
        .map_err(|e| to_js_error(ErrorInfo::output(e.to_string())))?;
    String::from_utf8(out).map_err(|e| to_js_error(ErrorInfo::output(e.to_string())))
}

/// 出力の大きさが上限以下かを確かめる。
///
/// Bug fix (code-review-2026-12-12/04): 以前は tick 数に上限がなく、`simulate(json, 2n**40n)` が
/// 全 tick の結果をメモリに溜めて確保に失敗し、`RuntimeError: unreachable` でトラップしていた。
/// 結果全体を文字列で返す API なので、実行前に出力の大きさで拒否する。
fn check_output_size(cells: usize, ticks: u64) -> Result<(), SimulationError> {
    let entries = ticks.saturating_mul(cells.max(1) as u64);
    if entries > SIMULATE_OUTPUT_LIMIT {
        return Err(SimulationError::OutputLimitExceeded {
            ticks,
            cells,
            limit: SIMULATE_OUTPUT_LIMIT,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SIMULATE_OUTPUT_LIMIT, check_output_size, simulate};

    #[test]
    fn simulate_returns_tick_count() {
        let circuit = r#"{"wires":[{"src":[0,0],"dst":[1,0],"kind":"positive"}]}"#;
        let output_json = simulate(circuit, 3).expect("simulation should succeed");

        assert!(output_json.contains("\"ticks\""));
    }

    #[test]
    fn output_size_up_to_limit_is_accepted() {
        assert!(check_output_size(2, SIMULATE_OUTPUT_LIMIT / 2).is_ok());
        // セル数 0 でも tick ごとに要素が出るので、tick 数で数える
        assert!(check_output_size(0, SIMULATE_OUTPUT_LIMIT).is_ok());
    }

    #[test]
    fn output_size_over_limit_is_rejected() {
        let err = check_output_size(2, SIMULATE_OUTPUT_LIMIT / 2 + 1).unwrap_err();
        assert_eq!(err.code(), "output-limit-exceeded");

        // 2^40 tick（修正前は確保に失敗してトラップした）も、掛け算で溢れずに拒否する
        assert!(check_output_size(0, 1 << 40).is_err());
        assert!(check_output_size(usize::MAX, u64::MAX).is_err());
    }

    #[cfg(target_arch = "wasm32")]
    #[test]
    fn simulate_rejects_invalid_json() {
        let result = simulate("invalid json", 1);

        assert!(result.is_err(), "invalid JSON should fail");
    }
}
