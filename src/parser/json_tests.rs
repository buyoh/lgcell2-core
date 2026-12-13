use crate::parser::json::parse_circuit_json;
use crate::parser::schema::CircuitJson;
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
      "components": [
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
        other => panic!("expected generator, got {other:?}"),
    }
}

#[test]
fn parse_rejects_invalid_generator_pattern_char() {
    let input = r#"
    {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "positive" }
      ],
      "components": [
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
fn circuit_json_deserializes_without_components() {
    let input = r#"
    {
      "wires": []
    }
    "#;

    let parsed: CircuitJson = serde_json::from_str(input).expect("must deserialize");
    assert!(parsed.components.is_empty());
    assert!(parsed.defs.is_empty());
}

/// 旧 WASM 型付き入力（`generators` / `sub_circuits`）とさらに古い回路 JSON（`generators` / `testers`）の
/// フィールドは、黙って無視せず json エラーにする（未移行の呼び出し元が入力のない回路を作らないため）。
#[test]
fn legacy_component_and_wasm_fields_are_rejected() {
    for (field, replacement) in [
        ("generators", "components"),
        ("testers", "components"),
        ("sub_circuits", "defs"),
    ] {
        let input = format!(r#"{{ "wires": [], "{field}": [] }}"#);
        let err = parse_circuit_json(&input).expect_err("legacy field must be rejected");
        assert_eq!(err.code(), "json");
        assert!(
            err.to_string().contains(&format!(
                "legacy schema field '{field}' is not supported; use '{replacement}'"
            )),
            "{err}"
        );
    }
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
          "def": "inverter",
          "in": [ [0, 0] ],
          "out": [ [1, 0] ]
        }
      ],
      "defs": {
        "inverter": {
          "wires": [
            { "src": [0, 0], "dst": [1, 0], "kind": "negative" }
          ],
          "in": [ [0, 0] ],
          "out": [ [1, 0] ]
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
    assert_eq!(
        output_cell(&sim, crate::circuit::Pos::new(1, 0)),
        Some(true)
    );
}

// ---- 未知フィールドは無視される（spec-doc-alignment/01） ----

/// 定義の `components` は以前は未知のフィールドとして無視していたが、UI コンポーネント
/// （ui-components）で意味を持つようになったので、ここでは扱わない
/// （定義の中の generator の拒否は resources/tests/parse_error/def_generator_component）。
#[test]
fn unknown_fields_are_ignored_in_every_object() {
    let with_unknown = r#"
    {
      "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "positive", "note": "w" } ],
      "components": [
        { "type": "generator", "target": [0, 0], "pattern": "10", "lop": true, "note": 1 },
        { "type": "tester", "target": [3, 0], "expected": "01", "note": [] }
      ],
      "modules": [
        { "def": "inv", "in": [ [1, 0] ], "out": [ [3, 0] ], "note": {} }
      ],
      "defs": {
        "inv": {
          "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "negative", "note": "w" } ],
          "in": [ [0, 0] ],
          "out": [ [1, 0] ],
          "note": "s"
        }
      },
      "comment": "root"
    }
    "#;
    let without_unknown = r#"
    {
      "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "positive" } ],
      "components": [
        { "type": "generator", "target": [0, 0], "pattern": "10" },
        { "type": "tester", "target": [3, 0], "expected": "01" }
      ],
      "modules": [
        { "def": "inv", "in": [ [1, 0] ], "out": [ [3, 0] ] }
      ],
      "defs": {
        "inv": {
          "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "negative" } ],
          "in": [ [0, 0] ],
          "out": [ [1, 0] ]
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
    // 定義の未知のフィールド（note）は無視され、定義の本体は同じになる
    assert_eq!(
        a.modules()[0].def().body().cells(),
        b.modules()[0].def().body().cells()
    );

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
      "defs": {
        "a": {
          "wires": [],
          "in": [ [0, 0] ],
          "out": [ [1, 0] ],
          "modules": [
            { "def": "b", "in": [ [0, 0] ], "out": [ [1, 0] ] }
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
    assert_eq!(
        err.to_string(),
        "in sub-circuit 'a': definition not found: b"
    );
}

fn sub_with_deps(deps: &[&str]) -> String {
    let modules = deps
        .iter()
        .map(|d| format!(r#"{{ "def": "{d}", "in": [ [0, 0] ], "out": [ [1, 0] ] }}"#))
        .collect::<Vec<_>>()
        .join(",");
    format!(r#"{{ "wires": [], "in": [ [0, 0] ], "out": [ [1, 0] ], "modules": [ {modules} ] }}"#)
}

#[test]
fn circular_dependency_lists_only_cycle_path() {
    // a <-> b の循環と、a に依存する c（c は循環の当事者ではない）
    let input = format!(
        r#"{{ "wires": [], "defs": {{ "a": {}, "b": {}, "c": {} }} }}"#,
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
        r#"{{ "wires": [], "defs": {{ "a": {}, "b": {}, "c": {} }} }}"#,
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
    let input = format!(
        r#"{{ "wires": [], "defs": {{ "a": {} }} }}"#,
        sub_with_deps(&["a"])
    );

    let err = parse_circuit_json(&input).expect_err("must reject self reference");
    assert!(
        matches!(err, crate::base::ParseError::CircularDependency(ref path) if path == "a -> a"),
        "unexpected error: {err}"
    );
}

/// 構築に失敗する定義（自己ループのワイヤを持つ）。依存先 `deps` をモジュールに持つ。
fn bad_sub_with_deps(deps: &[&str]) -> String {
    let modules = deps
        .iter()
        .map(|d| format!(r#"{{ "def": "{d}", "in": [ [0, 1] ], "out": [ [1, 1] ] }}"#))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"{{ "wires": [ {{ "src": [5, 5], "dst": [5, 5], "kind": "positive" }} ], "in": [ [0, 0] ], "out": [ [1, 0] ], "modules": [ {modules} ] }}"#
    )
}

#[test]
fn defs_are_built_in_dependency_order_with_smallest_name_first() {
    // a は c に依存し、c と d は依存なし。依存のない c・d のうち c を先に構築したあと、
    // 構築可能になった a と d では名前が小さい a を先に構築する。a と d はどちらも失敗するので、
    // 報告されるのは先に構築した a のエラー（code-review-2026-12-12/13 の書き換えで順序を保つ）
    let input = format!(
        r#"{{ "wires": [], "defs": {{ "a": {}, "c": {}, "d": {} }} }}"#,
        bad_sub_with_deps(&["c"]),
        sub_with_deps(&[]),
        bad_sub_with_deps(&[]),
    );

    let err = parse_circuit_json(&input).expect_err("must reject bad definitions");
    assert!(
        matches!(err, crate::base::ParseError::InSubCircuit { ref name, .. } if name == "a"),
        "unexpected error: {err}"
    );
}

#[test]
fn defs_with_duplicate_module_refs_are_sorted_once() {
    // 同じ定義を複数回参照しても、依存の数は 1 と数える（重複した辺で in_degree が負にならない）
    let b = r#"{ "wires": [], "in": [ [0, 0], [0, 1] ], "out": [ [1, 0], [1, 1] ], "modules": [
        { "def": "a", "in": [ [0, 0] ], "out": [ [1, 0] ] },
        { "def": "a", "in": [ [0, 1] ], "out": [ [1, 1] ] }
    ] }"#;
    let input = format!(
        r#"{{ "wires": [], "defs": {{ "a": {}, "b": {b} }} }}"#,
        sub_with_deps(&[]),
    );

    parse_circuit_json(&input).expect("duplicate references must be accepted");
}

#[test]
fn many_independent_defs_are_sorted_in_linear_time() {
    // Bug fix (code-review-2026-12-12/13): 以前のトポロジカルソートは定義数の二乗の時間がかかり、
    // 独立した定義を 20,000 個並べると debug ビルドで約 5 秒かかった（今は約 0.1 秒）。
    // 時間は検証せず、テストの実行時間の増加で退行に気づけるようにする
    let count = 20_000;
    let defs = (0..count)
        .map(|i| format!(r#""s{i}": {}"#, sub_with_deps(&[])))
        .collect::<Vec<_>>()
        .join(",");
    let input = format!(r#"{{ "wires": [], "defs": {{ {defs} }} }}"#);

    parse_circuit_json(&input).expect("independent definitions must parse");
}

#[test]
fn error_in_unused_sub_is_wrapped_with_its_name() {
    let input = r#"
    {
      "wires": [],
      "defs": {
        "bad": {
          "wires": [ { "src": [0, 0], "dst": [0, 0], "kind": "positive" } ],
          "in": [],
          "out": []
        }
      }
    }
    "#;

    let err = parse_circuit_json(input).expect_err("unused definitions must be validated too");
    assert!(
        err.to_string()
            .starts_with("in sub-circuit 'bad': self-loop"),
        "{err}"
    );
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
      "defs": {
        "bad": { "wires": [], "in": [ [2, 0] ], "out": [ [1, 0] ] }
      }
    }
    "#;

    let err = parse_circuit_json(input).expect_err("must reject sub_output before sub_input");
    assert!(matches!(err, crate::base::ParseError::InSubCircuit { ref name, .. } if name == "bad"));
    assert_eq!(
        err.to_string(),
        "in sub-circuit 'bad': definition output column x (1) must be greater than definition input column x (2)"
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
      "components": [
        { "type": "generator", "target": [0, 0], "pattern": "01" },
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
        r#"{{ "wires": [], "defs": {{ "b": {}, "a": {} }} }}"#,
        sub_with_deps(&["missing_b"]),
        sub_with_deps(&["missing_a"]),
    );

    let err = parse_circuit_json(&input).expect_err("must reject missing references");
    assert_eq!(
        err.to_string(),
        "in sub-circuit 'a': definition not found: missing_a"
    );
}

#[test]
fn build_errors_in_multiple_subs_report_smallest_name_first() {
    let bad = r#"{ "wires": [ { "src": [0, 0], "dst": [0, 0], "kind": "positive" } ], "in": [], "out": [] }"#;
    let input = format!(r#"{{ "wires": [], "defs": {{ "b": {bad}, "a": {bad} }} }}"#);

    let err = parse_circuit_json(&input).expect_err("must reject self-loop");
    assert!(
        err.to_string().starts_with("in sub-circuit 'a': self-loop"),
        "{err}"
    );
}

// ---- 展開サイズの上限（sub-circuit-flatten/08） ----

/// spec-review 02: 修正前は 1 段 1 モジュールの 10000 段の連鎖で、定義のコピーと
/// シミュレータ構築の再帰が stack overflow で abort していた。
/// 定義の構築時に深さの上限で止まり、`nesting-depth-limit-exceeded` になる。
/// （リソースにすると JSON が 1MB を超えるので、ここで組み立てる）
#[test]
fn ten_thousand_level_chain_reports_depth_limit_instead_of_overflow() {
    const LEVELS: usize = 10_000;
    let mut subs = vec![r#""c0": { "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "negative" } ], "in": [[0, 0]], "out": [[1, 0]] }"#.to_string()];
    for k in 1..LEVELS {
        subs.push(format!(
            r#""c{k}": {{ "wires": [], "in": [[0, 0]], "out": [[1, 0]], "modules": [ {{ "def": "c{}", "in": [[0, 0]], "out": [[1, 0]] }} ] }}"#,
            k - 1
        ));
    }
    let input = format!(
        r#"{{ "wires": [], "modules": [ {{ "def": "c{}", "in": [[0, 0]], "out": [[1, 0]] }} ], "defs": {{ {} }} }}"#,
        LEVELS - 1,
        subs.join(", ")
    );

    let err = parse_circuit_json(&input).expect_err("must reject too deep nesting");
    let info = err.info();
    assert_eq!(info.code, "nesting-depth-limit-exceeded");
    assert_eq!(info.sub_circuit_path, vec!["c64".to_string()]);
}
