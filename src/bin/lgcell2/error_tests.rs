use lgcell2_core::parser::json::parse_circuit_json;

use super::{CliError, ErrorFormat, format_error, report_error};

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
        (CliError::View("x".into()), "view"),
    ];
    for (err, code) in cases {
        assert_eq!(err.info().code, code);
        assert_eq!(err.info().message, "x");
    }
    let output_err = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    assert_eq!(CliError::Output(output_err).info().code, "output");
}

/// 12-cli-io-error-handling: 読み込みエラーにファイルパスが含まれず、どの入力の問題か分からなかった。
#[test]
fn read_error_message_names_the_input() {
    let from_file = CliError::Read {
        input: "dir/circuit.json".into(),
        source: std::io::Error::other("x"),
    };
    assert_eq!(from_file.info().code, "io");
    assert_eq!(
        from_file.info().message,
        "failed to read dir/circuit.json: x"
    );

    let write = CliError::Write(std::io::Error::other("x"));
    assert_eq!(write.info().code, "io");
    assert_eq!(write.info().message, "failed to write output: x");
}

/// 書き込みが常に失敗する Writer（標準エラーが閉じている場合の代わり）。
struct FailingWriter;

impl std::io::Write for FailingWriter {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe))
    }
}

/// 21-cli-stderr-write-panic: 以前は `eprintln!` で出力しており、標準エラーが閉じていると
/// panic して終了コードが 1 にならなかった。書き込みの失敗は無視する。
#[test]
fn report_error_ignores_write_failure() {
    report_error(
        &mut FailingWriter,
        &self_loop_error().info(),
        ErrorFormat::Human,
    );
}

#[test]
fn report_error_writes_one_line() {
    let mut out = Vec::new();
    report_error(&mut out, &self_loop_error().info(), ErrorFormat::Human);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "error[self-loop]: self-loop wire is not allowed: src=(0, 0), dst=(0, 0)\n"
    );
}
