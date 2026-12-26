//! CLI が使う入出力の抽象。

use std::io::{self, Read, Write};
use std::path::Path;

/// CLI が使う標準入出力とファイルの読み込み。テストではメモリ上のフェイクに置き換える。
pub trait CliIo {
    fn read_stdin(&mut self) -> io::Result<String>;
    fn read_file(&mut self, path: &Path) -> io::Result<String>;
    fn stdout(&mut self) -> &mut dyn Write;
    fn stderr(&mut self) -> &mut dyn Write;
}

/// 実際の標準入出力とファイルシステム。
pub struct RealIo {
    stdout: io::Stdout,
    stderr: io::Stderr,
}

impl RealIo {
    pub fn new() -> Self {
        Self {
            stdout: io::stdout(),
            stderr: io::stderr(),
        }
    }
}

impl CliIo for RealIo {
    fn read_stdin(&mut self) -> io::Result<String> {
        let mut buf = String::new();
        io::stdin().read_to_string(&mut buf)?;
        Ok(buf)
    }

    fn read_file(&mut self, path: &Path) -> io::Result<String> {
        std::fs::read_to_string(path)
    }

    fn stdout(&mut self) -> &mut dyn Write {
        &mut self.stdout
    }

    fn stderr(&mut self) -> &mut dyn Write {
        &mut self.stderr
    }
}
