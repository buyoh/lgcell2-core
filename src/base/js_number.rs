/// JS から受け取った数（`f64`）の、エラーメッセージ用の表示。JS の表記（`NaN`・`Infinity`）に合わせ、
/// 極端な値は指数表記にする（f64 の Display は指数表記を使わず、`1e300` が 301 文字になるため）。
pub(crate) fn format_js_number(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_string()
    } else if value.is_infinite() {
        if value > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
    } else if value == 0.0 || (1e-6..1e15).contains(&value.abs()) {
        value.to_string()
    } else {
        format!("{value:e}")
    }
}
