//! JavaScript の `number` から、ステップ数への変換。
//!
//! Bug fix: `runSteps(NaN)` は 0 ステップで `completed: false` を返し、完了まで繰り返す呼び出し側が
//! 終わらなくなっていた。引数を `f64` で受け取り、整数でない値と範囲外の値をここで拒否する。

use crate::base::SimulationError;

/// `runSteps` のステップ数。u32 の整数でなければ `InvalidMaxSteps`。
pub(super) fn steps_from_js(value: f64) -> Result<u32, SimulationError> {
    if is_integer_in(value, 0.0, f64::from(u32::MAX)) {
        Ok(value as u32)
    } else {
        Err(SimulationError::InvalidMaxSteps(value.to_string()))
    }
}

/// `NaN` は範囲の比較が偽になるので拒否される。
fn is_integer_in(value: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&value) && value.fract() == 0.0
}

#[cfg(test)]
#[path = "number_tests.rs"]
mod number_tests;
