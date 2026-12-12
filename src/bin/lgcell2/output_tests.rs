use std::io::{self, ErrorKind, Write};

use super::write_output;

/// 空のオブジェクトを書き出す本体。
fn write_empty_object(out: &mut StubWriter) -> Result<(), serde_json::Error> {
    serde_json::to_writer(out, &serde_json::json!({}))
}

/// 書き込み・flush の結果を差し替えられるスタブ。
struct StubWriter {
    written: Vec<u8>,
    write_error: Option<ErrorKind>,
    flush_error: Option<ErrorKind>,
}

impl StubWriter {
    fn new(write_error: Option<ErrorKind>, flush_error: Option<ErrorKind>) -> Self {
        Self {
            written: Vec::new(),
            write_error,
            flush_error,
        }
    }
}

impl Write for StubWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self.write_error {
            Some(kind) => Err(io::Error::from(kind)),
            None => {
                self.written.extend_from_slice(buf);
                Ok(buf.len())
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self.flush_error {
            Some(kind) => Err(io::Error::from(kind)),
            None => Ok(()),
        }
    }
}

/// 12-cli-io-error-handling: 読み手が先に終了すると `println!` が panic していた。
#[test]
fn broken_pipe_is_treated_as_success() {
    let mut on_write = StubWriter::new(Some(ErrorKind::BrokenPipe), None);
    assert!(write_output(&mut on_write, write_empty_object).is_ok());

    let mut on_flush = StubWriter::new(None, Some(ErrorKind::BrokenPipe));
    assert!(write_output(&mut on_flush, write_empty_object).is_ok());
}

#[test]
fn other_write_errors_are_reported_as_io() {
    let mut out = StubWriter::new(Some(ErrorKind::StorageFull), None);
    let err = write_output(&mut out, write_empty_object).unwrap_err();
    assert_eq!(err.info().code, "io");
    assert!(err.info().message.starts_with("failed to write output: "));
}
