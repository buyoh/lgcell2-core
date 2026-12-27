use lgcell2_core::base::{ErrorInfo, ParseError, ScenarioError};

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

    /// `--strict` で、回路 JSON に未知のフィールドがある（`first` は最初の 1 つの場所、`count` は個数）。
    #[error("unknown field at {first}{}", and_more(*.count))]
    UnknownField { first: String, count: usize },

    /// 回路 JSON の未知のフィールドを調べられない（未知のフィールドの値が読めない）。`--strict` でなければ警告にする。
    #[error("cannot check for unknown fields: {0}")]
    UnknownFieldsUnchecked(serde_json::Error),

    #[error(transparent)]
    Scenario(#[from] ScenarioError),

    /// シミュレーション出力 JSON の生成に失敗。
    #[error(transparent)]
    Output(serde_json::Error),

    /// ビューモードの失敗（端末の操作）。
    #[error("{0}")]
    View(String),
}

impl CliError {
    /// 構造化されたエラー情報に変換する。
    pub fn info(&self) -> ErrorInfo {
        match self {
            CliError::Parse(e) => e.info(),
            CliError::Scenario(e) => e.info(),
            CliError::InvalidArguments(m) => ErrorInfo::new("invalid-arguments", m.clone()),
            CliError::UnknownField { .. } | CliError::UnknownFieldsUnchecked(_) => {
                ErrorInfo::new(UNKNOWN_FIELD_CODE, self.to_string())
            }
            CliError::Read { .. } | CliError::Write(_) => ErrorInfo::new("io", self.to_string()),
            CliError::Output(e) => ErrorInfo::output(e.to_string()),
            CliError::View(m) => ErrorInfo::new("view", m.clone()),
        }
    }
}

/// 未知のフィールドの警告・エラーのコード。
const UNKNOWN_FIELD_CODE: &str = "unknown-field";

fn and_more(count: usize) -> String {
    match count {
        0 | 1 => String::new(),
        n => format!(" (and {} more)", n - 1),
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
    let line = match format {
        ErrorFormat::Human => format!("error[{}]: {}", info.code, info.message),
        ErrorFormat::Json => serde_json::to_string(info).expect("ErrorInfo serializes to JSON"),
    };
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

/// 未知のフィールドの警告を指定の形式で 1 行にして `out`（標準エラー）に書き出す。
/// `path` は未知のフィールドの場所。1 つの場所に対応しない警告なら None。書き込みの失敗は `report_error` と同じく無視する。
pub fn report_warning<W: std::io::Write>(
    out: &mut W,
    message: &str,
    path: Option<&str>,
    format: ErrorFormat,
) {
    /// 警告の JSON。エラーの行（`ErrorInfo`）とは `severity` の有無で区別できる。
    #[derive(serde::Serialize)]
    struct WarningJson<'a> {
        severity: &'static str,
        code: &'static str,
        message: &'a str,
        path: Option<&'a str>,
    }

    let line = match format {
        ErrorFormat::Human => format!("warning[{UNKNOWN_FIELD_CODE}]: {message}"),
        ErrorFormat::Json => serde_json::to_string(&WarningJson {
            severity: "warning",
            code: UNKNOWN_FIELD_CODE,
            message,
            path,
        })
        .expect("warning serializes to JSON"),
    };
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod error_tests;
