use crate::parser::json::parse_circuit_json;
use crate::simulation::report::write_simulation_output;

fn render(circuit_json: &str, ticks: u64) -> String {
    let circuit = parse_circuit_json(circuit_json).expect("json must parse");
    let mut out = Vec::new();
    write_simulation_output(&mut out, circuit, ticks).expect("serialization must succeed");
    String::from_utf8(out).expect("output must be UTF-8")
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
