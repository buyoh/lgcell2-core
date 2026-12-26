use std::collections::BTreeMap;
use std::convert::Infallible;
use std::mem::Discriminant;

use lgcell2_core::base::{ErrorInfo, Pos};
use lgcell2_core::circuit::Circuit;
use lgcell2_core::parser::json::parse_circuit_json;
use lgcell2_core::parser::schema::{CircuitJson, ComponentJson};
use lgcell2_core::parser::unknown_fields::find_unknown_fields;
use lgcell2_core::scenario::schema::{
    CellJson, EventJson, ExpectJson, ObserveJson, ObserveModeJson, ScenarioJson,
};
use lgcell2_core::scenario::{
    Header, JsonLinesSink, Mismatch, Scenario, ScenarioRun, ScenarioSink, ScenarioSummary,
    StateRecord, parse_scenario_json,
};

/// simulation 型テストの `check.json` 全体。既定の tick 数とケース一覧を持つ。
/// 打ち間違えたキーや旧形式のキーを黙って無視しないよう、未知のキーを拒否する。
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckFile {
    ticks: u64,
    /// 1 tick ごとに進める経過時間（ミリ秒、clock 用）。省略時は 0（clock は false のまま）。
    #[serde(default)]
    tick_duration_ms: u64,
    /// rand_in のシード。省略時は 0。
    #[serde(default)]
    seed: u64,
    /// `circuit.json` の未知のフィールドの場所。省略時はなし。`find_unknown_fields` の結果と一致すること。
    #[serde(default)]
    unknown_fields: Vec<String>,
    cases: Vec<TestCase>,
}

/// `check.json` の 1 ケース。初期値、ケース固有のコンポーネント、操作、期待値を持つ。
/// `initial` / `expected` のキーは `"x,y"`（ルート）または `"<インスタンスパス>:x,y"`（`parse_cell_key`）。
/// 打ち間違えたキー（`component` など）や旧形式のキー（`input` / `output`）でケースの一部が
/// 黙って捨てられないよう、未知のキーを拒否する。
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TestCase {
    name: String,
    #[serde(default)]
    ticks: Option<u64>,
    /// ファイルの `tick_duration_ms` の上書き。
    #[serde(default)]
    tick_duration_ms: Option<u64>,
    /// ファイルの `seed` の上書き。
    #[serde(default)]
    seed: Option<u64>,
    #[serde(default)]
    initial: BTreeMap<String, bool>,
    /// ケース固有のコンポーネント。circuit.json の components に上書きマージする（`merge_case_components`）。
    #[serde(default)]
    components: Vec<ComponentJson>,
    /// ボタンの操作など。シナリオの `events` と同じ形（docs/spec/scenario.md）。
    #[serde(default)]
    events: Vec<EventJson>,
    /// 最後の tick の値。
    #[serde(default)]
    expected: BTreeMap<String, bool>,
    /// ケースの説明（テストでは使わない）。
    #[serde(default, rename = "comment")]
    _comment: Option<String>,
}

/// `check.json` を読む。読み込み・パースの失敗は、原因のファイルを含むメッセージで返す。
fn read_check(test_dir: &str) -> Result<CheckFile, String> {
    let check_path = format!("resources/tests/{}/check.json", test_dir);
    let check_content = std::fs::read_to_string(&check_path)
        .map_err(|e| format!("Failed to read {}: {}", check_path, e))?;
    serde_json::from_str(&check_content)
        .map_err(|e| format!("Failed to parse {}: {}", check_path, e))
}

/// simulation 型テストの `check.json` のケース名を、書かれた順に返す。
pub fn case_names(test_dir: &str) -> Result<Vec<String>, String> {
    Ok(read_check(test_dir)?
        .cases
        .into_iter()
        .map(|case| case.name)
        .collect())
}

/// シミュレーション型テストケースを実行する。
///
/// ケースをシナリオに変換し、CLI の `--scenario` と同じランナー（`ScenarioRun`）で実行する。
pub fn test_simulation_case(test_dir: &str, case_name: &str) {
    let circuit_path = format!("resources/tests/{}/circuit.json", test_dir);
    let circuit_content = read_file(&circuit_path);

    let mut circuit_json: CircuitJson = serde_json::from_str(&circuit_content)
        .unwrap_or_else(|e| panic!("Failed to parse {}: {}", circuit_path, e));

    let mut check = read_check(test_dir).unwrap_or_else(|message| panic!("{message}"));
    let case_index = check
        .cases
        .iter()
        .position(|c| c.name == case_name)
        .unwrap_or_else(|| {
            panic!(
                "Test case '{}' not found in {}/check.json",
                case_name, test_dir
            )
        });
    let mut test_case = check.cases.swap_remove(case_index);

    // Bug fix (code-review 15): 以前はモジュールを含む回路を parse_circuit_json で構築し、
    // ケースの input / output を黙って捨てていた。またモジュールのない回路は TryFrom を
    // 再実装した独自の変換で構築していた。常にマージしてから Circuit::try_from を通す。
    merge_case_components(&mut circuit_json, std::mem::take(&mut test_case.components));
    let circuit = Circuit::try_from(circuit_json)
        .unwrap_or_else(|e| panic!("Failed to build circuit for test case {}: {}", case_name, e));

    let scenario = Scenario::try_from(case_to_scenario(&check, test_case))
        .unwrap_or_else(|e| panic!("Invalid test case {}: {}", case_name, e));
    let run = ScenarioRun::new(circuit, &scenario)
        .unwrap_or_else(|e| panic!("Invalid test case {}: {}", case_name, e));
    let mut sink = CollectSink::default();
    let Ok(summary) = run.run(&mut sink);
    assert!(
        summary.passed(),
        "Mismatches found in test case {}:\n{}",
        case_name,
        sink.mismatches.join("\n")
    );
}

/// simulation 型テストの `circuit.json` の未知のフィールドが、`check.json` の `unknown_fields` と一致することを確かめる。
/// 検出の表（`parser/unknown_fields.rs`）と DTO のずれ、テストの回路の打ち間違いを見つける。
pub fn test_unknown_fields(test_dir: &str) {
    let circuit = read_file(&format!("resources/tests/{}/circuit.json", test_dir));
    let check = read_check(test_dir).unwrap_or_else(|message| panic!("{message}"));
    assert_unknown_fields(&circuit, &check.unknown_fields);
}

fn assert_unknown_fields(circuit: &str, expected: &[String]) {
    let mut found: Vec<_> = find_unknown_fields(circuit)
        .expect("circuit.json is readable as JSON")
        .into_iter()
        .map(|field| field.path)
        .collect();
    found.sort();
    let mut expected = expected.to_vec();
    expected.sort();
    assert_eq!(found, expected, "unknown fields in circuit.json");
}

/// `check.json` のケースをシナリオに変換する。
///
/// `initial` は tick 0 の `set_cell` にして `events` より前に置く（同じ tick の操作は書かれた順に適用される）。
fn case_to_scenario(check: &CheckFile, case: TestCase) -> ScenarioJson {
    let set_initial = |(key, &value): (&String, &bool)| {
        let CellJson { instance, target } = parse_cell_key(key);
        EventJson::SetCell {
            tick: 0,
            instance,
            target,
            value,
        }
    };
    let expect_last = |(key, &value): (&String, &bool)| {
        let CellJson { instance, target } = parse_cell_key(key);
        ExpectJson {
            tick: None,
            instance,
            target,
            value,
        }
    };
    ScenarioJson {
        ticks: case.ticks.unwrap_or(check.ticks),
        tick_duration_ms: case.tick_duration_ms.unwrap_or(check.tick_duration_ms),
        seed: case.seed.unwrap_or(check.seed),
        events: case
            .initial
            .iter()
            .map(set_initial)
            .chain(case.events)
            .collect(),
        expect: case.expected.iter().map(expect_last).collect(),
        observe: ObserveJson {
            mode: ObserveModeJson::None,
            cells: None,
        },
    }
}

/// 検証の不一致を、表示用の文字列にして集める Sink。
#[derive(Default)]
struct CollectSink {
    mismatches: Vec<String>,
}

impl ScenarioSink for CollectSink {
    type Error = Infallible;

    fn header(&mut self, _: &Header<'_>) -> Result<(), Infallible> {
        Ok(())
    }

    fn state(&mut self, _: &StateRecord<'_>) -> Result<(), Infallible> {
        Ok(())
    }

    fn mismatch(&mut self, mismatch: &Mismatch<'_>) -> Result<(), Infallible> {
        self.mismatches.push(format!("{mismatch:?}"));
        Ok(())
    }

    fn summary(&mut self, _: &ScenarioSummary) -> Result<(), Infallible> {
        Ok(())
    }
}

/// scenario 型テストケースを実行する。`circuit_dir` の `circuit.json` に `test_dir` の `scenario.json` を与え、
/// 出力（JSON Lines）を `expected.jsonl` と行ごとに JSON として比べる。
/// `expected_error.json` があれば、代わりにシナリオのエラーを確かめる。
pub fn test_scenario_case(test_dir: &str, circuit_dir: &str) {
    let circuit_path = format!("resources/tests/{}/circuit.json", circuit_dir);
    let circuit_content = read_file(&circuit_path);
    assert_unknown_fields(&circuit_content, &[]);
    let circuit = parse_circuit_json(&circuit_content)
        .unwrap_or_else(|e| panic!("Failed to build {}: {}", circuit_path, e));
    let scenario = read_file(&format!("resources/tests/{}/scenario.json", test_dir));
    let run = parse_scenario_json(&scenario).and_then(|s| ScenarioRun::new(circuit, &s));

    let error_path = format!("resources/tests/{}/expected_error.json", test_dir);
    if std::path::Path::new(&error_path).exists() {
        let info = run
            .expect_err(&format!("Scenario in {test_dir} should be rejected"))
            .info();
        check_scenario_error(&error_path, &info);
        return;
    }

    let run = run.unwrap_or_else(|e| panic!("Invalid scenario in {}: {}", test_dir, e));
    let mut sink = JsonLinesSink::new(Vec::new());
    run.run(&mut sink).expect("writing to memory cannot fail");
    let actual = String::from_utf8(sink.into_inner()).expect("output is UTF-8");
    let expected = read_file(&format!("resources/tests/{}/expected.jsonl", test_dir));

    let parse = |line: &str| -> serde_json::Value {
        serde_json::from_str(line).unwrap_or_else(|e| panic!("Invalid JSON line {line}: {e}"))
    };
    let (actual, expected): (Vec<_>, Vec<_>) = (
        actual.lines().map(parse).collect(),
        expected.lines().map(parse).collect(),
    );
    for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
        assert!(
            a == e,
            "Output line {} of {} differs:\n  expected: {}\n  actual:   {}",
            i + 1,
            test_dir,
            e,
            a
        );
    }
    assert_eq!(
        actual.len(),
        expected.len(),
        "Number of output lines of {} differs",
        test_dir
    );
}

/// シナリオのエラーを `expected_error.json` と比べる。
fn check_scenario_error(expected_path: &str, info: &ErrorInfo) {
    /// scenario 型テストの `expected_error.json`。
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ExpectedScenarioError {
        /// 安定したエラーコード（`ScenarioError::code()`）。
        code: String,
        /// メッセージに含まれるべき部分文字列。
        error_contains: String,
    }

    let expected: ExpectedScenarioError = serde_json::from_str(&read_file(expected_path))
        .unwrap_or_else(|e| panic!("Failed to parse {}: {}", expected_path, e));
    assert_eq!(info.code, expected.code, "error code mismatch: {info:?}");
    assert!(
        info.message.contains(&expected.error_contains),
        "Error message '{}' does not contain expected substring '{}'",
        info.message,
        expected.error_contains
    );
}

fn read_file(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("Failed to read {}: {}", path, e))
}

/// ケース固有のコンポーネントを、circuit.json の components に上書きマージする。
/// 分類・インスタンスパス・target が同じものは circuit.json 側を取り除き、ケース側を使う。
/// 分類は、入力（generator・ボタン・rand_in・clock）なら 1 つ、出力なら種類ごと（tester・cell_light・cell_color3_light）。
/// 入力は同じセルに 1 つしか置けないので、ケースでボタン・rand_in・clock を generator に置き換えられる。
/// 出力は種類が違えば同じセルに置けるので、tester と表示コンポーネントは互いを置き換えない。
/// ケース側で同じものを 2 回書いた場合は、`Circuit::try_from` が重複として拒否する。
///
/// コンソールはシミュレーションに影響しない。ケースでボタンを generator に置き換えると、それを指す
/// コンソールボタンの参照が壊れる（`console-target-not-button`）ので、ケースが入力を持つときはコンソール（すべて）を外す。
/// tester だけのケースはボタンを置き換えないので、コンソールを残して検証する。
/// そのため、ケースが入力を持つときは、`events` でコンソールを指す操作（`console`・`index`）は使えない
/// （`scenario-unknown-console` になる）。
fn merge_case_components(circuit_json: &mut CircuitJson, case_components: Vec<ComponentJson>) {
    if case_components.iter().any(ComponentJson::is_input) {
        circuit_json.consoles.clear();
    }
    // tester はインスタンスの中も指せるので、インスタンスパスもキーに含める
    // （含めないと、ルートとインスタンスの同じローカル座標の tester が互いに置き換わる）
    fn key(c: &ComponentJson) -> (Option<Discriminant<ComponentJson>>, String, [i32; 2]) {
        let class = (!c.is_input()).then(|| std::mem::discriminant(c));
        (class, c.instance().to_string(), c.target())
    }
    let overridden: Vec<_> = case_components.iter().map(key).collect();
    circuit_json
        .components
        .retain(|c| !overridden.contains(&key(c)));
    circuit_json.components.extend(case_components);
}

/// `initial` / `expected` のキー（`"x,y"` または `"<インスタンスパス>:x,y"`）を読む。
/// インスタンス名は `:` を含みうるが、座標は含まないので、最後の `:` で分ける。
fn parse_cell_key(key: &str) -> CellJson {
    let (instance, pos) = key.rsplit_once(':').unwrap_or(("", key));
    let (x, y) = pos
        .split_once(',')
        .unwrap_or_else(|| panic!("Invalid position format: {}", key));
    let coord = |s: &str| -> i32 {
        s.trim()
            .parse()
            .unwrap_or_else(|e| panic!("Invalid coordinate in '{}': {}", key, e))
    };
    CellJson {
        instance: instance.to_string(),
        target: [coord(x), coord(y)],
    }
}

/// validation 型テストケースを実行する。
pub fn test_validation_case(test_dir: &str) {
    let circuit_path = format!("resources/tests/{}/circuit.json", test_dir);
    let circuit_content = std::fs::read_to_string(&circuit_path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", circuit_path, e));

    let expected_path = format!("resources/tests/{}/expected.json", test_dir);
    let expected_content = std::fs::read_to_string(&expected_path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", expected_path, e));

    /// parse_error 型テストの `expected.json`。エラーメッセージに含まれるべき部分文字列を持つ。
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ExpectedError {
        error_contains: String,
        /// 安定したエラーコード（`ParseError::code()`）。
        code: String,
        /// `InSubCircuit` をたどった定義名（外側から）。省略時はトップレベルのエラー（空）。
        #[serde(default)]
        sub_circuit_path: Vec<String>,
        /// 関係するセル `[x, y]`（`ErrorInfo::pos`）。キーがなければ検証しない、
        /// `null` なら `None` であること、`[x, y]` ならその値であること。
        #[serde(default, deserialize_with = "present")]
        pos: Option<Option<[i32; 2]>>,
        /// コンソールの名前（`ErrorInfo::console_name`）。`pos` と同じ 3 状態。
        #[serde(default, deserialize_with = "present")]
        console_name: Option<Option<String>>,
        /// コンソール部品の添字（`ErrorInfo::console_component_index`）。`pos` と同じ 3 状態。
        #[serde(default, deserialize_with = "present")]
        console_component_index: Option<Option<usize>>,
    }

    let expected: ExpectedError = serde_json::from_str(&expected_content)
        .unwrap_or_else(|e| panic!("Failed to parse {}: {}", expected_path, e));

    let result = parse_circuit_json(&circuit_content);
    let err = result.expect_err(&format!(
        "Circuit in {} should be rejected, but was accepted",
        test_dir
    ));
    let err_msg = err.to_string();
    assert!(
        err_msg.contains(&expected.error_contains),
        "Error message '{}' does not contain expected substring '{}'",
        err_msg,
        expected.error_contains
    );
    let info = err.info();
    assert_eq!(
        info.code, expected.code,
        "error code mismatch in {}",
        test_dir
    );
    assert_eq!(
        info.sub_circuit_path, expected.sub_circuit_path,
        "sub_circuit_path mismatch in {}",
        test_dir
    );
    if let Some(pos) = expected.pos {
        assert_eq!(
            info.pos,
            pos.map(|[x, y]| Pos::new(x, y)),
            "pos mismatch in {}",
            test_dir
        );
    }
    if let Some(console_name) = expected.console_name {
        assert_eq!(
            info.console_name, console_name,
            "console_name mismatch in {}",
            test_dir
        );
    }
    if let Some(console_component_index) = expected.console_component_index {
        assert_eq!(
            info.console_component_index, console_component_index,
            "console_component_index mismatch in {}",
            test_dir
        );
    }
}

/// キーがあれば `Some(値)`（`null` は `Some(None)`）。キーがなければ `#[serde(default)]` で `None`。
/// 「検証しない」（キーなし）と「`None` であること」（`null`）を区別するために使う。
fn present<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    <Option<T> as serde::Deserialize>::deserialize(deserializer).map(Some)
}
