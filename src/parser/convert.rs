//! 回路 JSON の要素（ワイヤ、座標、パターン）をドメインの型に変換する。

use crate::base::{CircuitError, FormatError};
use crate::circuit::{ClockInterval, ConsoleLightShape, Pos, Wire, WireKind};
use crate::parser::schema::{ClockIntervalJson, ConsoleLightShapeJson, WireJson, WireKindJson};

impl From<WireKindJson> for WireKind {
    fn from(kind: WireKindJson) -> Self {
        match kind {
            WireKindJson::Positive => WireKind::Positive,
            WireKindJson::Negative => WireKind::Negative,
        }
    }
}

impl From<ConsoleLightShapeJson> for ConsoleLightShape {
    fn from(shape: ConsoleLightShapeJson) -> Self {
        match shape {
            ConsoleLightShapeJson::Circle => ConsoleLightShape::Circle,
            ConsoleLightShapeJson::Rect => ConsoleLightShape::Rect,
        }
    }
}

impl From<ClockIntervalJson> for ClockInterval {
    fn from(interval: ClockIntervalJson) -> Self {
        match interval {
            ClockIntervalJson::Sec10 => ClockInterval::Sec10,
            ClockIntervalJson::Sec5 => ClockInterval::Sec5,
            ClockIntervalJson::Sec2 => ClockInterval::Sec2,
            ClockIntervalJson::Sec1 => ClockInterval::Sec1,
            ClockIntervalJson::Div2 => ClockInterval::Div2,
            ClockIntervalJson::Div10 => ClockInterval::Div10,
            ClockIntervalJson::Div30 => ClockInterval::Div30,
            ClockIntervalJson::Div60 => ClockInterval::Div60,
        }
    }
}

/// ワイヤの JSON モデルを Wire に変換する（ルートと定義で共通）。遅延の宣言（`expect_delayed`）は
/// 座標で決まる遅延と比べるだけで、座標から導けるので Wire には持たせない。
impl TryFrom<&WireJson> for Wire {
    type Error = CircuitError;

    fn try_from(json: &WireJson) -> Result<Self, CircuitError> {
        let wire = Wire::new(to_pos(json.src), to_pos(json.dst), json.kind.into());
        // self-loop は宣言と比べず、本体の検証（SelfLoop）に任せる。帰還のつもりで true を書いた self-loop を
        // 「遅延しない」と報告すると、本当の誤りが伝わらない
        match json.expect_delayed.filter(|_| wire.src != wire.dst) {
            Some(declared) if declared != wire.is_delayed() => {
                Err(CircuitError::WireDelayMismatch {
                    src: wire.src,
                    dst: wire.dst,
                    declared,
                })
            }
            _ => Ok(wire),
        }
    }
}

pub(super) fn to_pos(p: [i32; 2]) -> Pos {
    Pos::new(p[0], p[1])
}

pub(super) fn to_positions(ports: &[[i32; 2]]) -> Vec<Pos> {
    ports.iter().copied().map(to_pos).collect()
}

/// パターン文字列 (`"0"` / `"1"` の並び) を bool ベクタに変換する。target は generator の target（エラーに入れる）。
pub(super) fn parse_pattern(pattern: &str, target: Pos) -> Result<Vec<bool>, FormatError> {
    pattern
        .chars()
        .enumerate()
        .map(|(index, ch)| match ch {
            '1' => Ok(true),
            '0' => Ok(false),
            _ => Err(FormatError::InvalidPatternChar { ch, index, target }),
        })
        .collect()
}

/// 期待値パターン文字列 (`"0"` / `"1"` / `"x"`) を Option<bool> ベクタに変換する。
/// target・instance は tester の観測対象（エラーに入れる）。
pub(super) fn parse_expected_pattern(
    pattern: &str,
    target: Pos,
    instance: &str,
) -> Result<Vec<Option<bool>>, FormatError> {
    pattern
        .chars()
        .enumerate()
        .map(|(index, ch)| match ch {
            '1' => Ok(Some(true)),
            '0' => Ok(Some(false)),
            'x' => Ok(None),
            _ => Err(FormatError::InvalidExpectedPatternChar {
                ch,
                index,
                target,
                instance: instance.to_string(),
            }),
        })
        .collect()
}
