use crate::base::js_number::format_js_number;
use crate::base::{Pos, SimulationError};

/// JS の数で渡された座標を `Pos` に変換する。整数でない値・i32 の範囲外の値は `InvalidCoordinate`。
///
/// Bug fix: 以前は引数を `i32` で受け取っていたため、wasm-bindgen の ToInt32 変換で値がラップされ、
/// `setCell(2**32, 0, true)` が黙ってセル (0, 0) に当たっていた（小数の切り捨て、`NaN` → 0 も同様）。
/// `f64` で受け取り、値を変えずに `i32` で表せるときだけ受け付ける。
pub(super) fn pos_from_js(x: f64, y: f64) -> Result<Pos, SimulationError> {
    match (i32_from_js(x), i32_from_js(y)) {
        (Some(x), Some(y)) => Ok(Pos::new(x, y)),
        _ => Err(SimulationError::InvalidCoordinate {
            x: format_js_number(x),
            y: format_js_number(y),
        }),
    }
}

/// 値を変えずに `i32` で表せるときだけ変換する。
fn i32_from_js(value: f64) -> Option<i32> {
    // `as` は範囲外を飽和、小数を切り捨て、NaN を 0 にするので、戻して比べれば表せない値を検出できる
    let converted = value as i32;
    (f64::from(converted) == value).then_some(converted)
}

#[cfg(test)]
#[path = "coord_tests.rs"]
mod coord_tests;
