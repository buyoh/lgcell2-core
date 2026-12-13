use std::io::{self, Write};

use wasm_bindgen::prelude::*;

use super::error::to_js_error;

use crate::base::{ErrorInfo, SimulationError};
use crate::parser::json::parse_circuit_json;
use crate::simulation::report::write_simulation_output;

/// `simulate` が返す出力 JSON の大きさ（バイト数）の上限。256 MiB。
/// V8 の文字列の長さの上限（約 5 億文字）と、wasm のメモリに収まる値にする。
pub const SIMULATE_OUTPUT_LIMIT_BYTES: u64 = 256 * 1024 * 1024;

/// 出力 JSON の 1 tick あたりの最小バイト数（`{ "tick": N, "cells": {} }` の整形済みの形）。
/// 事前の判定に使う下限で、実際はこれより大きい。
const MIN_BYTES_PER_TICK: u64 = 40;

/// 出力 JSON の 1 セルあたりの最小バイト数（`"x,y": 0,` の整形済みの形）。事前の判定に使う下限。
const MIN_BYTES_PER_CELL: u64 = 16;

/// 回路 JSON をシミュレーションし、出力履歴 JSON を返す。
///
/// `ticks` は `u64`（JavaScript `BigInt`）。出力 JSON が `SIMULATE_OUTPUT_LIMIT_BYTES` を
/// 超えるなら `output-limit-exceeded` のエラーを throw する。
#[wasm_bindgen]
pub fn simulate(circuit_json: &str, ticks: u64) -> Result<String, JsValue> {
    simulate_with_limit(circuit_json, ticks, SIMULATE_OUTPUT_LIMIT_BYTES).map_err(to_js_error)
}

/// `simulate` の本体。上限を引数に取る（テストで小さい上限を使うため）。
///
/// Bug fix (code-review-2026-12-12/04): 以前は tick 数に上限がなく、`simulate(json, 2n**40n)` が
/// 全 tick の結果をメモリに溜めて確保に失敗し、`RuntimeError: unreachable` でトラップしていた。
/// 結果全体を文字列で返す API なので、出力の大きさに上限を設ける。
/// 1. 出力の大きさの下限が上限を超えるなら、実行せずに拒否する
/// 2. 書き込みのたびに大きさを数え、上限を超えた時点で止める（tick あたりの大きさは
///    セル数・座標の桁数で変わり、事前には決まらないため）
fn simulate_with_limit(
    circuit_json: &str,
    ticks: u64,
    limit_bytes: u64,
) -> Result<String, ErrorInfo> {
    let circuit = parse_circuit_json(circuit_json).map_err(|e| e.info())?;
    let too_large = || SimulationError::OutputLimitExceeded { limit_bytes }.info();

    let min_bytes = ticks.saturating_mul(
        MIN_BYTES_PER_TICK
            .saturating_add(MIN_BYTES_PER_CELL.saturating_mul(circuit.cells().len() as u64)),
    );
    if min_bytes > limit_bytes {
        return Err(too_large());
    }

    let mut out = CappedWriter::new(limit_bytes);
    if let Err(e) = write_simulation_output(&mut out, circuit, ticks) {
        return Err(if out.exceeded {
            too_large()
        } else {
            ErrorInfo::output(e.to_string())
        });
    }
    String::from_utf8(out.buf).map_err(|e| ErrorInfo::output(e.to_string()))
}

/// 上限のバイト数を超える書き込みをエラーにする、メモリ上のバッファ。
struct CappedWriter {
    buf: Vec<u8>,
    limit: u64,
    /// 上限を超える書き込みがあったか（エラーの原因の判別用）。
    exceeded: bool,
}

impl CappedWriter {
    fn new(limit: u64) -> Self {
        Self {
            buf: Vec::new(),
            limit,
            exceeded: false,
        }
    }
}

impl Write for CappedWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.buf.len() as u64 + data.len() as u64 > self.limit {
            self.exceeded = true;
            return Err(io::Error::other("simulation output exceeds limit"));
        }
        self.buf.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{SIMULATE_OUTPUT_LIMIT_BYTES, simulate, simulate_with_limit};

    const INVERTER: &str = r#"{"wires":[{"src":[0,0],"dst":[1,0],"kind":"negative"}]}"#;

    #[test]
    fn simulate_returns_tick_count() {
        let circuit = r#"{"wires":[{"src":[0,0],"dst":[1,0],"kind":"positive"}]}"#;
        let output_json = simulate(circuit, 3).expect("simulation should succeed");

        assert!(output_json.contains("\"ticks\""));
    }

    #[test]
    fn output_within_limit_is_returned() {
        let full = simulate_with_limit(INVERTER, 3, SIMULATE_OUTPUT_LIMIT_BYTES)
            .expect("small output must fit");
        let exact = simulate_with_limit(INVERTER, 3, full.len() as u64)
            .expect("output of exactly the limit must fit");
        assert_eq!(exact, full);
    }

    /// 書き込みの途中で上限を超えると、出力の生成をやめて output-limit-exceeded を返す。
    /// セル数 0 の回路でも、tick ごとの要素の分だけ大きくなる。
    #[test]
    fn output_over_limit_is_rejected_while_writing() {
        for circuit in [INVERTER, r#"{"wires":[]}"#] {
            let full = simulate_with_limit(circuit, 3, SIMULATE_OUTPUT_LIMIT_BYTES).unwrap();
            let err = simulate_with_limit(circuit, 3, full.len() as u64 - 1).unwrap_err();
            assert_eq!(err.code, "output-limit-exceeded");
        }
    }

    /// 2^40 tick（修正前は確保に失敗してトラップした）は、実行せずに拒否する。
    #[test]
    fn huge_tick_count_is_rejected_before_running() {
        for circuit in [INVERTER, r#"{"wires":[]}"#] {
            let err =
                simulate_with_limit(circuit, 1 << 40, SIMULATE_OUTPUT_LIMIT_BYTES).unwrap_err();
            assert_eq!(err.code, "output-limit-exceeded");
        }
        let err = simulate_with_limit(INVERTER, u64::MAX, SIMULATE_OUTPUT_LIMIT_BYTES).unwrap_err();
        assert_eq!(err.code, "output-limit-exceeded");
    }

    // 以前は `#[cfg(target_arch = "wasm32")] #[test]` で、どこでも実行されていなかった。
    // `simulate` は JsValue を作るため native では呼べないので、本体の `simulate_with_limit` で確かめる。
    #[test]
    fn simulate_rejects_invalid_json() {
        let err = simulate_with_limit("invalid json", 1, SIMULATE_OUTPUT_LIMIT_BYTES).unwrap_err();
        assert_eq!(err.code, "json");
    }
}
