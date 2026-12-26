//! シミュレーションを実行し、tick ごとのセル状態を出力用の JSON にする。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;

use serde::ser::{SerializeSeq, SerializeStruct};
use serde::{Serialize, Serializer};

use crate::simulation::{Simulator, SimulatorSimple, TesterResult};

/// シミュレーション出力の設定。
#[derive(Debug, Clone, Copy, Default)]
pub struct ReportOptions {
    /// tester を毎 tick 検証し、結果（`verification`）を出力に加える。
    pub verify: bool,
}

/// シミュレーション出力に加えた検証の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerificationSummary {
    /// 不一致の件数。
    pub mismatch_count: u64,
}

impl VerificationSummary {
    /// 不一致がなかったか。
    pub fn passed(&self) -> bool {
        self.mismatch_count == 0
    }
}

/// シミュレータを指定 tick だけ進め、結果を整形済み JSON で `writer` に書き出す。
/// `options.verify` なら検証の結果を返す（そうでなければ `None`）。
///
/// 形式は docs/spec/circuit-json.md の「シミュレーション出力」。検証の不一致は `ticks` の後に書くので、
/// 最後までメモリに溜める（O(不一致の件数)）。
///
/// Bug fix (code-review-2026-12-12/04): 以前は全 tick のスナップショットを `Vec` に集め、
/// JSON 文字列全体をメモリ上に作ってから出力していたため、メモリ使用量が
/// O(ticks × cells) になり、大きな tick 数で確保に失敗して abort していた。
/// シミュレーションを進めながら 1 tick ずつ書き出し、メモリ使用量を O(cells) にする。
pub fn write_simulation_output<W: Write>(
    writer: W,
    simulator: SimulatorSimple,
    ticks: u64,
    options: ReportOptions,
) -> Result<Option<VerificationSummary>, serde_json::Error> {
    let output = StreamingOutput {
        simulator: RefCell::new(simulator),
        ticks,
        mismatches: options.verify.then(RefCell::default),
    };
    serde_json::to_writer_pretty(writer, &output)?;
    Ok(output.mismatches.map(|mismatches| VerificationSummary {
        mismatch_count: mismatches.into_inner().len() as u64,
    }))
}

/// 出力 JSON のルート（`{ "ticks": [...] }`。検証するなら `verification` も）。直列化しながらシミュレーションを進める。
///
/// `Serialize::serialize` は `&self` を受け取るため、シミュレータは `RefCell` に入れる。
/// 直列化は 1 回だけ行う（2 回目は続きの tick から始まる）。
struct StreamingOutput {
    simulator: RefCell<SimulatorSimple>,
    ticks: u64,
    /// 検証の不一致。検証しないなら None。`ticks` の直列化の間に溜まる。
    mismatches: Option<RefCell<Vec<TesterResult>>>,
}

impl Serialize for StreamingOutput {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let fields = 1 + usize::from(self.mismatches.is_some());
        let mut root = serializer.serialize_struct("SimulationOutput", fields)?;
        root.serialize_field("ticks", &TickSequence(self))?;
        // 必ず ticks の後に書く（ticks の直列化が検証を行う）
        if let Some(mismatches) = &self.mismatches {
            root.serialize_field(
                "verification",
                &VerificationJson::from(mismatches.borrow().as_slice()),
            )?;
        }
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
            if let Some(mismatches) = &self.0.mismatches {
                mismatches.borrow_mut().extend(simulator.verify_testers());
            }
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

/// 出力 JSON の `verification`。
#[derive(Serialize)]
struct VerificationJson<'a> {
    passed: bool,
    mismatches: Vec<MismatchJson<'a>>,
}

impl<'a> From<&'a [TesterResult]> for VerificationJson<'a> {
    fn from(mismatches: &'a [TesterResult]) -> Self {
        Self {
            passed: mismatches.is_empty(),
            mismatches: mismatches
                .iter()
                .map(|result| MismatchJson {
                    instance: &result.instance,
                    target: [result.target.x, result.target.y],
                    tick: Some(result.tick),
                    expected: result.expected.into(),
                    actual: result.actual.into(),
                })
                .collect(),
        }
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
