use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;

use clap::Parser;
use lgcell2_core::parser::json::parse_circuit_json;
use lgcell2_core::simulation::report::{output_json_to_string, simulate_to_output_json};

mod error;
mod output;
mod view;

use error::{format_error, CliError, ErrorFormat};

/// LGCELL2 回路シミュレータ
#[derive(Debug, Parser)]
#[command(name = "lgcell2")]
struct Cli {
    /// 回路定義 JSON ファイル。省略時は標準入力から読み込み。
    file: Option<PathBuf>,

    /// シミュレーションする tick 数
    #[arg(short, long)]
    ticks: Option<u64>,

    /// TUI ビューモードで実行
    #[arg(short = 'v', long)]
    view: bool,

    /// エラーの出力形式（human: `error[<code>]: <message>`、json: 1 行の JSON）
    #[arg(long, value_enum, default_value_t = ErrorFormat::Human)]
    error_format: ErrorFormat,
}

/// 入力を読み込む。
///
/// Bug fix: 以前は io::Error をそのまま返しており、`No such file or directory (os error 2)`
/// のように、どの入力の問題かが分からなかった。エラーに入力名（パスまたは standard input）を付ける。
fn read_input(file: Option<PathBuf>) -> Result<String, CliError> {
    match file {
        Some(path) => fs::read_to_string(&path).map_err(|source| CliError::Read {
            input: path.display().to_string(),
            source,
        }),
        None => {
            let mut buf = String::new();
            io::stdin()
                .read_to_string(&mut buf)
                .map_err(|source| CliError::Read {
                    input: "standard input".to_string(),
                    source,
                })?;
            Ok(buf)
        }
    }
}

fn run(cli: Cli) -> Result<(), CliError> {
    if cli.view && cli.ticks.is_some() {
        return Err(CliError::InvalidArguments(
            "--ticks and --view cannot be used together".to_string(),
        ));
    }

    let input = read_input(cli.file)?;
    let circuit = parse_circuit_json(&input)?;

    if cli.view {
        view::run_view_mode(circuit).map_err(CliError::View)?;
    } else {
        let ticks = cli.ticks.unwrap_or(100);
        let output = simulate_to_output_json(circuit, ticks);
        let output_str = output_json_to_string(&output).map_err(CliError::Output)?;
        output::write_output(&mut io::stdout().lock(), &output_str)?;
    }

    Ok(())
}

fn main() {
    let cli = Cli::parse();
    let error_format = cli.error_format;
    if let Err(err) = run(cli) {
        eprintln!("{}", format_error(&err.info(), error_format));
        std::process::exit(1);
    }
}
