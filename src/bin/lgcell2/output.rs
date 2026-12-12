use std::io::{ErrorKind, Write};

use crate::error::CliError;

/// シミュレーション結果を、末尾に改行を付けて書き出す。
///
/// Bug fix: 以前は `println!` で出力しており、`lgcell2 ... | head -1` のように読み手が
/// 先に終了すると `failed printing to stdout: Broken pipe` で panic していた
/// （release では `panic = "abort"` のため exit=134）。
/// 書き込みと flush の結果を受け取り、`BrokenPipe` は「読み手が不要になった」だけなので
/// 正常終了として扱う。それ以外の書き込みエラーは `CliError::Write` で返す。
pub fn write_output<W: Write>(out: &mut W, text: &str) -> Result<(), CliError> {
    match writeln!(out, "{text}").and_then(|()| out.flush()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(CliError::Write(e)),
    }
}

#[cfg(test)]
#[path = "output_tests.rs"]
mod output_tests;
