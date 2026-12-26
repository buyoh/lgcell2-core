//! 回路 JSON の読み込みの入口: 文字列 → `CircuitJson` → `Circuit`。
//!
//! 要素の変換は `convert`、定義の解決は `defs` が行う。

use crate::base::ParseError;
use crate::circuit::{
    Button, ButtonKind, CellColor3Light, CellLight, Circuit, CircuitBuilder, Clock,
    ExpansionLimits, Generator, Input, Output, RandomInput, Tester, Wire,
};
use crate::parser::console::consoles_from_json;
use crate::parser::convert::{parse_expected_pattern, parse_pattern, to_pos};
use crate::parser::defs::{build_defs, build_module, validate_module_refs};
use crate::parser::schema::{CircuitJson, ComponentJson};

impl TryFrom<CircuitJson> for Circuit {
    type Error = ParseError;

    /// 展開サイズの上限は `ExpansionLimits::DEFAULT` を使う。
    fn try_from(value: CircuitJson) -> Result<Self, Self::Error> {
        circuit_from_json(value, &ExpansionLimits::DEFAULT)
    }
}

/// 回路 JSON モデルから回路を構築する。展開サイズは `limits`（と `ExpansionLimits::DEFAULT`）で判定する。
///
/// `limits` は `ExpansionLimits::lowered` で作った、DEFAULT 以下の上限を想定する。
/// 定義はそれぞれ構築直後に、ルートは構築後に判定する。
pub fn circuit_from_json(
    value: CircuitJson,
    limits: &ExpansionLimits,
) -> Result<Circuit, ParseError> {
    // 全モジュールの参照先を、トポロジカルソートより前に検証する
    // 部分的な move（CircuitJson は Drop を持たないので、ほかのフィールドはそのまま使える）
    let consoles = value.consoles;
    validate_module_refs(&value.modules, &value.defs)?;
    let defs = build_defs(&value.defs, limits)?;

    let mut builder = CircuitBuilder::new();

    for wire in &value.wires {
        let wire = Wire::try_from(wire)?;
        builder.add_wire(wire.src, wire.dst, wire.kind);
    }

    for component in value.components {
        match component {
            ComponentJson::Generator {
                target,
                pattern,
                is_loop,
            } => {
                let target = to_pos(target);
                let pattern = parse_pattern(&pattern, target)?;
                builder.add_input(Input::Generator(Generator::new(target, pattern, is_loop)?));
            }
            ComponentJson::Tester {
                target,
                expected,
                is_loop,
                instance,
            } => {
                let target = to_pos(target);
                let instance = instance.unwrap_or_default();
                let expected = parse_expected_pattern(&expected, target, &instance)?;
                let tester = Tester::in_instance(instance, target, expected, is_loop)?;
                builder.add_output(Output::Tester(tester));
            }
            ComponentJson::ToggleBtn { target, .. } => {
                builder.add_input(Input::Button(Button::new(
                    ButtonKind::Toggle,
                    to_pos(target),
                )));
            }
            ComponentJson::PulseBtn { target, .. } => {
                builder.add_input(Input::Button(Button::new(
                    ButtonKind::Pulse,
                    to_pos(target),
                )));
            }
            ComponentJson::PushBtn { target, .. } => {
                builder.add_input(Input::Button(Button::new(ButtonKind::Push, to_pos(target))));
            }
            ComponentJson::CellLight { target, .. } => {
                builder.add_output(Output::CellLight(CellLight::new(to_pos(target))));
            }
            ComponentJson::RandIn { target, .. } => {
                builder.add_input(Input::Random(RandomInput::new(to_pos(target))));
            }
            ComponentJson::Clock {
                target, interval, ..
            } => {
                builder.add_input(Input::Clock(Clock::new(to_pos(target), interval.into())));
            }
            ComponentJson::CellColor3Light { target, .. } => {
                builder.add_output(Output::CellColor3Light(CellColor3Light::new(to_pos(
                    target,
                ))?));
            }
        }
    }

    for module_json in &value.modules {
        builder.add_module(build_module(module_json, &defs)?);
    }

    let circuit = builder.build()?;
    limits.check(circuit.body().expanded())?;
    // エラーの報告順は、回路 → コンソールの名前 → 名前の一意性 → コンソールの幾何 → コンソールの参照
    let circuit = circuit.with_consoles(consoles_from_json(consoles)?)?;
    Ok(circuit)
}

/// 文字列 JSON から回路を読み込む。展開サイズの上限は `ExpansionLimits::DEFAULT`。
pub fn parse_circuit_json(input: &str) -> Result<Circuit, ParseError> {
    parse_circuit_json_with_limits(input, &ExpansionLimits::DEFAULT)
}

/// 文字列 JSON から回路を読み込む。展開サイズは `limits` で判定する（[`circuit_from_json`]）。
pub fn parse_circuit_json_with_limits(
    input: &str,
    limits: &ExpansionLimits,
) -> Result<Circuit, ParseError> {
    let parsed = serde_json::from_str::<CircuitJson>(input)?;
    circuit_from_json(parsed, limits)
}

#[cfg(test)]
#[path = "json_tests.rs"]
mod json_tests;
