//! コマンドライン引数と、引数の組み合わせから決まる実行モード。

use std::path::PathBuf;

use clap::Parser;

use crate::error::{CliError, ErrorFormat};

/// `--ticks` の既定値。
const DEFAULT_TICKS: u64 = 100;

/// LGCELL2 回路シミュレータ
#[derive(Debug, Parser)]
#[command(name = "lgcell2")]
pub struct Cli {
    /// 回路定義 JSON ファイル。省略時は標準入力から読み込み。
    pub file: Option<PathBuf>,

    /// シミュレーションする tick 数（既定値 100）
    #[arg(short, long)]
    pub ticks: Option<u64>,

    /// tester を検証し、結果を出力に加える。不一致があれば終了コード 3
    #[arg(long)]
    pub verify: bool,

    /// rand_in のシード（既定値 0）
    #[arg(long)]
    pub seed: Option<u64>,

    /// シナリオ（ボタンの操作・期待値・観測するセル）を実行し、結果を JSON Lines で出力する。
    /// `-` なら標準入力から読み込む（FILE の指定が必要）。不一致があれば終了コード 3
    #[arg(long, value_name = "SCENARIO")]
    pub scenario: Option<PathBuf>,

    /// 回路を診断し、遅延ワイヤと未知のフィールドの一覧を JSON で出力する（シミュレーションはしない）
    #[arg(long)]
    pub inspect: bool,

    /// TUI ビューモードで実行
    #[arg(short = 'v', long)]
    pub view: bool,

    /// 回路 JSON に未知のフィールドがあればエラーにする（既定では標準エラーに警告を出す）
    #[arg(long)]
    pub strict: bool,

    /// エラーの出力形式（human: `error[<code>]: <message>`、json: 1 行の JSON）
    #[arg(long, value_enum, default_value_t = ErrorFormat::Human)]
    pub error_format: ErrorFormat,
}

/// 実行モード。
#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    /// tick ごとのセルの状態を出力する。
    Normal {
        ticks: u64,
        verify: bool,
        seed: Option<u64>,
    },
    /// シナリオを実行する。
    Scenario(ScenarioSource),
    /// 回路を診断する。
    Inspect,
    /// TUI で表示する。
    View,
}

/// シナリオの読み込み元。
#[derive(Debug, PartialEq, Eq)]
pub enum ScenarioSource {
    File(PathBuf),
    Stdin,
}

/// 引数の組み合わせを検証し、実行モードを決める。
///
/// clap の `conflicts_with` を使うと書式誤り（終了コード 2、コードなし）になるので、コード付きのエラーにする。
pub fn select_mode(cli: &Cli) -> Result<Mode, CliError> {
    let modes = [
        ("--scenario", cli.scenario.is_some()),
        ("--inspect", cli.inspect),
        ("--view", cli.view),
    ];
    let mut used_modes = modes.iter().filter(|(_, used)| *used).map(|(name, _)| name);
    let Some(mode) = used_modes.next() else {
        return Ok(Mode::Normal {
            ticks: cli.ticks.unwrap_or(DEFAULT_TICKS),
            verify: cli.verify,
            seed: cli.seed,
        });
    };
    if used_modes.next().is_some() {
        return invalid("--scenario, --inspect and --view cannot be used together");
    }

    let normal_only = [
        ("--ticks", cli.ticks.is_some()),
        ("--verify", cli.verify),
        ("--seed", cli.seed.is_some()),
    ];
    if let Some((arg, _)) = normal_only.iter().find(|(_, used)| *used) {
        return invalid(&format!("{arg} cannot be used with {mode}"));
    }

    match &cli.scenario {
        // 標準入力を回路とシナリオの両方には使えない
        Some(path) if path.as_os_str() == "-" => match &cli.file {
            Some(_) => Ok(Mode::Scenario(ScenarioSource::Stdin)),
            None => invalid("--scenario - requires FILE"),
        },
        Some(path) => Ok(Mode::Scenario(ScenarioSource::File(path.clone()))),
        None if cli.inspect => Ok(Mode::Inspect),
        None => Ok(Mode::View),
    }
}

fn invalid(message: &str) -> Result<Mode, CliError> {
    Err(CliError::InvalidArguments(message.to_string()))
}
