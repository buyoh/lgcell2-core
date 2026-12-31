use std::collections::HashSet;

use crate::base::{
    CircuitError, ErrorInfo, ExpansionKind, FormatError, InstanceReferrer, JsonError, ParseError,
    Pos, ScenarioError, SimulationError,
};

fn p() -> Pos {
    Pos::new(1, 2)
}

/// 全 variant のエラーコードを固定する。コードは互換性の対象なので、
/// このテストを変更する場合は利用者への影響を確認すること。
fn all_codes() -> Vec<(&'static str, &'static str)> {
    let circuit = [
        (CircuitError::SelfLoop { src: p(), dst: p() }, "self-loop"),
        (CircuitError::WireSrcNotFound(p()), "wire-src-not-found"),
        (CircuitError::WireDstNotFound(p()), "wire-dst-not-found"),
        (
            CircuitError::DuplicateWire { src: p(), dst: p() },
            "duplicate-wire",
        ),
        (
            CircuitError::WireDelayMismatch {
                src: p(),
                dst: p(),
                declared: true,
            },
            "wire-delay-mismatch",
        ),
        (
            CircuitError::InputTargetHasIncomingWires(p()),
            "input-target-has-incoming-wires",
        ),
        (
            CircuitError::DuplicateInputTarget(p()),
            "duplicate-input-target",
        ),
        (
            CircuitError::EmptyGeneratorPattern(p()),
            "empty-generator-pattern",
        ),
        (
            CircuitError::DuplicateOutputTarget(p()),
            "duplicate-output-target",
        ),
        (
            CircuitError::EmptyTesterPattern {
                pos: p(),
                instance: String::new(),
            },
            "empty-tester-pattern",
        ),
        (
            CircuitError::ModuleOutputHasIncomingWires(p()),
            "module-output-has-incoming-wires",
        ),
        (
            CircuitError::DuplicateModuleOutput(p()),
            "duplicate-module-output",
        ),
        (
            CircuitError::ModuleOutputIsInputTarget(p()),
            "module-output-is-input-target",
        ),
        (
            CircuitError::ModuleOutputBeforeInput {
                in_x: 0,
                out_x: 0,
                def: "d".into(),
                pos: p(),
            },
            "module-output-before-input",
        ),
        (CircuitError::InvalidPortColumn(p()), "port-column-invalid"),
        (
            CircuitError::SubInputCountMismatch {
                expected: 1,
                actual: 2,
                def: "d".into(),
                pos: Some(p()),
            },
            "sub-input-count-mismatch",
        ),
        (
            CircuitError::SubOutputCountMismatch {
                expected: 1,
                actual: 2,
                def: "d".into(),
                pos: Some(p()),
            },
            "sub-output-count-mismatch",
        ),
        (
            CircuitError::SubOutputBeforeSubInput { in_x: 0, out_x: 0 },
            "sub-output-before-sub-input",
        ),
        (
            CircuitError::SubInputHasIncomingWires(p()),
            "sub-input-has-incoming-wires",
        ),
        (
            CircuitError::SubCellOutsideBand(p()),
            "sub-cell-outside-band",
        ),
        (
            CircuitError::ModulePortEmpty {
                def: "d".into(),
                pos: None,
            },
            "module-port-empty",
        ),
        (CircuitError::PortCellNotFound(p()), "port-cell-not-found"),
        (
            CircuitError::ExpansionLimitExceeded {
                kind: ExpansionKind::Cells,
                limit: 1,
                actual: 2,
            },
            "expansion-limit-exceeded",
        ),
        (
            CircuitError::NestingDepthLimitExceeded { limit: 1 },
            "nesting-depth-limit-exceeded",
        ),
        (
            CircuitError::InvalidModuleName {
                name: "a/b".into(),
                def: "d".into(),
                pos: p(),
            },
            "invalid-module-name",
        ),
        (
            CircuitError::DuplicateModuleName {
                name: "a".into(),
                def: "d".into(),
                pos: p(),
            },
            "duplicate-module-name",
        ),
        (
            CircuitError::InstanceNotFound {
                instance: "a".into(),
                referrer: InstanceReferrer::Tester { target: p() },
            },
            "instance-not-found",
        ),
        (
            CircuitError::DuplicateInstanceOutputTarget {
                instance: "a".into(),
                pos: p(),
            },
            "duplicate-instance-output-target",
        ),
        (
            CircuitError::InstanceCellNotFound {
                instance: "a".into(),
                pos: p(),
            },
            "instance-cell-not-found",
        ),
        (CircuitError::ButtonOnDefPort(p()), "button-on-def-port"),
        (
            CircuitError::ComponentTargetNotFound(p()),
            "component-target-not-found",
        ),
        (
            CircuitError::UnnamedInstanceWithUiComponent {
                def: "d".into(),
                pos: p(),
            },
            "unnamed-instance-with-ui-component",
        ),
        (
            CircuitError::RandomInputOnDefPort(p()),
            "random-input-on-def-port",
        ),
        (CircuitError::ClockOnDefPort(p()), "clock-on-def-port"),
        (
            CircuitError::ColorLightOutOfRange(p()),
            "color-light-out-of-range",
        ),
        (
            CircuitError::DisplayFootprintOverlap(p()),
            "display-footprint-overlap",
        ),
        (
            CircuitError::ColorLightBlankOccupied(p()),
            "color-light-blank-occupied",
        ),
        (
            CircuitError::InvalidConsoleViewport {
                console: "c".into(),
            },
            "invalid-console-viewport",
        ),
        (
            CircuitError::InvalidConsoleComponentRect {
                console: "c".into(),
                index: 0,
            },
            "invalid-console-component-rect",
        ),
        (
            CircuitError::ConsoleComponentOutOfViewport {
                console: "c".into(),
                index: 0,
            },
            "console-component-out-of-viewport",
        ),
        (
            CircuitError::InvalidConsoleWindowRegion {
                console: "c".into(),
                index: 0,
            },
            "invalid-console-window-region",
        ),
        (
            CircuitError::ConsoleTargetNotButton {
                console: "c".into(),
                index: 0,
                instance: String::new(),
                pos: p(),
            },
            "console-target-not-button",
        ),
        (
            CircuitError::ConsoleTargetNotLight {
                console: "c".into(),
                index: 0,
                instance: String::new(),
                pos: p(),
            },
            "console-target-not-light",
        ),
        (
            CircuitError::ConsoleButtonLightNotLight {
                console: "c".into(),
                index: 0,
                instance: String::new(),
                pos: p(),
            },
            "console-button-light-not-light",
        ),
        (
            CircuitError::InvalidConsoleName(String::new()),
            "invalid-console-name",
        ),
        (
            CircuitError::DuplicateConsoleName("c".into()),
            "duplicate-console-name",
        ),
    ];
    let format = [
        (
            FormatError::InvalidPatternChar {
                ch: 'x',
                index: 0,
                target: p(),
            },
            "invalid-pattern-char",
        ),
        (
            FormatError::InvalidExpectedPatternChar {
                ch: 'y',
                index: 0,
                target: p(),
                instance: String::new(),
            },
            "invalid-expected-pattern-char",
        ),
    ];
    let json_err = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    let parse = [
        (ParseError::from(json_err), "json"),
        (
            ParseError::SubCircuitNotFound {
                name: "a".into(),
                pos: None,
            },
            "sub-circuit-not-found",
        ),
        (
            ParseError::CircularDependency("a -> a".into()),
            "circular-dependency",
        ),
    ];
    let location = || "events[0]".to_string();
    let scenario_json_err = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    // ConsoleComponentNotButton は NotButton と同じコードなので、ここには入れない
    let scenario = [
        (ScenarioError::Json(scenario_json_err), "scenario-json"),
        (
            ScenarioError::InvalidRef {
                location: location(),
                reason: "x",
            },
            "scenario-invalid-ref",
        ),
        (
            ScenarioError::TickOutOfRange {
                location: location(),
                tick: 1,
                ticks: 1,
            },
            "scenario-tick-out-of-range",
        ),
        (
            ScenarioError::UnknownInstance {
                location: location(),
                path: "a".into(),
            },
            "scenario-unknown-instance",
        ),
        (
            ScenarioError::UnknownCell {
                location: location(),
                instance: String::new(),
                pos: p(),
            },
            "scenario-unknown-cell",
        ),
        (
            ScenarioError::NotButton {
                location: location(),
                instance: String::new(),
                pos: p(),
            },
            "scenario-not-button",
        ),
        (
            ScenarioError::NotInput {
                location: location(),
                instance: String::new(),
                pos: p(),
            },
            "scenario-not-input",
        ),
        (
            ScenarioError::UnknownConsole {
                location: location(),
                name: "c".into(),
                index: 0,
            },
            "scenario-unknown-console",
        ),
    ];
    let simulation = [
        (SimulationError::UnknownCell(p()), "unknown-cell"),
        (
            SimulationError::SetCellWhileUpdating(p()),
            "set-cell-while-updating",
        ),
        (
            SimulationError::OutputLimitExceeded { limit_bytes: 0 },
            "output-limit-exceeded",
        ),
        (
            SimulationError::UnknownInstance("a".into()),
            "unknown-instance",
        ),
        (
            SimulationError::NotInteractiveInput {
                instance: String::new(),
                pos: p(),
            },
            "not-interactive-input",
        ),
        (
            SimulationError::NotInputTarget {
                instance: String::new(),
                pos: p(),
            },
            "not-input-target",
        ),
        (
            SimulationError::InvalidTimeAdvance { ms: "-1".into() },
            "invalid-time-advance",
        ),
        (
            SimulationError::InvalidCoordinate {
                x: "0.5".into(),
                y: "0".into(),
            },
            "invalid-coordinate",
        ),
        (
            SimulationError::InvalidMaxSteps("-1".into()),
            "invalid-max-steps",
        ),
    ];
    let other = [(ErrorInfo::output("x").code, "output")];

    let mut result = Vec::new();
    result.extend(circuit.iter().map(|(e, c)| (e.code(), *c)));
    result.extend(format.iter().map(|(e, c)| (e.code(), *c)));
    result.extend(scenario.iter().map(|(e, c)| (e.code(), *c)));
    result.extend(parse.iter().map(|(e, c)| (e.code(), *c)));
    result.extend(simulation.iter().map(|(e, c)| (e.code(), *c)));
    result.extend(other);
    result
}

#[test]
fn every_variant_has_fixed_code() {
    for (actual, expected) in all_codes() {
        assert_eq!(actual, expected);
    }
}

#[test]
fn codes_are_unique() {
    let codes = all_codes();
    let unique: HashSet<_> = codes.iter().map(|(c, _)| *c).collect();
    assert_eq!(unique.len(), codes.len());
}

#[test]
fn info_unwraps_nested_sub_circuits() {
    let inner = ParseError::Circuit(CircuitError::SubInputHasIncomingWires(Pos::new(0, 1)));
    let err = ParseError::in_sub_circuit("outer", ParseError::in_sub_circuit("inner", inner));

    let info = err.info();
    assert_eq!(info.code, "sub-input-has-incoming-wires");
    assert_eq!(info.message, err.to_string());
    assert_eq!(
        info.sub_circuit_path,
        vec!["outer".to_string(), "inner".to_string()]
    );
    assert_eq!(info.pos, Some(Pos::new(0, 1)));
    assert_eq!(info.line, None);
}

#[test]
fn info_of_json_error_has_line_and_column() {
    let json_err = serde_json::from_str::<serde_json::Value>("{\n  \"a\": }").unwrap_err();
    let info = ParseError::from(json_err).info();
    assert_eq!(info.code, "json");
    assert_eq!(info.line, Some(2));
    assert!(info.column.is_some());
    assert_eq!(info.pos, None);
}

#[test]
fn info_of_js_value_error_has_code_json_without_position() {
    let info = ParseError::Json(JsonError::Value("missing field `wires`".into())).info();
    assert_eq!(info.code, "json");
    assert_eq!(info.message, "missing field `wires`");
    assert_eq!((info.line, info.column), (None, None));
}

#[test]
fn info_serializes_pos_as_array() {
    let info = ParseError::Circuit(CircuitError::DuplicateWire {
        src: Pos::new(3, 4),
        dst: Pos::new(5, 6),
    })
    .info();
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!(
        value,
        serde_json::json!({
            "code": "duplicate-wire",
            "message": "duplicate wire is not allowed: src=(3, 4), dst=(5, 6)",
            "sub_circuit_path": [],
            "pos": [3, 4],
            "line": null,
            "column": null,
            "console_name": null,
            "console_component_index": null,
            "scenario_location": null,
        })
    );
}

/// NotInteractiveInput の pos はルート（パスが空）のときだけ。インスタンスのローカル座標は
/// ルートの座標として扱われてしまうので返さない。
#[test]
fn not_interactive_input_has_pos_only_for_root() {
    let root = SimulationError::NotInteractiveInput {
        instance: String::new(),
        pos: p(),
    };
    assert_eq!(root.info().pos, Some(p()));

    let inner = SimulationError::NotInteractiveInput {
        instance: "a".into(),
        pos: p(),
    };
    assert_eq!(inner.info().pos, None);
}

/// コンソールの参照のエラーの pos はルート（instance が空）のときだけ。インスタンスのローカル座標は
/// ルートの座標として扱われてしまうので返さない。メッセージには instance があるときだけパスを付ける。
#[test]
fn console_target_errors_have_pos_only_for_root() {
    let make = |instance: &str| {
        [
            CircuitError::ConsoleTargetNotButton {
                console: "main".into(),
                index: 2,
                instance: instance.into(),
                pos: p(),
            },
            CircuitError::ConsoleTargetNotLight {
                console: "main".into(),
                index: 2,
                instance: instance.into(),
                pos: p(),
            },
            CircuitError::ConsoleButtonLightNotLight {
                console: "main".into(),
                index: 2,
                instance: instance.into(),
                pos: p(),
            },
        ]
    };
    for err in make("") {
        assert_eq!(err.pos(), Some(p()));
        let message = err.to_string();
        assert!(message.starts_with(r#"console "main" "#), "{message}");
        assert!(message.contains("#2 "), "{message}");
        assert!(message.contains("target (1, 2)"), "{message}");
        assert!(!message.contains("in instance"), "{message}");
    }
    for err in make("a/b") {
        assert_eq!(err.pos(), None);
        let message = err.to_string();
        assert!(message.ends_with(r#" in instance "a/b""#), "{message}");
    }
}

/// シナリオのエラーは場所を持ち、pos はルートを指すときだけ持つ。
#[test]
fn scenario_errors_have_location_and_pos_only_for_root() {
    let not_input = |instance: &str| ScenarioError::NotInput {
        location: "events[3]".into(),
        instance: instance.into(),
        pos: p(),
    };
    let root = not_input("").info();
    assert_eq!(root.scenario_location.as_deref(), Some("events[3]"));
    assert_eq!(root.pos, Some(p()));
    assert_eq!(not_input("a").info().pos, None);

    let console = ScenarioError::ConsoleComponentNotButton {
        location: "events[3]".into(),
        name: "c".into(),
        index: 0,
    };
    assert_eq!(console.code(), "scenario-not-button");
}
