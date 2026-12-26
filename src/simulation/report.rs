//! シミュレーションを実行し、tick ごとのセル状態を出力用の JSON にする。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;

use serde::ser::{SerializeSeq, SerializeStruct};
use serde::{Serialize, Serializer};

use crate::circuit::Circuit;
use crate::simulation::{Simulator, SimulatorSimple};

/// 回路を指定 tick だけ実行し、結果を整形済み JSON で `writer` に書き出す。
///
/// 形式は docs/spec/circuit-json.md の「シミュレーション出力」。
///
/// Bug fix (code-review-2026-12-12/04): 以前は全 tick のスナップショットを `Vec` に集め、
/// JSON 文字列全体をメモリ上に作ってから出力していたため、メモリ使用量が
/// O(ticks × cells) になり、大きな tick 数で確保に失敗して abort していた。
/// シミュレーションを進めながら 1 tick ずつ書き出し、メモリ使用量を O(cells) にする。
pub fn write_simulation_output<W: Write>(
    writer: W,
    circuit: Circuit,
    ticks: u64,
) -> Result<(), serde_json::Error> {
    let output = StreamingOutput {
        simulator: RefCell::new(SimulatorSimple::new(circuit)),
        ticks,
    };
    serde_json::to_writer_pretty(writer, &output)
}

/// 出力 JSON のルート（`{ "ticks": [...] }`）。直列化しながらシミュレーションを進める。
///
/// `Serialize::serialize` は `&self` を受け取るため、シミュレータは `RefCell` に入れる。
/// 直列化は 1 回だけ行う（2 回目は続きの tick から始まる）。
struct StreamingOutput {
    simulator: RefCell<SimulatorSimple>,
    ticks: u64,
}

impl Serialize for StreamingOutput {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut root = serializer.serialize_struct("SimulationOutput", 1)?;
        root.serialize_field("ticks", &TickSequence(self))?;
        root.end()
    }
}

/// `ticks` 配列。要素を 1 つ書くたびに 1 tick 進める。
struct TickSequence<'a>(&'a StreamingOutput);

impl Serialize for TickSequence<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut simulator = self.0.simulator.borrow_mut();
        let mut seq = serializer.serialize_seq(None)?;
        for _ in 0..self.0.ticks {
            simulator.tick();
            let output = simulator.last_output();
            seq.serialize_element(&TickStateJson {
                tick: output
                    .tick
                    .expect("output after tick completion must have a tick number"),
                // キー "x,y"（BTreeMap で文字列の辞書順）・値 0 / 1
                cells: output
                    .cells
                    .iter()
                    .map(|(pos, &value)| (format!("{},{}", pos.x, pos.y), u8::from(value)))
                    .collect(),
            })?;
        }
        seq.end()
    }
}

/// 検証の不一致 1 件の JSON。通常モードの `verification` とシナリオの `mismatch` レコードで、フィールドをそろえる。
#[derive(Debug, Clone, Serialize)]
pub struct MismatchJson<'a> {
    /// インスタンスパス。空ならルート。
    pub instance: &'a str,
    /// セル（インスタンスの定義のローカル座標）。
    pub target: [i32; 2],
    /// 検証した tick。初期状態の検証（シナリオの `ticks` が 0）なら null。
    pub tick: Option<u64>,
    /// 0 / 1。
    pub expected: u8,
    pub actual: u8,
}

/// 単一 tick のセル状態。
#[derive(Serialize)]
struct TickStateJson {
    tick: u64,
    cells: BTreeMap<String, u8>,
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod report_tests;
