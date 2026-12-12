//! 回路 JSON の要素（ワイヤ、座標、パターン）をドメインの型に変換する。

use crate::base::FormatError;
use crate::circuit::{Pos, Wire, WireKind};
use crate::parser::schema::{WireJson, WireKindJson};

impl From<WireKindJson> for WireKind {
    fn from(kind: WireKindJson) -> Self {
        match kind {
            WireKindJson::Positive => WireKind::Positive,
            WireKindJson::Negative => WireKind::Negative,
        }
    }
}

/// ワイヤの JSON モデルを Wire に変換する（ルートと定義で共通）。
impl From<&WireJson> for Wire {
    fn from(wire: &WireJson) -> Self {
        Wire::new(to_pos(wire.src), to_pos(wire.dst), wire.kind.into())
    }
}

pub(super) fn to_pos(p: [i32; 2]) -> Pos {
    Pos::new(p[0], p[1])
}

pub(super) fn to_positions(ports: &[[i32; 2]]) -> Vec<Pos> {
    ports.iter().copied().map(to_pos).collect()
}

/// パターン文字列 (`"0"` / `"1"` の並び) を bool ベクタに変換する。
pub(super) fn parse_pattern(pattern: &str) -> Result<Vec<bool>, FormatError> {
    pattern
        .chars()
        .map(|c| match c {
            '1' => Ok(true),
            '0' => Ok(false),
            _ => Err(FormatError::InvalidPatternChar(c)),
        })
        .collect()
}

/// 期待値パターン文字列 (`"0"` / `"1"` / `"x"`) を Option<bool> ベクタに変換する。
pub(super) fn parse_expected_pattern(pattern: &str) -> Result<Vec<Option<bool>>, FormatError> {
    pattern
        .chars()
        .map(|c| match c {
            '1' => Ok(Some(true)),
            '0' => Ok(Some(false)),
            'x' => Ok(None),
            _ => Err(FormatError::InvalidExpectedPatternChar(c)),
        })
        .collect()
}

#[cfg(test)]
#[path = "convert_tests.rs"]
mod convert_tests;
