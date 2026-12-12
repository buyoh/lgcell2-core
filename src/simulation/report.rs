//! シミュレーションを実行し、tick ごとのセル状態を出力用の JSON モデルにする。

use std::collections::BTreeMap;

use serde::Serialize;

use crate::circuit::{Circuit, Pos};
use crate::simulation::{Simulator, SimulatorSimple};

/// シミュレーション出力 JSON のルート。
#[derive(Debug, Serialize)]
pub struct SimulationOutputJson {
    pub ticks: Vec<TickStateJson>,
}

/// 単一 tick のセル状態。
#[derive(Debug, Serialize)]
pub struct TickStateJson {
    pub tick: u64,
    pub cells: BTreeMap<String, u8>,
}

/// 回路を指定 tick だけ実行した結果を JSON モデルとして返す。
pub fn simulate_to_output_json(circuit: Circuit, ticks: u64) -> SimulationOutputJson {
    let mut simulator = SimulatorSimple::new(circuit);
    let snapshots = simulator.run_with_snapshots(ticks);
    let mut results = Vec::with_capacity(snapshots.len());

    for snapshot in snapshots {
        let mut cells = BTreeMap::new();
        for (&pos, &value) in &snapshot.cells {
            cells.insert(pos_to_json_key(pos), u8::from(value));
        }

        results.push(TickStateJson {
            // run_with_snapshots のスナップショットは tick 完了後のものなので必ず Some
            tick: snapshot
                .tick
                .expect("snapshot taken after tick completion must have a tick number"),
            cells,
        });
    }

    SimulationOutputJson { ticks: results }
}

/// Pos を JSON キー形式 (`"x,y"`) に変換する。
fn pos_to_json_key(pos: Pos) -> String {
    format!("{},{}", pos.x, pos.y)
}

/// シミュレーション結果 JSON を文字列に変換する。
pub fn output_json_to_string(output: &SimulationOutputJson) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(output)
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod report_tests;
