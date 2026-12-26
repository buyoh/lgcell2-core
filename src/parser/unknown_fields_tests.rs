use super::find_unknown_fields;

fn paths(json: &str) -> Vec<String> {
    find_unknown_fields(json)
        .expect("readable as JSON")
        .into_iter()
        .map(|field| field.path)
        .collect()
}

/// 入れ子のオブジェクトの種類ごとに、1 つずつ打ち間違いを置く。
#[test]
fn unknown_fields_are_found_in_every_kind_of_object() {
    let json = r#"{
        "componets": [],
        "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "positive" }, { "knd": "positive" }],
        "components": [
            { "type": "generator", "target": [0, 0], "pattern": "1", "expected": "1" },
            { "type": "tester", "target": [1, 0], "expected": "1", "pattern": "1" },
            { "type": "clock", "target": [5, 0], "intervl": "1" }
        ],
        "modules": [{ "def": "d", "in": [], "out": [], "nme": "m" }],
        "defs": {
            "d": {
                "wires": [{ "source": [0, 0] }],
                "modules": [{ "df": "e" }],
                "components": [{ "type": "toggle_btn", "loop": true }],
                "consoles": [{ "nested": 1 }]
            }
        },
        "consoles": [{
            "name": "c",
            "view_port": [1, 1],
            "components": [
                { "type": "button", "region": {} },
                { "type": "window", "region": { "min": [0, 0], "mx": [1, 1] } }
            ]
        }]
    }"#;
    let mut found = paths(json);
    found.sort();
    assert_eq!(
        found,
        [
            "$.components[0].expected",
            "$.components[1].pattern",
            "$.components[2].intervl",
            "$.componets",
            "$.consoles[0].components[0].region",
            "$.consoles[0].components[1].region.mx",
            "$.consoles[0].view_port",
            r#"$.defs["d"].components[0].loop"#,
            r#"$.defs["d"].consoles"#,
            r#"$.defs["d"].modules[0].df"#,
            r#"$.defs["d"].wires[0].source"#,
            "$.modules[0].nme",
            "$.wires[1].knd",
        ]
    );
}

/// 解析でエラーになるもの（旧スキーマのフィールド、未知の type、型の誤り）は報告しない。
#[test]
fn what_the_parser_rejects_is_not_reported() {
    for json in [
        r#"{ "wires": [], "input": 1, "output": 1, "subs": 1, "generators": 1, "testers": 1, "sub_circuits": 1 }"#,
        r#"{ "modules": [{ "type": 1, "sub_circuit": 1, "input": 1, "output": 1 }] }"#,
        r#"{ "defs": { "d": { "sub_input": 1, "sub_output": 1 } } }"#,
        r#"{ "components": [{ "type": "generater", "x": 1 }, { "x": 1 }, { "type": 1, "x": 1 }, 1] }"#,
        r#"{ "wires": { "x": 1 }, "defs": [{ "x": 1 }], "consoles": null }"#,
        r#"[{ "x": 1 }]"#,
    ] {
        assert_eq!(paths(json), [""; 0], "{json}");
    }
}

/// 識別子として書けない名前は、JSON の文字列で表す。
#[test]
fn names_that_are_not_identifiers_are_quoted() {
    let json = r#"{ "a b": 1, "0a": 1, "": 1, "defs": { "x\"y": { "z": 1 } } }"#;
    let mut found = paths(json);
    found.sort();
    assert_eq!(
        found,
        [
            r#"$.defs["x\"y"].z"#,
            r#"$[""]"#,
            r#"$["0a"]"#,
            r#"$["a b"]"#
        ]
    );
}

/// 未知のフィールドの値を読めないだけの JSON は、回路としては読める。検出の失敗を「なし」と混同しない。
#[test]
fn unreadable_values_are_errors_even_if_the_circuit_parses() {
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    for value in ["1e999", r#""\ud800""#, &deep] {
        let json = format!(r#"{{ "wires": [], "componets": 1, "x": {value} }}"#);
        assert!(
            crate::parser::json::parse_circuit_json(&json).is_ok(),
            "{value}"
        );
        assert!(find_unknown_fields(&json).is_err(), "{value}");
    }
}

/// 長い名前は省略する（場所の長さに上限を付ける）。
#[test]
fn long_names_are_abbreviated() {
    let (just, long) = ("あ".repeat(100), "あ".repeat(101));
    let json = format!(
        r#"{{ "{long}": 1, "defs": {{ "{just}": {{ "x": 1 }}, "{long}": {{ "x": 1 }} }} }}"#
    );
    let mut found = paths(&json);
    found.sort();
    let mut expected = [
        format!(r#"$["{just}…"]"#),
        format!(r#"$.defs["{just}"].x"#),
        format!(r#"$.defs["{just}…"].x"#),
    ];
    expected.sort();
    assert_eq!(found, expected);
}
