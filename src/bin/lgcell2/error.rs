use lgcell2_core::base::{ErrorInfo, ParseError};

/// CLI で起こるエラー。回路のエラー（`ParseError`）に、CLI 固有の失敗を加える。
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// 引数の組み合わせが不正（clap が検出する書式誤りは含まない）。
    #[error("{0}")]
    InvalidArguments(String),

    /// 入力（ファイル・標準入力）の読み込みに失敗。
    /// `input` はファイルパス、または `standard input`。
    #[error("failed to read {input}: {source}")]
    Read {
        input: String,
        source: std::io::Error,
    },

    /// 標準出力への書き込みに失敗（`BrokenPipe` は除く）。
    #[error("failed to write output: {0}")]
    Write(std::io::Error),

    #[error(transparent)]
    Parse(#[from] ParseError),

    /// シミュレーション出力 JSON の生成に失敗。
    #[error(transparent)]
    Output(serde_json::Error),

    /// ビューモードの失敗（非対応の回路、端末の操作）。
    #[error("{0}")]
    View(String),
}

impl CliError {
    /// 構造化されたエラー情報に変換する。
    pub fn info(&self) -> ErrorInfo {
        match self {
            CliError::Parse(e) => e.info(),
            CliError::InvalidArguments(m) => ErrorInfo::new("invalid-arguments", m.clone()),
            CliError::Read { .. } | CliError::Write(_) => ErrorInfo::new("io", self.to_string()),
            CliError::Output(e) => ErrorInfo::output(e.to_string()),
            CliError::View(m) => ErrorInfo::new("view", m.clone()),
        }
    }
}

/// 標準エラー出力の形式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum ErrorFormat {
    /// `error[<code>]: <message>`
    #[default]
    Human,
    /// `ErrorInfo` を 1 行の JSON で出力する（エディタ連携用）
    Json,
}

/// エラー情報を指定の形式で 1 行にして `out`（標準エラー）に書き出す。
///
/// Bug fix (code-review-2026-12-12/21): 以前は `eprintln!` で出力しており、標準エラーが
/// 閉じている（`2>&-`）などで書き込みに失敗すると panic し、終了コードが 1 ではなく
/// 101 になっていた。エラーを報告できなくても終了コードで失敗は伝わるので、書き込みの失敗は無視する。
pub fn report_error<W: std::io::Write>(out: &mut W, info: &ErrorInfo, format: ErrorFormat) {
    let _ = writeln!(out, "{}", format_error(info, format)).and_then(|()| out.flush());
}

/// エラー情報を指定の形式で 1 行の文字列にする。
pub fn format_error(info: &ErrorInfo, format: ErrorFormat) -> String {
    match format {
        ErrorFormat::Human => format!("error[{}]: {}", info.code, info.message),
        // ErrorInfo のシリアライズは失敗しない（文字列・数値・配列のみ）
        ErrorFormat::Json => serde_json::to_string(info).expect("ErrorInfo serializes to JSON"),
    }
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod error_tests;
