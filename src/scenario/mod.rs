//! シナリオ（ボタンの操作などの列）を回路に与えて実行し、観測と検証の結果をレコードとして出す。
//!
//! シナリオ JSON（`schema`）→ `Scenario`（`model`）→ 回路に対する解決（`resolve`）→ 実行（`runner`）→
//! 出力先（`ScenarioSink`。JSON Lines は `jsonl`）の順に進む。形式は docs/spec/scenario.md。
//! CLI の `--scenario` とリソーステストが共有する。回路の読み込みは呼び出し側が行う。

mod jsonl;
mod model;
mod resolve;
mod runner;
pub mod schema;

pub use jsonl::JsonLinesSink;
pub use model::{
    ButtonRef, CellRef, CellSelector, EventAction, Expect, Observe, ObserveMode, Scenario,
    ScenarioEvent,
};
pub use runner::{
    Header, Mismatch, MismatchSource, ScenarioRun, ScenarioSink, ScenarioSummary, StateRecord,
};

use crate::base::ScenarioError;

/// シナリオ JSON の文字列を読む。回路への参照（インスタンス・セル・ボタン）は `ScenarioRun::new` が検証する。
pub fn parse_scenario_json(input: &str) -> Result<Scenario, ScenarioError> {
    let json: schema::ScenarioJson = serde_json::from_str(input).map_err(ScenarioError::Json)?;
    Scenario::try_from(json)
}
