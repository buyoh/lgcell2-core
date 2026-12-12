use lgcell2_core::parser::json::parse_circuit_json;

use super::{format_error, CliError, ErrorFormat};

fn self_loop_error() -> CliError {
    let json = r#"{"wires":[{"src":[0,0],"dst":[0,0],"kind":"positive"}]}"#;
    CliError::from(parse_circuit_json(json).unwrap_err())
}

#[test]
fn human_format_has_code_prefix() {
    let line = format_error(&self_loop_error().info(), ErrorFormat::Human);
    assert_eq!(
        line,
        "error[self-loop]: self-loop wire is not allowed: src=(0, 0), dst=(0, 0)"
    );
}

#[test]
fn json_format_is_single_line_error_info() {
    let line = format_error(&self_loop_error().info(), ErrorFormat::Json);
    assert!(!line.contains('\n'));
    let value: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(value["code"], "self-loop");
    assert_eq!(value["pos"], serde_json::json!([0, 0]));
    assert_eq!(value["sub_circuit_path"], serde_json::json!([]));
}

#[test]
fn cli_specific_errors_have_codes() {
    let cases = [
        (CliError::InvalidArguments("x".into()), "invalid-arguments"),
        (CliError::Io(std::io::Error::other("x")), "io"),
        (CliError::View("x".into()), "view"),
    ];
    for (err, code) in cases {
        assert_eq!(err.info().code, code);
        assert_eq!(err.info().message, "x");
    }
    let output_err = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    assert_eq!(CliError::Output(output_err).info().code, "output");
}
