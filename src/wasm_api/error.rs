use wasm_bindgen::prelude::*;

use crate::base::ErrorInfo;

use super::types::WasmErrorInfo;

/// `ErrorInfo` を JavaScript へ throw する値に変換する。
///
/// `new Error(message)` に `WasmErrorInfo` のフィールドを追加した値を返す。
/// `Error` インスタンスにすることで、既存の `error.message` やスタックトレースを保つ。
pub(crate) fn to_js_error(info: ErrorInfo) -> JsValue {
    let info = WasmErrorInfo::from(info);
    let error = js_sys::Error::new(&info.message);
    // serde-wasm-bindgen の既定では None が undefined になる。WasmErrorInfo の TS 型
    // （missing_as_null により `T | null`）と合わせるため、null で出力する json_compatible を使う。
    let serializer = serde_wasm_bindgen::Serializer::json_compatible();
    let props = serde::Serialize::serialize(&info, &serializer)
        .expect("WasmErrorInfo serializes to a JS object");
    js_sys::Object::assign(&error, &js_sys::Object::from(props)).into()
}
