//! リソーステストのランナー（`harness = false`）。
//!
//! `resources/tests/test-manifest.yaml` を実行時に読み、エントリごと（simulation 型はケースごと）に
//! テストを実行する。出力と終了コードは libtest に合わせ、名前の部分一致による絞り込み
//! （`cargo test <filter>`）、`--exact`、`--skip <filter>`、`--list`（`--format terse` を含む）、
//! `--ignored`（無視するテストはないので 0 件）に対応する。JSON 出力（`--format json`）には
//! 対応しない（IDE のテストエクスプローラーからの個別実行もできない）。
//! 失敗したテストの panic のメッセージは、最後にテスト名と一緒に出す。
//!
//! テストリソースは build.rs ではなく実行時に読む。build.rs で生成すると、壊れた check.json 1 つで
//! ライブラリのビルドが失敗し、serde_yaml が全ビルドの依存になる（code-review-2026-12-12/16）。

#[path = "support/test_helpers.rs"]
mod test_helpers;

use std::collections::HashSet;
use std::panic::{self, AssertUnwindSafe};
use std::process::ExitCode;
use std::sync::Mutex;
use std::time::Instant;

use test_helpers::{
    case_names, test_scenario_case, test_simulation_case, test_unknown_fields, test_validation_case,
};

const MANIFEST_PATH: &str = "resources/tests/test-manifest.yaml";

/// `test-manifest.yaml` 全体。実行するテストの一覧を持つ。
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TestManifest {
    tests: Vec<ManifestEntry>,
}

/// manifest の 1 エントリ。テスト名、種別、`resources/tests/` からの相対パスを持つ。
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestEntry {
    name: String,
    #[serde(rename = "type")]
    test_type: TestType,
    path: String,
    /// scenario 型だけ: 回路（`circuit.json`）を読むディレクトリ。ほかのテストの回路を複製せずに使うためのもので、
    /// 省略時は `path`。
    #[serde(default)]
    circuit: Option<String>,
    /// テストの説明（実行には使わない）。
    #[serde(default)]
    #[allow(dead_code)]
    comment: Option<String>,
}

/// テストの種別。
#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum TestType {
    /// `circuit.json` と `check.json` を実行し、期待値と比べる。`check.json` のケースごとに 1 テスト。
    Simulation,
    /// `circuit.json` に `scenario.json` を与えた出力が `expected.jsonl` と一致する
    /// （または `expected_error.json` のエラーになる）ことを確かめる。
    Scenario,
    /// `circuit.json` が `expected.json` のエラーで拒否されることを確かめる。
    ParseError,
}

/// 実行する 1 テスト。
struct Trial {
    name: String,
    run: Box<dyn FnOnce()>,
}

/// コマンドライン引数（libtest の引数のうち、このランナーが使うもの）。
#[derive(Default)]
struct Args {
    filters: Vec<String>,
    skip: Vec<String>,
    exact: bool,
    list: bool,
    /// `--format terse`（`--list` の末尾の件数の行を出さない）。
    terse: bool,
    /// `--ignored` / `--bench`: 対象のテストがないので 0 件にする。
    select_none: bool,
    help: bool,
}

impl Args {
    /// 引数を解釈する。`--flag value` と `--flag=value` の両方を受け付ける。
    /// 使わない libtest のフラグ（`--nocapture`、`--test-threads` など）は無視する。
    /// 対応しない出力形式（`--format json`）はエラーにする。
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        const FLAGS_WITH_VALUE: [&str; 7] = [
            "--skip",
            "--format",
            "--test-threads",
            "--color",
            "-Z",
            "--logfile",
            "--shuffle-seed",
        ];

        let mut parsed = Args::default();
        while let Some(arg) = args.next() {
            let (flag, inline_value) = match arg.split_once('=') {
                Some((flag, value)) if arg.starts_with('-') => {
                    (flag.to_string(), Some(value.to_string()))
                }
                _ => (arg.clone(), None),
            };
            let value = if FLAGS_WITH_VALUE.contains(&flag.as_str()) {
                inline_value.or_else(|| args.next())
            } else {
                None
            };
            match flag.as_str() {
                "--exact" => parsed.exact = true,
                "--list" => parsed.list = true,
                "--ignored" | "--bench" => parsed.select_none = true,
                "--help" | "-h" => parsed.help = true,
                "--skip" => parsed.skip.extend(value),
                "--format" => match value.as_deref() {
                    Some("pretty") => {}
                    Some("terse") => parsed.terse = true,
                    other => {
                        return Err(format!(
                            "unsupported --format {}: this runner supports pretty and terse",
                            other.unwrap_or("")
                        ));
                    }
                },
                other if other.starts_with('-') => {}
                filter => parsed.filters.push(filter.to_string()),
            }
        }
        Ok(parsed)
    }

    /// 名前がパターンに合うか（`--exact` なら完全一致、そうでなければ部分一致）。
    fn hit(&self, name: &str, pattern: &str) -> bool {
        if self.exact {
            name == pattern
        } else {
            name.contains(pattern)
        }
    }

    /// テスト名が絞り込みの条件に合うか。
    fn matches(&self, name: &str) -> bool {
        !self.select_none
            && (self.filters.is_empty() || self.filters.iter().any(|f| self.hit(name, f)))
            && !self.skip.iter().any(|s| self.hit(name, s))
    }
}

/// 実行中のテストの panic のメッセージ（位置とペイロード）。panic hook が書き、ランナーが取り出す。
static PANIC_MESSAGE: Mutex<Option<String>> = Mutex::new(None);

/// テストの panic を標準エラーに出さず、`PANIC_MESSAGE` に記録する hook を入れる。
/// 失敗の内容は、最後にテスト名と一緒に `failures:` に出す。
fn capture_panics() {
    panic::set_hook(Box::new(|info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();
        let payload = info
            .payload()
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| info.payload().downcast_ref::<&str>().copied())
            .unwrap_or("(non-string panic payload)");
        if let Ok(mut slot) = PANIC_MESSAGE.lock() {
            *slot = Some(format!("panicked at {location}:\n{payload}"));
        }
    }));
}

/// エントリの `circuit` の使い方を確かめる。scenario 型だけに書け、`path` の `circuit.json` とは併用できない。
fn check_circuit_field(entry: &ManifestEntry) -> Result<(), String> {
    if entry.circuit.is_none() {
        return Ok(());
    }
    if !matches!(entry.test_type, TestType::Scenario) {
        return Err("'circuit' is only supported by type: scenario".to_string());
    }
    let own = format!("resources/tests/{}/circuit.json", entry.path);
    if std::path::Path::new(&own).exists() {
        return Err(format!("'circuit' is specified but {own} also exists"));
    }
    Ok(())
}

/// manifest からテストの一覧を作る。名前の重複はエラーにする。
fn collect_trials() -> Vec<Trial> {
    let content = std::fs::read_to_string(MANIFEST_PATH)
        .unwrap_or_else(|e| panic!("Failed to read {MANIFEST_PATH}: {e}"));
    let manifest: TestManifest = serde_yaml::from_str(&content)
        .unwrap_or_else(|e| panic!("Failed to parse {MANIFEST_PATH}: {e}"));

    let mut trials = Vec::new();
    for entry in manifest.tests {
        // 使われない指定を黙って無視しない
        if let Err(message) = check_circuit_field(&entry) {
            trials.push(Trial {
                name: entry.name,
                run: Box::new(move || panic!("{message}")),
            });
            continue;
        }
        match entry.test_type {
            TestType::Simulation => match case_names(&entry.path) {
                Ok(cases) => {
                    let path = entry.path.clone();
                    trials.push(Trial {
                        name: format!("{}::circuit_json_unknown_fields", entry.name),
                        run: Box::new(move || test_unknown_fields(&path)),
                    });
                    for case in cases {
                        let path = entry.path.clone();
                        trials.push(Trial {
                            name: format!("{}::{}", entry.name, case),
                            run: Box::new(move || test_simulation_case(&path, &case)),
                        });
                    }
                }
                // check.json を読めないエントリは、ほかのテストを止めずに 1 件の失敗として報告する
                Err(message) => trials.push(Trial {
                    name: entry.name,
                    run: Box::new(move || panic!("{message}")),
                }),
            },
            TestType::Scenario => {
                let path = entry.path;
                let circuit = entry.circuit.unwrap_or_else(|| path.clone());
                trials.push(Trial {
                    name: entry.name,
                    run: Box::new(move || test_scenario_case(&path, &circuit)),
                });
            }
            TestType::ParseError => {
                let path = entry.path;
                trials.push(Trial {
                    name: entry.name,
                    run: Box::new(move || test_validation_case(&path)),
                });
            }
        }
    }

    let mut seen = HashSet::new();
    for trial in &trials {
        assert!(
            seen.insert(trial.name.as_str()),
            "duplicate test name in {MANIFEST_PATH}: {}",
            trial.name
        );
    }
    trials
}

fn main() -> ExitCode {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    if args.help {
        println!(
            "Usage: cargo test --test circuit_tests -- [FILTER...] [--exact] [--skip FILTER] [--list [--format terse]]"
        );
        return ExitCode::SUCCESS;
    }

    let trials = collect_trials();
    let total = trials.len();
    let selected: Vec<Trial> = trials
        .into_iter()
        .filter(|t| args.matches(&t.name))
        .collect();
    let filtered_out = total - selected.len();

    if args.list {
        for trial in &selected {
            println!("{}: test", trial.name);
        }
        if !args.terse {
            println!("\n{} tests, 0 benchmarks", selected.len());
        }
        return ExitCode::SUCCESS;
    }

    capture_panics();
    let started = Instant::now();
    println!("\nrunning {} tests", selected.len());
    let mut failed: Vec<(String, String)> = Vec::new();
    for trial in selected {
        let ok = panic::catch_unwind(AssertUnwindSafe(trial.run)).is_ok();
        println!(
            "test {} ... {}",
            trial.name,
            if ok { "ok" } else { "FAILED" }
        );
        if !ok {
            let message = PANIC_MESSAGE
                .lock()
                .ok()
                .and_then(|mut slot| slot.take())
                .unwrap_or_default();
            failed.push((trial.name, message));
        }
    }

    if !failed.is_empty() {
        println!("\nfailures:\n");
        for (name, message) in &failed {
            println!("---- {name} ----\n{message}\n");
        }
        println!("failures:");
        for (name, _) in &failed {
            println!("    {name}");
        }
    }
    let passed = total - filtered_out - failed.len();
    println!(
        "\ntest result: {}. {} passed; {} failed; 0 ignored; 0 measured; {} filtered out; finished in {:.2}s\n",
        if failed.is_empty() { "ok" } else { "FAILED" },
        passed,
        failed.len(),
        filtered_out,
        started.elapsed().as_secs_f64()
    );
    if failed.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(101)
    }
}
