//! リソーステストのランナー（`harness = false`）。
//!
//! `resources/tests/test-manifest.yaml` を実行時に読み、エントリごと（simulation 型はケースごと）に
//! テストを実行する。出力と終了コードは libtest に合わせ、名前の部分一致による絞り込み
//! （`cargo test <filter>`）、`--exact`、`--skip <filter>`、`--list` に対応する。
//!
//! 以前は build.rs がテスト関数を生成していたが、ライブラリのビルドのたびにテストリソースを
//! 読み、壊れた check.json 1 つでライブラリのビルドが失敗し、serde_yaml が全ビルドの依存に
//! なっていた（code-review-2026-12-12/16）。テストの実行時に読むことで、本番ビルドを
//! テストリソースから切り離す。

mod test_helpers;

use std::collections::HashSet;
use std::panic::{self, AssertUnwindSafe};
use std::process::ExitCode;
use std::time::Instant;

use test_helpers::{case_names, test_simulation_case, test_validation_case};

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
}

impl Args {
    /// 引数を解釈する。使わない libtest のフラグ（`--nocapture`、`--test-threads=N` など）は無視する。
    fn parse(args: impl Iterator<Item = String>) -> Self {
        /// 値を次の引数に取る libtest のフラグ（無視するが、値を読み飛ばす）。
        const FLAGS_WITH_VALUE: [&str; 5] = ["--test-threads", "--format", "--color", "-Z", "--logfile"];

        let mut parsed = Args::default();
        let mut args = args.peekable();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--exact" => parsed.exact = true,
                "--list" => parsed.list = true,
                "--skip" => parsed.skip.extend(args.next()),
                flag if FLAGS_WITH_VALUE.contains(&flag) => {
                    args.next();
                }
                flag if flag.starts_with('-') => {}
                filter => parsed.filters.push(filter.to_string()),
            }
        }
        parsed
    }

    /// テスト名が絞り込みの条件に合うか。
    fn matches(&self, name: &str) -> bool {
        let hit = |filter: &String| {
            if self.exact {
                name == filter
            } else {
                name.contains(filter.as_str())
            }
        };
        (self.filters.is_empty() || self.filters.iter().any(hit))
            && !self.skip.iter().any(|s| name.contains(s.as_str()))
    }
}

/// manifest からテストの一覧を作る。名前の重複はエラーにする。
fn collect_trials() -> Vec<Trial> {
    let content = std::fs::read_to_string(MANIFEST_PATH)
        .unwrap_or_else(|e| panic!("Failed to read {MANIFEST_PATH}: {e}"));
    let manifest: TestManifest = serde_yaml::from_str(&content)
        .unwrap_or_else(|e| panic!("Failed to parse {MANIFEST_PATH}: {e}"));

    let mut trials = Vec::new();
    for entry in manifest.tests {
        match entry.test_type {
            TestType::Simulation => {
                for case in case_names(&entry.path) {
                    let path = entry.path.clone();
                    trials.push(Trial {
                        name: format!("{}::{}", entry.name, case),
                        run: Box::new(move || test_simulation_case(&path, &case)),
                    });
                }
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
    let args = Args::parse(std::env::args().skip(1));
    let trials = collect_trials();
    let total = trials.len();
    let selected: Vec<Trial> = trials.into_iter().filter(|t| args.matches(&t.name)).collect();
    let filtered_out = total - selected.len();

    if args.list {
        for trial in &selected {
            println!("{}: test", trial.name);
        }
        println!("\n{} tests, 0 benchmarks", selected.len());
        return ExitCode::SUCCESS;
    }

    let started = Instant::now();
    println!("\nrunning {} tests", selected.len());
    let mut failed = Vec::new();
    for trial in selected.into_iter() {
        // 失敗の内容は既定の panic hook が標準エラーに出す
        let ok = panic::catch_unwind(AssertUnwindSafe(trial.run)).is_ok();
        println!("test {} ... {}", trial.name, if ok { "ok" } else { "FAILED" });
        if !ok {
            failed.push(trial.name);
        }
    }

    if !failed.is_empty() {
        println!("\nfailures:");
        for name in &failed {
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
