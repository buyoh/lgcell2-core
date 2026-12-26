//! CLI 全体の Feature-Fake テスト。入出力はメモリ上のフェイクで、ファイルは作らない。

use std::collections::HashMap;
use std::io::{self, ErrorKind, Write};
use std::path::Path;

use clap::Parser;

use super::args::Cli;
use super::error::CliError;
use super::io::CliIo;
use super::{ExitStatus, run};

/// メモリ上の入出力。
#[derive(Default)]
struct FakeIo {
    stdin: String,
    files: HashMap<String, String>,
    stdout: FakeStdout,
    stderr: Vec<u8>,
}

/// 書き込みを溜める標準出力。`closed` なら、読み手が終了したパイプのように失敗する。
#[derive(Default)]
struct FakeStdout {
    written: Vec<u8>,
    closed: bool,
}

impl Write for FakeStdout {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.closed {
            return Err(io::Error::from(ErrorKind::BrokenPipe));
        }
        self.written.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl CliIo for FakeIo {
    fn read_stdin(&mut self) -> io::Result<String> {
        Ok(std::mem::take(&mut self.stdin))
    }

    fn read_file(&mut self, path: &Path) -> io::Result<String> {
        self.files
            .get(path.to_str().expect("test paths are UTF-8"))
            .cloned()
            .ok_or_else(|| io::Error::from(ErrorKind::NotFound))
    }

    fn stdout(&mut self) -> &mut dyn Write {
        &mut self.stdout
    }

    fn stderr(&mut self) -> &mut dyn Write {
        &mut self.stderr
    }
}

/// toggle ボタン (0, 0) と、その反転 (1, 0)。押さなければ tester の期待（tick 1 で 0）に反する。
const CIRCUIT: &str = r#"{
    "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
    "components": [
        { "type": "toggle_btn", "target": [0, 0] },
        { "type": "tester", "target": [1, 0], "expected": "10" }
    ]
}"#;

const PRESS: &str =
    r#"{ "ticks": 2, "events": [{ "tick": 1, "type": "press", "target": [0, 0] }] }"#;
const NO_PRESS: &str = r#"{ "ticks": 2 }"#;

/// `c.json`（`CIRCUIT`）と、`scenario` の内容の `s.json` があるフェイク。
fn fake(scenario: &str) -> FakeIo {
    FakeIo {
        files: HashMap::from([
            ("c.json".to_string(), CIRCUIT.to_string()),
            ("s.json".to_string(), scenario.to_string()),
        ]),
        ..FakeIo::default()
    }
}

fn run_args(io: &mut FakeIo, args: &[&str]) -> Result<ExitStatus, CliError> {
    let args = std::iter::once("lgcell2").chain(args.iter().copied());
    run(
        Cli::try_parse_from(args).expect("well-formed arguments"),
        io,
    )
}

fn stdout(io: &FakeIo) -> &str {
    std::str::from_utf8(&io.stdout.written).unwrap()
}

#[test]
fn invalid_argument_combinations_are_rejected_before_reading() {
    let cases: [(&[&str], &str); 7] = [
        (
            &["c.json", "--scenario", "s.json", "-v"],
            "--scenario, --inspect and --view cannot be used together",
        ),
        (
            &["c.json", "-t", "3", "-v"],
            "--ticks cannot be used with --view",
        ),
        (
            &["c.json", "--scenario", "s.json", "-t", "3"],
            "--ticks cannot be used with --scenario",
        ),
        (
            &["c.json", "--scenario", "s.json", "--verify"],
            "--verify cannot be used with --scenario",
        ),
        (
            &["c.json", "--scenario", "s.json", "--seed", "0"],
            "--seed cannot be used with --scenario",
        ),
        (&["--scenario", "-"], "--scenario - requires FILE"),
        (
            &["c.json", "--inspect", "-t", "1"],
            "--ticks cannot be used with --inspect",
        ),
    ];
    for (args, message) in cases {
        let info = run_args(&mut FakeIo::default(), args).unwrap_err().info();
        assert_eq!(
            (info.code, info.message.as_str()),
            ("invalid-arguments", message)
        );
    }
}

#[test]
fn verify_reports_mismatches_in_output_and_status() {
    let mut io = fake("");
    let status = run_args(&mut io, &["c.json", "-t", "2", "--verify"]).unwrap();
    assert_eq!(status, ExitStatus::VerificationFailed);
    let output: serde_json::Value = serde_json::from_str(stdout(&io)).unwrap();
    assert_eq!(output["verification"]["passed"], false);
    assert_eq!(output["verification"]["mismatches"][0]["tick"], 1);

    let mut io = fake("");
    let status = run_args(&mut io, &["c.json", "-t", "1", "--verify"]).unwrap();
    assert_eq!(status, ExitStatus::Success);
}

/// `--verify` がなければ、不一致があっても成功で、出力に verification はない（互換）。
#[test]
fn without_verify_mismatches_are_ignored() {
    let mut io = fake("");
    let status = run_args(&mut io, &["c.json", "-t", "2"]).unwrap();
    assert_eq!(status, ExitStatus::Success);
    assert!(!stdout(&io).contains("verification"));
}

#[test]
fn seed_changes_random_inputs() {
    let output = |args: &[&str]| {
        let mut io = FakeIo {
            stdin: r#"{ "wires": [], "components": [{ "type": "rand_in", "target": [0, 0] }] }"#
                .to_string(),
            ..FakeIo::default()
        };
        run_args(&mut io, args).unwrap();
        stdout(&io).to_string()
    };
    assert_eq!(output(&["--seed", "0"]), output(&[]));
    assert_ne!(output(&["--seed", "1"]), output(&[]));
}

#[test]
fn scenario_status_follows_verification() {
    for (scenario, expected) in [
        (PRESS, ExitStatus::Success),
        (NO_PRESS, ExitStatus::VerificationFailed),
    ] {
        let mut io = fake(scenario);
        let status = run_args(&mut io, &["c.json", "--scenario", "s.json"]).unwrap();
        assert_eq!(status, expected);
        assert!(stdout(&io).starts_with(r#"{"type":"header","#));
        assert!(stdout(&io).ends_with("}\n"));
    }
}

/// シナリオと回路のどちらか一方だけを標準入力から読める。
#[test]
fn circuit_or_scenario_can_be_read_from_stdin() {
    let mut io = fake("");
    io.stdin = PRESS.to_string();
    let status = run_args(&mut io, &["c.json", "--scenario", "-"]).unwrap();
    assert_eq!(status, ExitStatus::Success);

    let mut io = fake(PRESS);
    io.stdin = CIRCUIT.to_string();
    let status = run_args(&mut io, &["--scenario", "s.json"]).unwrap();
    assert_eq!(status, ExitStatus::Success);
}

/// シナリオの誤りは、何も出力する前に見つける。
#[test]
fn scenario_errors_are_reported_without_output() {
    let cases = [
        (r#"{ "tick": 2 }"#, "scenario-json"),
        (
            r#"{ "ticks": 2, "expect": [{ "target": [9, 9], "value": true }] }"#,
            "scenario-unknown-cell",
        ),
    ];
    for (scenario, code) in cases {
        let mut io = fake(scenario);
        let err = run_args(&mut io, &["c.json", "--scenario", "s.json"]).unwrap_err();
        assert_eq!(err.info().code, code);
        assert_eq!(stdout(&io), "");
    }

    let err = run_args(&mut fake(""), &["c.json", "--scenario", "nope.json"]).unwrap_err();
    assert_eq!(err.info().code, "io");
    assert!(err.info().message.starts_with("failed to read nope.json: "));
}

/// 読み手が先に終了したとき、シナリオモードは検証の結果に従い、通常モードは成功で終わる。
#[test]
fn broken_pipe_status_depends_on_mode() {
    let closed = |scenario| {
        let mut io = fake(scenario);
        io.stdout.closed = true;
        io
    };
    let scenario = ["c.json", "--scenario", "s.json"];
    assert_eq!(
        run_args(&mut closed(NO_PRESS), &scenario).unwrap(),
        ExitStatus::VerificationFailed
    );
    assert_eq!(
        run_args(&mut closed(PRESS), &scenario).unwrap(),
        ExitStatus::Success
    );
    assert_eq!(
        run_args(&mut closed(""), &["c.json", "-t", "2", "--verify"]).unwrap(),
        ExitStatus::Success
    );
}

/// 未知のフィールドは解析の前に警告する。解析がエラーになるときも、原因の手掛かりとして出る。
#[test]
fn unknown_fields_are_warned_before_parsing() {
    let run_circuit = |circuit: &str, args: &[&str]| {
        let mut io = FakeIo {
            stdin: circuit.to_string(),
            ..FakeIo::default()
        };
        let result = run_args(&mut io, args);
        (result, String::from_utf8(io.stderr).unwrap())
    };

    let typo = r#"{ "wires": [], "componets": [], "modlues": [] }"#;
    let warnings = "warning[unknown-field]: unknown field at $.componets\n\
                    warning[unknown-field]: unknown field at $.modlues\n";
    let (result, stderr) = run_circuit(typo, &["-t", "0"]);
    assert_eq!(result.unwrap(), ExitStatus::Success);
    assert_eq!(stderr, warnings);

    let (result, stderr) = run_circuit(typo, &["-t", "0", "--strict"]);
    let info = result.unwrap_err().info();
    assert_eq!(info.code, "unknown-field");
    assert_eq!(info.message, "unknown field at $.componets (and 1 more)");
    assert_eq!(stderr, warnings);

    let invalid = r#"{ "wires": [{ "src": [0, 0], "dst": [0, 0], "kind": "positive" }], "x": 1 }"#;
    let (result, stderr) = run_circuit(invalid, &["--error-format", "json"]);
    assert_eq!(result.unwrap_err().info().code, "self-loop");
    assert_eq!(
        stderr,
        "{\"severity\":\"warning\",\"code\":\"unknown-field\",\
          \"message\":\"unknown field at $.x\",\"path\":\"$.x\"}\n"
    );
}

/// 遅延ワイヤはルート、使われている定義（ネストを含む。名前の順に 1 回ずつ）の順に並ぶ。
/// 未知のフィールドは警告ではなく出力に入る。
#[test]
fn inspect_lists_delayed_wires_and_unknown_fields() {
    let circuit = r#"{
        "wires": [
            { "src": [0, 0], "dst": [1, 0], "kind": "positive" },
            { "src": [1, 0], "dst": [0, 0], "kind": "negative", "expect_delayed": true }
        ],
        "modules": [
            { "def": "outer", "in": [[1, 0]], "out": [[9, 0]] },
            { "def": "outer", "in": [[1, 1]], "out": [[9, 1]] }
        ],
        "defs": {
            "outer": {
                "wires": [{ "src": [2, 0], "dst": [1, 0], "kind": "positive" }],
                "modules": [{ "def": "inner", "in": [[1, 0]], "out": [[5, 0]] }],
                "in": [[0, 0]],
                "out": [[5, 0]]
            },
            "inner": {
                "wires": [{ "src": [2, 0], "dst": [1, 5], "kind": "negative" }],
                "in": [[0, 0]],
                "out": [[3, 0]]
            },
            "unused": {
                "wires": [{ "src": [2, 0], "dst": [1, 0], "kind": "positive" }],
                "in": [[0, 0]],
                "out": [[3, 0]]
            }
        },
        "x": 1
    }"#;
    let mut io = FakeIo {
        stdin: circuit.to_string(),
        ..FakeIo::default()
    };
    assert_eq!(
        run_args(&mut io, &["--inspect"]).unwrap(),
        ExitStatus::Success
    );
    assert_eq!(io.stderr, b"");
    let output: serde_json::Value = serde_json::from_str(stdout(&io)).unwrap();
    assert_eq!(
        output,
        serde_json::json!({
            "delayed_wires": [
                { "def": null, "src": [1, 0], "dst": [0, 0], "kind": "negative", "declared": true },
                { "def": "inner", "src": [2, 0], "dst": [1, 5], "kind": "negative", "declared": null },
                { "def": "outer", "src": [2, 0], "dst": [1, 0], "kind": "positive", "declared": null }
            ],
            "unknown_fields": [{ "path": "$.x" }]
        })
    );
}

/// `--inspect` で一覧の JSON を出せないとき（解析のエラー、`--strict`）は、未知のフィールドを警告で知らせる。
#[test]
fn inspect_warns_when_it_cannot_output() {
    let typo = r#"{ "wires": [], "modlues": [],
        "components": [{ "type": "tester", "target": [0, 0], "expected": "1", "instance": "m" }] }"#;
    for (args, code) in [
        (&["--inspect"][..], "instance-not-found"),
        (&["--inspect", "--strict"], "unknown-field"),
    ] {
        let mut io = FakeIo {
            stdin: typo.to_string(),
            ..FakeIo::default()
        };
        assert_eq!(run_args(&mut io, args).unwrap_err().info().code, code);
        assert_eq!(stdout(&io), "");
        assert_eq!(
            String::from_utf8(io.stderr).unwrap(),
            "warning[unknown-field]: unknown field at $.modlues\n"
        );
    }
}

/// 未知のフィールドの値が読めず調べられないときも、`--strict` を素通りさせない。
#[test]
fn unreadable_unknown_fields_are_not_silently_accepted() {
    let run_circuit = |circuit: &str, args: &[&str]| {
        let mut io = FakeIo {
            stdin: circuit.to_string(),
            ..FakeIo::default()
        };
        let result = run_args(&mut io, args).map_err(|e| e.info().code);
        let stdout = stdout(&io).to_string();
        (result, stdout, String::from_utf8(io.stderr).unwrap())
    };
    let warning = "warning[unknown-field]: cannot check for unknown fields: ";
    let valid = r#"{ "wires": [], "x": 1e999 }"#;
    let (result, _, stderr) = run_circuit(valid, &["-t", "0"]);
    assert_eq!(result.unwrap(), ExitStatus::Success);
    assert!(stderr.starts_with(warning));

    let (result, ..) = run_circuit(valid, &["-t", "0", "--strict"]);
    assert_eq!(result.unwrap_err(), "unknown-field");

    // --inspect の出力でも、未知のフィールドがない（[]）ことと区別する
    let (_, stdout, stderr) = run_circuit(valid, &["--inspect"]);
    let output: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(output["unknown_fields"], serde_json::Value::Null);
    assert!(stderr.starts_with(warning));

    // 回路にも誤りがある
    let invalid =
        r#"{ "wires": [], "x": 1e999, "modules": [{ "def": "n", "in": [], "out": [] }] }"#;
    let (result, _, stderr) = run_circuit(invalid, &["-t", "0"]);
    assert_eq!(result.unwrap_err(), "sub-circuit-not-found");
    assert!(stderr.starts_with(warning));
    let (result, ..) = run_circuit(invalid, &["-t", "0", "--strict"]);
    assert_eq!(result.unwrap_err(), "unknown-field");
}
