use serde::Deserialize;
use std::env;
use std::fs;
use std::io::Write;
use std::path::Path;

/// `resources/tests/test-manifest.yaml` 全体。生成するテストの一覧を持つ。
#[derive(Debug, Deserialize)]
struct TestManifest {
    tests: Vec<TestCase>,
}

/// manifest の 1 エントリ。テスト名、種別（`simulation` / `parse_error`）、
/// `resources/tests/` からの相対パスを持つ。
#[derive(Debug, Deserialize)]
struct TestCase {
    name: String,
    #[serde(rename = "type")]
    test_type: String,
    path: String,
    #[serde(default)]
    comment: Option<String>,
}

fn main() {
    // YAML ファイルが変更されたら再ビルド
    println!("cargo:rerun-if-changed=resources/tests/test-manifest.yaml");
    println!("cargo:rerun-if-changed=resources/tests");

    generate_tests();
}

fn generate_tests() {
    let manifest_path = "resources/tests/test-manifest.yaml";
    let manifest_content =
        fs::read_to_string(manifest_path).expect("Failed to read test-manifest.yaml");

    let manifest: TestManifest =
        serde_yaml::from_str(&manifest_content).expect("Failed to parse test-manifest.yaml");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");
    let dest_path = Path::new(&out_dir).join("generated_tests.rs");
    let mut f = fs::File::create(&dest_path).expect("Failed to create generated_tests.rs");

    for test in manifest.tests {
        match test.test_type.as_str() {
            "simulation" => write_simulation_tests(&mut f, &test),
            "parse_error" => write_validation_test(&mut f, &test),
            _ => {
                panic!("Unknown test type: {}", test.test_type);
            }
        }
    }
}

/// manifest の comment を生成コードのコメント行にする。
/// 改行を含む場合も生成コードが壊れないよう、行ごとに `// ` を付ける。
fn comment_lines(comment: Option<&str>) -> String {
    comment
        .map(|comment| {
            comment
                .lines()
                .map(|line| format!("// {}\n", line))
                .collect()
        })
        .unwrap_or_default()
}

fn write_simulation_tests(f: &mut fs::File, test: &TestCase) {
    let comment_line = comment_lines(test.comment.as_deref());

    // resources/tests/{path}/check.json を読み込んでケース名を抽出
    let check_path = format!("resources/tests/{}/check.json", test.path);
    let check_content = fs::read_to_string(&check_path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", check_path, e));

    /// simulation 型テストの `check.json`。ケース名の抽出にのみ使う。
    #[derive(Deserialize)]
    struct CheckFile {
        cases: Vec<CaseEntry>,
    }

    /// `check.json` の 1 ケース（名前のみ読む）。
    #[derive(Deserialize)]
    struct CaseEntry {
        name: String,
    }

    let check: CheckFile = serde_json::from_str(&check_content)
        .unwrap_or_else(|e| panic!("Failed to parse {}: {}", check_path, e));

    for case in check.cases {
        writeln!(
            f,
            r#"{}#[test]
fn test_{}_{}_() {{
    test_simulation_case({:?}, {:?})
}}
"#,
            comment_line, test.name, case.name, test.path, case.name
        )
        .expect("Failed to write test function");
    }
}

fn write_validation_test(f: &mut fs::File, test: &TestCase) {
    let comment_line = comment_lines(test.comment.as_deref());

    writeln!(
        f,
        r#"{}#[test]
fn test_{}_() {{
    test_validation_case({:?})
}}
"#,
        comment_line, test.name, test.path
    )
    .expect("Failed to write test function");
}
