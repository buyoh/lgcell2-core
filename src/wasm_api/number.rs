//! JavaScript の `number` から、座標・ステップ数への変換。
//!
//! Bug fix: 以前は `#[wasm_bindgen]` の引数を `i32` / `u32` で受け取っていた。wasm の境界では
//! JS の `number` が ToInt32 で変換され、範囲外の値は 2^32 で割った余り、小数は切り捨て、
//! `NaN` と `undefined` は 0 になる。このため `setCell(4294967296, 0, true)` や `setCell(0.9, 0, true)` が
//! 黙って別のセル (0, 0) に書き込んだ。`runSteps(NaN)` は 0 ステップで `completed: false` を返し、
//! 完了まで繰り返す呼び出し側が終わらなくなった。
//! 引数を `f64` で受け取り（値がそのまま届く）、整数でない値と範囲外の値をここで拒否する。

use crate::base::SimulationError;
use crate::circuit::Pos;

/// 座標。x・y のどちらかが i32 の整数でなければ `InvalidCoordinate`。
pub(super) fn pos_from_js(x: f64, y: f64) -> Result<Pos, SimulationError> {
    match (coordinate(x), coordinate(y)) {
        (Some(x), Some(y)) => Ok(Pos::new(x, y)),
        _ => Err(SimulationError::InvalidCoordinate {
            x: x.to_string(),
            y: y.to_string(),
        }),
    }
}

/// `runSteps` のステップ数。u32 の整数でなければ `InvalidMaxSteps`。
pub(super) fn steps_from_js(value: f64) -> Result<u32, SimulationError> {
    if is_integer_in(value, 0.0, f64::from(u32::MAX)) {
        Ok(value as u32)
    } else {
        Err(SimulationError::InvalidMaxSteps(value.to_string()))
    }
}

fn coordinate(value: f64) -> Option<i32> {
    is_integer_in(value, f64::from(i32::MIN), f64::from(i32::MAX)).then_some(value as i32)
}

/// `NaN` は範囲の比較が偽になるので拒否される。
fn is_integer_in(value: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&value) && value.fract() == 0.0
}

#[cfg(test)]
#[path = "number_tests.rs"]
mod number_tests;
