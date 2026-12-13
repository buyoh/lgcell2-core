use std::collections::BTreeMap;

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
    #[serde(default)]
    initial: BTreeMap<String, bool>,
    /// ケース固有の generator / tester。circuit.json の components に、種類と target 単位で上書きマージする。
    #[serde(default)]
    components: Vec<ComponentJson>,
    #[serde(default)]
    expected: BTreeMap<String, bool>,
    /// ケースの説明（テストでは使わない）。
    #[serde(default, rename = "comment")]
    _comment: Option<String>,
}

/// simulation 型テストの `check.json` のケース名を、書かれた順に返す。
/// 読み込み・パースの失敗は、原因のファイルを含むメッセージで返す。
pub fn case_names(test_dir: &str) -> Result<Vec<String>, String> {
    let check_path = format!("resources/tests/{}/check.json", test_dir);
    let check_content = std::fs::read_to_string(&check_path)
        .map_err(|e| format!("Failed to read {}: {}", check_path, e))?;
    let check: CheckFile = serde_json::from_str(&check_content)
        .map_err(|e| format!("Failed to parse {}: {}", check_path, e))?;
    Ok(check.cases.into_iter().map(|case| case.name).collect())
}

/// シミュレーション型テストケースを実行する
pub fn test_simulation_case(test_dir: &str, case_name: &str) {
    // 1. circuit.json を読み込み JSON モデルとしてパース
    let circuit_path = format!("resources/tests/{}/circuit.json", test_dir);
    let circuit_content = std::fs::read_to_string(&circuit_path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", circuit_path, e));

    let mut circuit_json: CircuitJson = serde_json::from_str(&circuit_content)
        .unwrap_or_else(|e| panic!("Failed to parse {}: {}", circuit_path, e));

    // 2. check.json を読み込みテストケースを取得
    let check_path = format!("resources/tests/{}/check.json", test_dir);
    let check_content = std::fs::read_to_string(&check_path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", check_path, e));

    let check: CheckFile = serde_json::from_str(&check_content)
        .unwrap_or_else(|e| panic!("Failed to parse {}: {}", check_path, e));
    let default_ticks = check.ticks;

    // ケース名に一致するテストケースを取得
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

    // 3. ケースのコンポーネントをマージし、本番と同じ経路（Circuit::try_from）で構築する
    //
    // Bug fix (code-review 15): 以前はモジュールを含む回路を parse_circuit_json で構築し、
    // ケースの input / output を黙って捨てていた。またモジュールのない回路は TryFrom を
    // 再実装した独自の変換で構築していた。常にマージしてから Circuit::try_from を通す。
    merge_case_components(&mut circuit_json, test_case.components);
    let circuit = Circuit::try_from(circuit_json)
        .unwrap_or_else(|e| panic!("Failed to build circuit for test case {}: {}", case_name, e));

    // 4. Simulator を作成して初期値を設定
    let mut sim = SimulatorSimple::new(circuit);

    for (pos_str, value) in &test_case.initial {
        let pos = parse_pos(pos_str);

        sim.set_cell(pos, *value)
            .unwrap_or_else(|e| panic!("Failed to set value at {}: {}", pos_str, e));
    }

    // 5. ticks 回実行（case に指定があれば優先）
    let ticks = test_case.ticks.unwrap_or(default_ticks) as u64;
    let mismatches = sim.run_with_verification(ticks);
    assert!(
        mismatches.is_empty(),
        "Tester mismatches found in test case {}: {:?}",
        case_name,
        mismatches
    );

    // 6. expected の各値を検証
    for (pos_str, expected_value) in &test_case.expected {
        let pos = parse_pos(pos_str);

        let actual_value = sim
            .last_output()
            .cells
            .get(&pos)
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
/// 種類（generator / tester）・インスタンスパス・target が同じものは circuit.json 側を取り除き、ケース側を使う。
/// ケース側で同じものを 2 回書いた場合は、`Circuit::try_from` が重複として拒否する。
fn merge_case_components(circuit_json: &mut CircuitJson, case_components: Vec<ComponentJson>) {
    // tester はインスタンスの中も指せるので、インスタンスパスもキーに含める
    // （含めないと、ルートとインスタンスの同じローカル座標の tester が互いに置き換わる）
    fn key(c: &ComponentJson) -> (bool, &str, [i32; 2]) {
        let instance = match c {
            ComponentJson::Generator { .. } => "",
            ComponentJson::Tester { instance, .. } => instance.as_deref().unwrap_or(""),
        };
        (
            matches!(c, ComponentJson::Generator { .. }),
            instance,
            c.target(),
        )
    }
    let overridden: Vec<(bool, String, [i32; 2])> = case_components
        .iter()
        .map(|c| {
            let (is_generator, instance, target) = key(c);
            (is_generator, instance.to_string(), target)
        })
        .collect();
    circuit_json.components.retain(|c| {
        let (is_generator, instance, target) = key(c);
        !overridden
            .iter()
            .any(|(g, i, t)| *g == is_generator && i == instance && *t == target)
    });
    circuit_json.components.extend(case_components);
}

fn parse_pos(pos_str: &str) -> Pos {
    let parts: Vec<&str> = pos_str.split(',').collect();
    assert!(parts.len() == 2, "Invalid position format: {}", pos_str);

    let x: i32 = parts[0]
        .trim()
        .parse()
        .unwrap_or_else(|e| panic!("Invalid x coordinate in '{}': {}", pos_str, e));
    let y: i32 = parts[1]
        .trim()
        .parse()
        .unwrap_or_else(|e| panic!("Invalid y coordinate in '{}': {}", pos_str, e));
    Pos::new(x, y)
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
        /// 関係するセル `[x, y]`（`ErrorInfo::pos`）。省略時は検証しない。
        pos: Option<[i32; 2]>,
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
    if let Some([x, y]) = expected.pos {
        assert_eq!(
            info.pos,
            Some(Pos::new(x, y)),
            "pos mismatch in {}",
            test_dir
        );
    }
}
