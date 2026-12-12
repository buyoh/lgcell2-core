use crate::parser::json::{
    CircuitJson, output_json_to_string, parse_circuit_json, simulate_to_output_json,
};
use crate::simulation::{Simulator, SimulatorSimple};

fn output_cell(sim: &SimulatorSimple, pos: crate::circuit::Pos) -> Option<bool> {
    sim.last_output().cells.get(&pos).copied()
}

#[test]
fn parse_valid_json_to_circuit() {
    let input = r#"
    {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "negative" }
      ]
    }
    "#;

    let circuit = parse_circuit_json(input).expect("json must parse");
    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();

    // src=0,0 は初期値 false → Negative で反転 → true
    assert_eq!(
        output_cell(&sim, crate::circuit::Pos::new(1, 0)),
        Some(true)
    );
}

#[test]
fn output_json_has_expected_shape() {
    let input = r#"
    {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "negative" }
      ]
    }
    "#;

    let circuit = parse_circuit_json(input).expect("json must parse");
    let output = simulate_to_output_json(circuit, 2);
    let text = output_json_to_string(&output).expect("serialization must succeed");

    assert!(text.contains("\"ticks\""));
    assert!(text.contains("\"tick\": 0"));
    assert!(text.contains("\"0,0\": 0"));
    assert!(text.contains("\"1,0\": 1"));
}

#[test]
fn circuit_json_deserializes() {
    let input = r#"
    {
      "wires": []
    }
    "#;

    let parsed: CircuitJson = serde_json::from_str(input).expect("must deserialize");
    assert!(parsed.wires.is_empty());
}

#[test]
fn cells_are_inferred_from_wire_endpoints() {
    let input = r#"
    {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "positive" },
        { "src": [1, 0], "dst": [2, 0], "kind": "negative" }
      ]
    }
    "#;

    let circuit = parse_circuit_json(input).expect("json must parse");
    assert_eq!(circuit.cells().len(), 3);
    assert!(circuit.cells().contains(&crate::circuit::Pos::new(0, 0)));
    assert!(circuit.cells().contains(&crate::circuit::Pos::new(1, 0)));
    assert!(circuit.cells().contains(&crate::circuit::Pos::new(2, 0)));
}

#[test]
fn parse_generators_and_apply_default_loop_false() {
    let input = r#"
    {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "positive" }
      ],
      "input": [
        { "type": "generator", "target": [0, 0], "pattern": "10" }
      ]
    }
    "#;

    let circuit = parse_circuit_json(input).expect("json must parse");
    assert_eq!(circuit.inputs().len(), 1);
    match &circuit.inputs()[0] {
        crate::circuit::Input::Generator(generator) => {
            assert_eq!(generator.target(), crate::circuit::Pos::new(0, 0));
            assert_eq!(generator.pattern(), &[true, false]);
            assert!(!generator.is_loop());
        }
    }
}

#[test]
fn parse_rejects_invalid_generator_pattern_char() {
    let input = r#"
    {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "positive" }
      ],
      "input": [
        { "type": "generator", "target": [0, 0], "pattern": "10x" }
      ]
    }
    "#;

    let err = parse_circuit_json(input).expect_err("must reject invalid pattern character");
    assert!(matches!(
        err,
        crate::base::ParseError::Format(crate::base::FormatError::InvalidPatternChar('x'))
    ));
}

#[test]
fn circuit_json_deserializes_without_input() {
    let input = r#"
    {
      "wires": []
    }
    "#;

    let parsed: CircuitJson = serde_json::from_str(input).expect("must deserialize");
    assert!(parsed.input.is_empty());
}

#[test]
fn legacy_generators_field_is_silently_ignored() {
    let input = r#"
    {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "positive" }
      ],
      "generators": [
        { "target": [0, 0], "pattern": "10" }
      ]
    }
    "#;

    let circuit = parse_circuit_json(input).expect("json must parse");
    assert!(circuit.inputs().is_empty(), "legacy generators must be ignored");
}

#[test]
fn legacy_testers_field_is_silently_ignored() {
    let input = r#"
    {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "positive" }
      ],
      "testers": [
        { "target": [1, 0], "expected": "0" }
      ]
    }
    "#;

    let circuit = parse_circuit_json(input).expect("json must parse");
    assert!(circuit.outputs().is_empty(), "legacy testers must be ignored");
}

#[test]
fn parse_expected_pattern_returns_invalid_expected_pattern_char_error() {
    use crate::parser::json::parse_expected_pattern;

    let err = parse_expected_pattern("10a").expect_err("must reject invalid expected pattern");
    assert!(matches!(
        err,
        crate::base::FormatError::InvalidExpectedPatternChar('a')
    ));
}

#[test]
fn parse_wire_kind_returns_format_error() {
    use crate::parser::json::parse_wire_kind;
    let err = parse_wire_kind("bad").expect_err("must reject unknown kind");
    assert!(matches!(err, crate::base::FormatError::InvalidWireKind(ref s) if s == "bad"));
}

#[test]
fn parse_pattern_returns_invalid_pattern_char_error() {
    use crate::parser::json::parse_pattern;
    let err = parse_pattern("01a").expect_err("must reject invalid pattern char");
    assert!(matches!(
        err,
        crate::base::FormatError::InvalidPatternChar('a')
    ));
}

#[test]
fn parse_pattern_returns_error_for_first_invalid_char() {
    use crate::parser::json::parse_pattern;
    let err = parse_pattern("z10").expect_err("must reject invalid pattern char");
    assert!(matches!(
        err,
        crate::base::FormatError::InvalidPatternChar('z')
    ));
}

// --- Sub-circuit JSON parsing tests ---

#[test]
fn parse_sub_circuit_single_module() {
    // NOT ゲートをサブ回路として定義し、モジュールとして使用
    let input = r#"
    {
      "wires": [],
      "modules": [
        {
          "type": "sub",
          "sub_circuit": "inverter",
          "input": [ [0, 0] ],
          "output": [ [1, 0] ]
        }
      ],
      "subs": {
        "inverter": {
          "wires": [
            { "src": [0, 0], "dst": [1, 0], "kind": "negative" }
          ],
          "sub_input": [ [0, 0] ],
          "sub_output": [ [1, 0] ]
        }
      }
    }
    "#;

    let circuit = parse_circuit_json(input).expect("json must parse");
    assert_eq!(circuit.modules().len(), 1);
}

#[test]
fn parse_sub_circuit_backward_compatible_without_subs() {
    let input = r#"
    {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "negative" }
      ]
    }
    "#;

    let circuit = parse_circuit_json(input).expect("json must parse");
    assert!(circuit.modules().is_empty());
    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();
    assert_eq!(output_cell(&sim, crate::circuit::Pos::new(1, 0)), Some(true));
}

// ---- 未知フィールドは無視される（spec-doc-alignment/01） ----

#[test]
fn unknown_fields_are_ignored_in_every_object() {
    let with_unknown = r#"
    {
      "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "positive", "note": "w" } ],
      "input": [ { "type": "generator", "target": [0, 0], "pattern": "10", "lop": true, "note": 1 } ],
      "output": [ { "type": "tester", "target": [3, 0], "expected": "01", "note": [] } ],
      "modules": [
        { "type": "sub", "sub_circuit": "inv", "input": [ [1, 0] ], "output": [ [3, 0] ], "note": {} }
      ],
      "subs": {
        "inv": {
          "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "negative", "note": "w" } ],
          "sub_input": [ [0, 0] ],
          "sub_output": [ [1, 0] ],
          "input": [ { "type": "generator", "target": [0, 0], "pattern": "1" } ],
          "note": "s"
        }
      },
      "comment": "root"
    }
    "#;
    let without_unknown = r#"
    {
      "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "positive" } ],
      "input": [ { "type": "generator", "target": [0, 0], "pattern": "10" } ],
      "output": [ { "type": "tester", "target": [3, 0], "expected": "01" } ],
      "modules": [
        { "type": "sub", "sub_circuit": "inv", "input": [ [1, 0] ], "output": [ [3, 0] ] }
      ],
      "subs": {
        "inv": {
          "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "negative" } ],
          "sub_input": [ [0, 0] ],
          "sub_output": [ [1, 0] ]
        }
      }
    }
    "#;

    let a = parse_circuit_json(with_unknown).expect("unknown fields must be ignored");
    let b = parse_circuit_json(without_unknown).expect("json must parse");

    assert_eq!(a.cells(), b.cells());
    assert_eq!(a.inputs(), b.inputs());
    assert_eq!(a.outputs(), b.outputs());
    // 打ち間違えた `lop` は無視され、loop は既定値 false のまま
    assert!(matches!(&a.inputs()[0], crate::circuit::Input::Generator(g) if !g.is_loop()));
    // subs.<name> の input は無視され、サブ回路の本体は同じになる
    assert_eq!(a.modules()[0].def().body().cells(), b.modules()[0].def().body().cells());

    let mut sim_a = SimulatorSimple::new(a);
    let mut sim_b = SimulatorSimple::new(b);
    assert_eq!(sim_a.run_with_snapshots(4), sim_b.run_with_snapshots(4));
}

// ---- サブ回路参照の検証（spec-doc-alignment/02） ----

#[test]
fn nested_missing_sub_reports_not_found_not_cycle() {
    let input = r#"
    {
      "wires": [],
      "subs": {
        "a": {
          "wires": [],
          "sub_input": [ [0, 0] ],
          "sub_output": [ [1, 0] ],
          "modules": [
            { "type": "sub", "sub_circuit": "b", "input": [ [0, 0] ], "output": [ [1, 0] ] }
          ]
        }
      }
    }
    "#;

    let err = parse_circuit_json(input).expect_err("must reject missing nested sub-circuit");
    assert!(matches!(err, crate::base::ParseError::InSubCircuit { ref name, .. } if name == "a"));
    assert!(matches!(
        err.innermost(),
        crate::base::ParseError::SubCircuitNotFound(name) if name == "b"
    ));
    assert_eq!(err.to_string(), "in sub-circuit 'a': sub-circuit not found: b");
}

fn sub_with_deps(deps: &[&str]) -> String {
    let modules = deps
        .iter()
        .map(|d| {
            format!(
                r#"{{ "type": "sub", "sub_circuit": "{d}", "input": [ [0, 0] ], "output": [ [1, 0] ] }}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"{{ "wires": [], "sub_input": [ [0, 0] ], "sub_output": [ [1, 0] ], "modules": [ {modules} ] }}"#
    )
}

#[test]
fn circular_dependency_lists_only_cycle_path() {
    // a <-> b の循環と、a に依存する c（c は循環の当事者ではない）
    let input = format!(
        r#"{{ "wires": [], "subs": {{ "a": {}, "b": {}, "c": {} }} }}"#,
        sub_with_deps(&["b"]),
        sub_with_deps(&["a"]),
        sub_with_deps(&["a"]),
    );

    let err = parse_circuit_json(&input).expect_err("must reject circular dependency");
    assert!(
        matches!(err, crate::base::ParseError::CircularDependency(ref path) if path == "a -> b -> a"),
        "unexpected error: {err}"
    );
}

#[test]
fn circular_dependency_starting_outside_cycle_is_trimmed() {
    // a は循環 b <-> c に依存するだけ。名前最小の a から辿っても、循環部分だけを報告する
    let input = format!(
        r#"{{ "wires": [], "subs": {{ "a": {}, "b": {}, "c": {} }} }}"#,
        sub_with_deps(&["b"]),
        sub_with_deps(&["c"]),
        sub_with_deps(&["b"]),
    );

    let err = parse_circuit_json(&input).expect_err("must reject circular dependency");
    assert!(
        matches!(err, crate::base::ParseError::CircularDependency(ref path) if path == "b -> c -> b"),
        "unexpected error: {err}"
    );
}

#[test]
fn self_referencing_sub_reports_self_cycle() {
    let input = format!(r#"{{ "wires": [], "subs": {{ "a": {} }} }}"#, sub_with_deps(&["a"]));

    let err = parse_circuit_json(&input).expect_err("must reject self reference");
    assert!(
        matches!(err, crate::base::ParseError::CircularDependency(ref path) if path == "a -> a"),
        "unexpected error: {err}"
    );
}

#[test]
fn unknown_module_type_is_reported() {
    let input = r#"
    {
      "wires": [],
      "modules": [ { "type": "foo", "sub_circuit": "inv", "input": [ [0, 0] ], "output": [ [1, 0] ] } ],
      "subs": {}
    }
    "#;

    let err = parse_circuit_json(input).expect_err("must reject unknown module type");
    assert!(matches!(err, crate::base::ParseError::UnknownModuleType(ref t) if t == "foo"));
}

#[test]
fn missing_sub_circuit_field_is_reported() {
    let input = r#"
    {
      "wires": [],
      "modules": [ { "type": "sub", "sub_circut": "inv", "input": [ [0, 0] ], "output": [ [1, 0] ] } ],
      "subs": {}
    }
    "#;

    let err = parse_circuit_json(input).expect_err("must reject missing sub_circuit");
    assert!(matches!(err, crate::base::ParseError::MissingSubCircuitField));
}

#[test]
fn error_in_unused_sub_is_wrapped_with_its_name() {
    let input = r#"
    {
      "wires": [],
      "subs": {
        "bad": {
          "wires": [ { "src": [0, 0], "dst": [0, 0], "kind": "positive" } ],
          "sub_input": [],
          "sub_output": []
        }
      }
    }
    "#;

    let err = parse_circuit_json(input).expect_err("unused definitions must be validated too");
    assert!(err.to_string().starts_with("in sub-circuit 'bad': self-loop"), "{err}");
    assert!(matches!(
        err.innermost(),
        crate::base::ParseError::Circuit(crate::base::CircuitError::SelfLoop { .. })
    ));
}

#[test]
fn sub_output_before_sub_input_reports_columns() {
    let input = r#"
    {
      "wires": [],
      "subs": {
        "bad": { "wires": [], "sub_input": [ [2, 0] ], "sub_output": [ [1, 0] ] }
      }
    }
    "#;

    let err = parse_circuit_json(input).expect_err("must reject sub_output before sub_input");
    assert!(matches!(err, crate::base::ParseError::InSubCircuit { ref name, .. } if name == "bad"));
    assert_eq!(
        err.to_string(),
        "in sub-circuit 'bad': sub_output column x (1) must be greater than sub_input column x (2)"
    );
    assert!(matches!(
        err.innermost(),
        crate::base::ParseError::Circuit(crate::base::CircuitError::SubOutputBeforeSubInput {
            in_x: 2,
            out_x: 1
        })
    ));
}

#[test]
fn documented_generator_tester_example_passes_verification() {
    // docs/spec/circuit-json.md「generator・tester の例」と同じ JSON（変更時は両方を揃えること）
    let input = r#"
    {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "negative" }
      ],
      "input": [
        { "type": "generator", "target": [0, 0], "pattern": "01" }
      ],
      "output": [
        { "type": "tester", "target": [1, 0], "expected": "10" }
      ]
    }
    "#;

    let circuit = parse_circuit_json(input).expect("json must parse");
    let mut sim = SimulatorSimple::new(circuit);
    // expected は 2 文字なので tick 0〜1 を検証する
    let mismatches = sim.run_with_verification(2);
    assert!(mismatches.is_empty(), "{mismatches:?}");
}

// ---- 複数の定義に誤りがある場合、名前が最小の定義のエラーが報告される ----

#[test]
fn ref_errors_in_multiple_subs_report_smallest_name_first() {
    let input = format!(
        r#"{{ "wires": [], "subs": {{ "b": {}, "a": {} }} }}"#,
        sub_with_deps(&["missing_b"]),
        sub_with_deps(&["missing_a"]),
    );

    let err = parse_circuit_json(&input).expect_err("must reject missing references");
    assert_eq!(err.to_string(), "in sub-circuit 'a': sub-circuit not found: missing_a");
}

#[test]
fn build_errors_in_multiple_subs_report_smallest_name_first() {
    let bad = r#"{ "wires": [ { "src": [0, 0], "dst": [0, 0], "kind": "positive" } ], "sub_input": [], "sub_output": [] }"#;
    let input = format!(r#"{{ "wires": [], "subs": {{ "b": {bad}, "a": {bad} }} }}"#);

    let err = parse_circuit_json(&input).expect_err("must reject self-loop");
    assert!(err.to_string().starts_with("in sub-circuit 'a': self-loop"), "{err}");
}

// ---- 展開サイズの上限（sub-circuit-flatten/08） ----

/// spec-review 02: 修正前は 1 段 1 モジュールの 10000 段の連鎖で、定義のコピーと
/// シミュレータ構築の再帰が stack overflow で abort していた。
/// 定義の構築時に深さの上限で止まり、`nesting-depth-limit-exceeded` になる。
/// （リソースにすると JSON が 1MB を超えるので、ここで組み立てる）
#[test]
fn ten_thousand_level_chain_reports_depth_limit_instead_of_overflow() {
    const LEVELS: usize = 10_000;
    let mut subs = vec![r#""c0": { "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "negative" } ], "sub_input": [[0, 0]], "sub_output": [[1, 0]] }"#.to_string()];
    for k in 1..LEVELS {
        subs.push(format!(
            r#""c{k}": {{ "wires": [], "sub_input": [[0, 0]], "sub_output": [[1, 0]], "modules": [ {{ "type": "sub", "sub_circuit": "c{}", "input": [[0, 0]], "output": [[1, 0]] }} ] }}"#,
            k - 1
        ));
    }
    let input = format!(
        r#"{{ "wires": [], "modules": [ {{ "type": "sub", "sub_circuit": "c{}", "input": [[0, 0]], "output": [[1, 0]] }} ], "subs": {{ {} }} }}"#,
        LEVELS - 1,
        subs.join(", ")
    );

    let err = parse_circuit_json(&input).expect_err("must reject too deep nesting");
    let info = err.info();
    assert_eq!(info.code, "nesting-depth-limit-exceeded");
    assert_eq!(info.sub_circuit_path, vec!["c64".to_string()]);
}
