use crate::parser::json::parse_circuit_json;
use crate::simulation::SimulatorSimple;
use crate::simulation::report::{ReportOptions, VerificationSummary, write_simulation_output};

fn render_with(
    circuit_json: &str,
    ticks: u64,
    options: ReportOptions,
) -> (String, Option<VerificationSummary>) {
    let circuit = parse_circuit_json(circuit_json).expect("json must parse");
    let mut out = Vec::new();
    let summary = write_simulation_output(&mut out, SimulatorSimple::new(circuit), ticks, options)
        .expect("serialization must succeed");
    let text = String::from_utf8(out).expect("output must be UTF-8");
    (text, summary)
}

fn render(circuit_json: &str, ticks: u64) -> String {
    let (text, summary) = render_with(circuit_json, ticks, ReportOptions::default());
    assert_eq!(summary, None);
    text
}

/// tick ごとに書き出す方式（code-review-2026-12-12/04）でも、以前の
/// `serde_json::to_string_pretty` と同じ文字列になる。
#[test]
fn output_json_has_expected_text() {
    let text = render(
        r#"{ "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "negative" } ] }"#,
        2,
    );

    let expected = r#"{
  "ticks": [
    {
      "tick": 0,
      "cells": {
        "0,0": 0,
        "1,0": 1
      }
    },
    {
      "tick": 1,
      "cells": {
        "0,0": 0,
        "1,0": 1
      }
    }
  ]
}"#;
    assert_eq!(text, expected);
}

#[test]
fn zero_ticks_writes_empty_array() {
    let text = render(r#"{ "wires": [] }"#, 0);

    assert_eq!(text, "{\n  \"ticks\": []\n}");
}

/// 検証の結果は ticks の後に、全 tick の不一致を並べて書く。
#[test]
fn verification_is_written_after_ticks() {
    let circuit = r#"{
        "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
        "components": [{ "type": "tester", "target": [1, 0], "expected": "0x0" }]
    }"#;
    let (text, summary) = render_with(circuit, 4, ReportOptions { verify: true });
    assert_eq!(summary, Some(VerificationSummary { mismatch_count: 2 }));

    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["ticks"].as_array().unwrap().len(), 4);
    assert_eq!(
        value["verification"],
        serde_json::json!({
            "passed": false,
            "mismatches": [
                { "instance": "", "target": [1, 0], "tick": 0, "expected": 0, "actual": 1 },
                { "instance": "", "target": [1, 0], "tick": 2, "expected": 0, "actual": 1 },
            ]
        })
    );
}
