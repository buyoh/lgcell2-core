use std::collections::BTreeMap;
use std::mem::Discriminant;
use std::time::Duration;

use lgcell2_core::circuit::{Circuit, Pos};
use lgcell2_core::parser::json::parse_circuit_json;
use lgcell2_core::parser::schema::{CircuitJson, ComponentJson};
use lgcell2_core::simulation::{Simulator, SimulatorSimple};

/// simulation 型テストの `check.json` 全体。既定の tick 数とケース一覧を持つ。
/// 打ち間違えたキーや旧形式のキーを黙って無視しないよう、未知のキーを拒否する。
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckFile {
    ticks: usize,
    /// 1 tick ごとに進める経過時間（ミリ秒、clock 用）。省略時は 0（clock は false のまま）。
    #[serde(default)]
    tick_duration_ms: u64,
    cases: Vec<TestCase>,
}

/// `check.json` の 1 ケース。初期値、ケース固有のコンポーネント、期待値を持つ。
/// 打ち間違えたキー（`component` など）や旧形式のキー（`input` / `output`）でケースの一部が
/// 黙って捨てられないよう、未知のキーを拒否する。
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TestCase {
    name: String,
    #[serde(default)]
    ticks: Option<usize>,
    /// ファイルの `tick_duration_ms` の上書き。
    #[serde(default)]
    tick_duration_ms: Option<u64>,
    #[serde(default)]
    initial: BTreeMap<String, bool>,
    /// ケース固有のコンポーネント。circuit.json の components に上書きマージする（`merge_case_components`）。
    #[serde(default)]
    components: Vec<ComponentJson>,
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

/// シミュレーション型テストケースを実行する
pub fn test_simulation_case(test_dir: &str, case_name: &str) {
    let circuit_path = format!("resources/tests/{}/circuit.json", test_dir);
    let circuit_content = std::fs::read_to_string(&circuit_path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", circuit_path, e));

    let mut circuit_json: CircuitJson = serde_json::from_str(&circuit_content)
        .unwrap_or_else(|e| panic!("Failed to parse {}: {}", circuit_path, e));

    let check = read_check(test_dir).unwrap_or_else(|message| panic!("{message}"));
    let default_ticks = check.ticks;
    let default_tick_duration_ms = check.tick_duration_ms;
    let test_case = check
        .cases
        .into_iter()
        .find(|c| c.name == case_name)
        .unwrap_or_else(|| {
            panic!(
                "Test case '{}' not found in {}/check.json",
                case_name, test_dir
            )
        });

    // Bug fix (code-review 15): 以前はモジュールを含む回路を parse_circuit_json で構築し、
    // ケースの input / output を黙って捨てていた。またモジュールのない回路は TryFrom を
    // 再実装した独自の変換で構築していた。常にマージしてから Circuit::try_from を通す。
    merge_case_components(&mut circuit_json, test_case.components);
    let circuit = Circuit::try_from(circuit_json)
        .unwrap_or_else(|e| panic!("Failed to build circuit for test case {}: {}", case_name, e));

    let mut sim = SimulatorSimple::new(circuit);
    for (pos_str, value) in &test_case.initial {
        sim.set_cell(parse_pos(pos_str), *value)
            .unwrap_or_else(|e| panic!("Failed to set value at {}: {}", pos_str, e));
    }

    let ticks = test_case.ticks.unwrap_or(default_ticks) as u64;
    // tick k の開始時の経過時間が k × tick_duration_ms になるよう、tick の後に時間を進める
    // （0 なら run_with_verification と同じ）
    let delta = Duration::from_millis(
        test_case
            .tick_duration_ms
            .unwrap_or(default_tick_duration_ms),
    );
    let mut mismatches = Vec::new();
    for _ in 0..ticks {
        sim.tick();
        mismatches.extend(sim.verify_testers());
        sim.advance_time(delta);
    }
    assert!(
        mismatches.is_empty(),
        "Tester mismatches found in test case {}: {:?}",
        case_name,
        mismatches
    );

    for (pos_str, expected_value) in &test_case.expected {
        let actual_value = sim
            .last_output()
            .cells
            .get(&parse_pos(pos_str))
            .copied()
            .unwrap_or_else(|| panic!("Failed to get value at {}", pos_str));
        assert_eq!(
            actual_value, *expected_value,
            "Mismatch at {} in test case {}: expected {}, got {}",
            pos_str, case_name, expected_value, actual_value
        );
    }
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

fn parse_pos(pos_str: &str) -> Pos {
    let (x, y) = pos_str
        .split_once(',')
        .unwrap_or_else(|| panic!("Invalid position format: {}", pos_str));
    let coord = |s: &str| -> i32 {
        s.trim()
            .parse()
            .unwrap_or_else(|e| panic!("Invalid coordinate in '{}': {}", pos_str, e))
    };
    Pos::new(coord(x), coord(y))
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
