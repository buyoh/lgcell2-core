use std::convert::Infallible;

use super::{Header, Mismatch, ScenarioRun, ScenarioSink, ScenarioSummary, StateRecord};
use crate::circuit::Circuit;
use crate::parser::json::parse_circuit_json;
use crate::scenario::parse_scenario_json;

/// 観測した値のレコードを、比べやすい文字列にして集める Sink。
#[derive(Default)]
struct StateSink {
    states: Vec<String>,
}

impl ScenarioSink for StateSink {
    type Error = Infallible;

    fn header(&mut self, _: &Header<'_>) -> Result<(), Infallible> {
        Ok(())
    }

    fn state(&mut self, record: &StateRecord<'_>) -> Result<(), Infallible> {
        self.states.push(match record {
            StateRecord::Initial { values } => format!("initial {values:?}"),
            StateRecord::Values { tick, values } => format!("{tick:?} {values:?}"),
            StateRecord::Changes { tick, changes } => format!("{tick} {changes:?}"),
        });
        Ok(())
    }

    fn mismatch(&mut self, _: &Mismatch<'_>) -> Result<(), Infallible> {
        Ok(())
    }

    fn summary(&mut self, _: &ScenarioSummary) -> Result<(), Infallible> {
        Ok(())
    }
}

/// toggle ボタン (0, 0) と、その反転 (1, 0)。
fn toggle_circuit() -> Circuit {
    parse_circuit_json(
        r#"{
            "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
            "components": [{ "type": "toggle_btn", "target": [0, 0] }]
        }"#,
    )
    .expect("valid circuit")
}

fn states(scenario: &str) -> Vec<String> {
    let scenario = parse_scenario_json(scenario).expect("valid scenario");
    let mut sink = StateSink::default();
    let Ok(_) = ScenarioRun::new(toggle_circuit(), &scenario)
        .expect("resolvable")
        .run(&mut sink);
    sink.states
}

/// 変化は、直前に出した状態（最初は initial）と比べる。変化のない tick はレコードを出さない。
#[test]
fn changes_are_relative_to_the_last_reported_state() {
    let states = states(
        r#"{ "ticks": 6, "events": [
            { "tick": 2, "type": "press", "target": [0, 0] },
            { "tick": 4, "type": "press", "target": [0, 0] }
        ] }"#,
    );
    assert_eq!(
        states,
        [
            "initial [false, false]",
            "0 [(1, true)]",
            "2 [(0, true), (1, false)]",
            "4 [(0, false), (1, true)]",
        ]
    );
}

/// 同じ tick の操作は書かれた順に、tick の順に並んでいなくても tick ごとに適用する。
#[test]
fn events_are_applied_by_tick_then_in_written_order() {
    let last = |events: &str| {
        states(&format!(
            r#"{{ "ticks": 2, "observe": {{ "mode": "final" }}, "events": [{events}] }}"#
        ))
    };
    let press = |tick| format!(r#"{{ "tick": {tick}, "type": "press", "target": [0, 0] }}"#);
    let set = |tick| {
        format!(r#"{{ "tick": {tick}, "type": "set_button", "target": [0, 0], "value": true }}"#)
    };
    let (on, off) = (["Some(1) [true, false]"], ["Some(1) [false, true]"]);
    // 同じ tick に 2 回押すと元に戻る
    assert_eq!(last(&[press(1), press(1)].join(",")), off);
    assert_eq!(last(&[set(1), press(1)].join(",")), off);
    assert_eq!(last(&[press(1), set(1)].join(",")), on);
    // 後ろに書いた tick 0 の set が先に効く
    assert_eq!(last(&[press(1), set(0)].join(",")), off);
}
