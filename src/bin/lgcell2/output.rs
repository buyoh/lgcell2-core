use std::io::{self, ErrorKind, Write};

use crate::error::CliError;

/// `write_body` でシミュレーション結果を書き出し、末尾に改行を付けて flush する。
///
/// `write_body` の結果を返す。読み手が先に終了したら、結果は最後まで求まっていないので `None`。
///
/// `write_body` は結果を tick ごとに書き出す（`simulation::report::write_simulation_output`）。
/// 書き込みの途中で起きた I/O エラーは `serde_json::Error` に包まれて返るので、
/// その種類を見て下と同じ規則で扱う。I/O 以外の失敗（直列化の失敗）は `CliError::Output`。
///
/// Bug fix: 以前は `println!` で出力しており、`lgcell2 ... | head -1` のように読み手が
/// 先に終了すると `failed printing to stdout: Broken pipe` で panic していた
/// （release では `panic = "abort"` のため exit=134）。
/// 書き込みと flush の結果を受け取り、`BrokenPipe` は「読み手が不要になった」だけなので
/// 正常終了として扱う。それ以外の書き込みエラーは `CliError::Write` で返す。
pub fn write_output<W: Write, T>(
    out: &mut W,
    write_body: impl FnOnce(&mut W) -> Result<T, serde_json::Error>,
) -> Result<Option<T>, CliError> {
    let result = match write_body(out) {
        Ok(result) => result,
        Err(e) => {
            return match e.io_error_kind() {
                Some(ErrorKind::BrokenPipe) => Ok(None),
                Some(_) => Err(CliError::Write(io::Error::from(e))),
                None => Err(CliError::Output(e)),
            };
        }
    };
    match writeln!(out).and_then(|()| out.flush()) {
        Ok(()) => Ok(Some(result)),
        Err(e) if e.kind() == ErrorKind::BrokenPipe => Ok(None),
        Err(e) => Err(CliError::Write(e)),
    }
}

#[cfg(test)]
#[path = "output_tests.rs"]
mod output_tests;
