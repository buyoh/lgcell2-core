use std::io::BufWriter;
use std::path::Path;

use clap::Parser;
use lgcell2_core::base::ParseError;
use lgcell2_core::circuit::Circuit;
use lgcell2_core::parser::json::parse_circuit_json;
use lgcell2_core::parser::unknown_fields::{UnknownField, find_unknown_fields};
use lgcell2_core::scenario::{JsonLinesSink, ScenarioRun, parse_scenario_json};
use lgcell2_core::simulation::SimulatorSimple;
use lgcell2_core::simulation::report::{ReportOptions, write_simulation_output};

mod args;
mod error;
mod inspect;
mod io;
mod output;
mod view;

use args::{Cli, Mode, ScenarioSource, select_mode};
use error::{CliError, ErrorFormat, report_error, report_warning};
use io::{CliIo, RealIo};

/// 検証（tester・シナリオの期待値）の不一致で終わるときの終了コード。
const EXIT_VERIFICATION_FAILED: i32 = 3;

/// エラーにならずに終わったときの結果。
#[derive(Debug, PartialEq, Eq)]
enum ExitStatus {
    Success,
    /// 検証の不一致があった。
    VerificationFailed,
}

impl ExitStatus {
    fn from_passed(passed: bool) -> Self {
        if passed {
            ExitStatus::Success
        } else {
            ExitStatus::VerificationFailed
        }
    }
}

/// 入力を読み込む。`file` が `None` なら標準入力。
///
/// Bug fix: 以前は io::Error をそのまま返しており、`No such file or directory (os error 2)`
/// のように、どの入力の問題かが分からなかった。エラーに入力名（パスまたは standard input）を付ける。
fn read_input(io: &mut impl CliIo, file: Option<&Path>) -> Result<String, CliError> {
    let (input, result) = match file {
        Some(path) => (path.display().to_string(), io.read_file(path)),
        None => ("standard input".to_string(), io.read_stdin()),
    };
    result.map_err(|source| CliError::Read { input, source })
}

fn run(cli: Cli, io: &mut impl CliIo) -> Result<ExitStatus, CliError> {
    let mode = select_mode(&cli)?;
    let input = read_input(io, cli.file.as_deref())?;
    // 打ち間違い（`modlues` など）は解析のエラー（`instance-not-found` など）の原因にもなるので、解析の前に知らせる
    let checked = check_unknown_fields(io, &cli, &input)?;
    let unknown_fields = checked.as_deref().unwrap_or_default();
    // --inspect は出力の JSON に含めるので、JSON を出せるなら警告は出さない
    if mode != Mode::Inspect || cli.strict {
        warn_unknown_fields(io, unknown_fields, cli.error_format);
    }
    if cli.strict {
        reject_unknown_fields(unknown_fields)?;
    }

    match mode {
        Mode::Normal {
            ticks,
            verify,
            seed,
        } => run_normal(io, parse_circuit_json(&input)?, ticks, verify, seed),
        Mode::Scenario(source) => run_scenario(io, parse_circuit_json(&input)?, source),
        Mode::Inspect => {
            let result = run_inspect(io, &input, checked.as_deref());
            // 一覧を出せなかったら、解析のエラーの手掛かりとして警告を出す
            if result.is_err() {
                warn_unknown_fields(io, unknown_fields, cli.error_format);
            }
            result
        }
        Mode::View => {
            view::run_view_mode(parse_circuit_json(&input)?).map_err(CliError::View)?;
            Ok(ExitStatus::Success)
        }
    }
}

/// 回路 JSON の未知のフィールドを探す。調べられなければ、`--strict` ではエラー、ほかは警告にして `None` を返す。
fn check_unknown_fields(
    io: &mut impl CliIo,
    cli: &Cli,
    input: &str,
) -> Result<Option<Vec<UnknownField>>, CliError> {
    match find_unknown_fields(input) {
        Ok(fields) => Ok(Some(fields)),
        Err(e) => {
            // JSON の誤りなら、解析のエラーとして報告する。
            // Bug fix (scenario-runner のレビュー): 以前は回路の誤りもここで返しており、
            // 調べられなかったことが伝わらず、--strict でも unknown-field にならなかった
            if let Err(e @ ParseError::Json(_)) = parse_circuit_json(input) {
                return Err(e.into());
            }
            let unchecked = CliError::UnknownFieldsUnchecked(e);
            if cli.strict {
                return Err(unchecked);
            }
            report_warning(
                &mut io.stderr(),
                &unchecked.to_string(),
                None,
                cli.error_format,
            );
            Ok(None)
        }
    }
}

fn warn_unknown_fields(io: &mut impl CliIo, fields: &[UnknownField], format: ErrorFormat) {
    for field in fields {
        let message = format!("unknown field at {}", field.path);
        report_warning(&mut io.stderr(), &message, Some(&field.path), format);
    }
}

/// `--strict`。未知のフィールドが 1 つでもあればエラーにする。
fn reject_unknown_fields(fields: &[UnknownField]) -> Result<(), CliError> {
    match fields.first() {
        None => Ok(()),
        Some(first) => Err(CliError::UnknownField {
            first: first.path.clone(),
            count: fields.len(),
        }),
    }
}

/// 診断モード。遅延の宣言（`expect_delayed`）はドメインの型にないので、回路 JSON の DTO も使う。
fn run_inspect(
    io: &mut impl CliIo,
    input: &str,
    unknown_fields: Option<&[UnknownField]>,
) -> Result<ExitStatus, CliError> {
    let (json, circuit) = inspect::parse(input)?;
    let inspection = inspect::inspect(&json, &circuit, unknown_fields);
    let mut out = BufWriter::new(io.stdout());
    output::write_output(&mut out, |w| serde_json::to_writer_pretty(w, &inspection))?;
    Ok(ExitStatus::Success)
}

/// 通常モード。tick ごとに書き出す（全 tick をメモリに溜めない）。tick 数に上限は設けない。
fn run_normal(
    io: &mut impl CliIo,
    circuit: Circuit,
    ticks: u64,
    verify: bool,
    seed: Option<u64>,
) -> Result<ExitStatus, CliError> {
    let mut simulator = SimulatorSimple::new(circuit);
    if let Some(seed) = seed {
        simulator.set_random_seed(seed);
    }
    let mut out = BufWriter::new(io.stdout());
    let written = output::write_output(&mut out, |w| {
        write_simulation_output(w, simulator, ticks, ReportOptions { verify })
    })?;
    // 読み手が先に終了したら（written が None）検証も途中なので、成功として扱う
    let verification = written.flatten();
    Ok(ExitStatus::from_passed(
        verification.is_none_or(|summary| summary.passed()),
    ))
}

/// シナリオモード。読み手が先に終了しても実行と検証を続け、終了コードは検証の結果で決める。
fn run_scenario(
    io: &mut impl CliIo,
    circuit: Circuit,
    source: ScenarioSource,
) -> Result<ExitStatus, CliError> {
    let input = match &source {
        ScenarioSource::File(path) => read_input(io, Some(path))?,
        ScenarioSource::Stdin => read_input(io, None)?,
    };
    let scenario = parse_scenario_json(&input)?;
    let run = ScenarioRun::new(circuit, &scenario)?;
    let mut sink = JsonLinesSink::new(BufWriter::new(io.stdout()));
    let summary = run.run(&mut sink).map_err(CliError::Write)?;
    Ok(ExitStatus::from_passed(summary.passed()))
}

fn main() {
    let cli = Cli::parse();
    let error_format = cli.error_format;
    let mut io = RealIo::new();
    match run(cli, &mut io) {
        Ok(ExitStatus::Success) => {}
        Ok(ExitStatus::VerificationFailed) => std::process::exit(EXIT_VERIFICATION_FAILED),
        Err(err) => {
            report_error(&mut io.stderr(), &err.info(), error_format);
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod main_tests;
