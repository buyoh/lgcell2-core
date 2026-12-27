//! 回路 JSON の未知のフィールドの検出。
//!
//! 回路の読み込み（`parse_circuit_json`）は、前方互換のため未知のフィールドを無視する。打ち間違い
//! （`componets` など）に気づけるよう、読み込みとは別に、既知のキーの表で `serde_json::Value` を走査する。
//!
//! 表は `schema.rs` の DTO と対応し、フィールドを足したら両方と、リソーステスト
//! `simulation/schema/all_fields`（全フィールドを書いた回路）を直す。表だけを忘れるとこのテストが失敗する
//! （DTO だけに足した場合は見つからない）。
//! `serde_ignored` は、内部タグ付きの enum（コンポーネント）の中のキーを報告できないので使わない。

use std::borrow::Cow;

use serde_json::{Map, Value};

/// 回路 JSON の未知のフィールド 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownField {
    /// JSON の中の場所。例: `$.componets`、`$.components[2].pattrn`、`$.defs["adder"].wires[0].kk`
    ///
    /// 表示用。長いキー・定義名は `…` で省略する（`MAX_NAME_CHARS`）。
    pub path: String,
}

/// 回路 JSON の文字列から未知のフィールドを探す。
///
/// 型が違うところや未知の `type` の中はたどらない（`parse_circuit_json` のエラーになる）。
///
/// `Value` として読めなければエラーを返す。ほとんどは構文の誤りで、`parse_circuit_json` もエラーになるが、
/// 未知のフィールドの値が `Value` で表せない（`1e999`、単独のサロゲート、深すぎる入れ子）だけなら、値を読み飛ばす
/// `parse_circuit_json` は成功する。「未知のフィールドはない」と区別できるよう、空を返さずにエラーにする。
pub fn find_unknown_fields(input: &str) -> Result<Vec<UnknownField>, serde_json::Error> {
    let root = serde_json::from_str::<Value>(input)?;
    let mut found = Vec::new();
    walk_object(&root, &ROOT, "$", &mut found);
    Ok(found)
}

/// 場所の表記に書くキー・定義名の最大の文字数。これより長い分は `…` にする。
///
/// Bug fix (scenario-runner のレビュー): 以前は名前をそのまま書いていた。場所は未知のフィールドごとに作るので、
/// 長い名前の定義の中に未知のフィールドが多数あると、メモリと警告の出力が（フィールドの数 × 名前の長さ）になり、
/// 1.3 MB の回路 JSON で 4 GB に達した。入れ子の深さは表で決まるので、名前を省略すれば場所の長さに上限が付く。
const MAX_NAME_CHARS: usize = 100;

/// オブジェクトの種類。
enum Shape {
    /// 既知のフィールドが決まっているオブジェクト。
    Plain(Fields),
    /// `type` の値で既知のフィールドが変わるオブジェクト。表は (`type` の値, フィールド)。
    Tagged(&'static [(&'static str, Fields)]),
}

/// 既知のフィールドと、その値の中のたどり方。
type Fields = &'static [(&'static str, Child)];

/// フィールドの値の中のたどり方。
enum Child {
    /// 中にオブジェクトを持たない（または、解析でエラーになる旧フィールド）。
    Leaf,
    Object(&'static Shape),
    /// オブジェクトの配列。
    Array(&'static Shape),
    /// 名前をキーとするオブジェクトのマップ。
    Map(&'static Shape),
}

use Child::{Array, Leaf, Object};

static ROOT: Shape = Shape::Plain(&[
    ("wires", Array(&WIRE)),
    ("components", Array(&COMPONENT)),
    ("modules", Array(&MODULE)),
    ("defs", Child::Map(&DEF)),
    ("consoles", Array(&CONSOLE)),
    // 旧スキーマのフィールド（解析でエラーになるので、未知のフィールドとしては報告しない）
    ("input", Leaf),
    ("output", Leaf),
    ("subs", Leaf),
    ("generators", Leaf),
    ("testers", Leaf),
    ("sub_circuits", Leaf),
]);

static WIRE: Shape = Shape::Plain(&[
    ("s", Leaf),
    ("d", Leaf),
    ("k", Leaf),
    ("expect_delayed", Leaf),
]);

static MODULE: Shape = Shape::Plain(&[
    ("name", Leaf),
    ("def", Leaf),
    ("in", Leaf),
    ("out", Leaf),
    // 旧スキーマのフィールド
    ("type", Leaf),
    ("sub_circuit", Leaf),
    ("input", Leaf),
    ("output", Leaf),
]);

static DEF: Shape = Shape::Plain(&[
    ("wires", Array(&WIRE)),
    ("in", Leaf),
    ("out", Leaf),
    ("modules", Array(&MODULE)),
    ("components", Array(&DEF_COMPONENT)),
    // 旧スキーマのフィールド
    ("sub_input", Leaf),
    ("sub_output", Leaf),
]);

/// ボタン・rand_in・ライト。`instance` は解析でエラーになる。
const UI_COMPONENT: Fields = &[("type", Leaf), ("target", Leaf), ("instance", Leaf)];

const CLOCK: Fields = &[
    ("type", Leaf),
    ("target", Leaf),
    ("interval", Leaf),
    ("instance", Leaf),
];

static COMPONENT: Shape = Shape::Tagged(&[
    (
        "generator",
        &[
            ("type", Leaf),
            ("target", Leaf),
            ("pattern", Leaf),
            ("loop", Leaf),
        ],
    ),
    (
        "tester",
        &[
            ("type", Leaf),
            ("target", Leaf),
            ("expected", Leaf),
            ("loop", Leaf),
            ("instance", Leaf),
        ],
    ),
    ("toggle_btn", UI_COMPONENT),
    ("pulse_btn", UI_COMPONENT),
    ("push_btn", UI_COMPONENT),
    ("cell_light", UI_COMPONENT),
    ("rand_in", UI_COMPONENT),
    ("clock", CLOCK),
    ("cell_color3_light", UI_COMPONENT),
]);

static DEF_COMPONENT: Shape = Shape::Tagged(&[
    ("toggle_btn", UI_COMPONENT),
    ("pulse_btn", UI_COMPONENT),
    ("push_btn", UI_COMPONENT),
    ("cell_light", UI_COMPONENT),
    ("rand_in", UI_COMPONENT),
    ("clock", CLOCK),
    ("cell_color3_light", UI_COMPONENT),
]);

static CONSOLE: Shape = Shape::Plain(&[
    ("name", Leaf),
    ("title", Leaf),
    ("viewport", Leaf),
    ("components", Array(&CONSOLE_COMPONENT)),
]);

static CONSOLE_COMPONENT: Shape = Shape::Tagged(&[
    (
        "button",
        &[
            ("type", Leaf),
            ("pos", Leaf),
            ("size", Leaf),
            ("label", Leaf),
            ("target", Leaf),
            ("instance", Leaf),
            ("light", Object(&CONSOLE_LIGHT_REF)),
        ],
    ),
    (
        "light",
        &[
            ("type", Leaf),
            ("pos", Leaf),
            ("size", Leaf),
            ("label", Leaf),
            ("target", Leaf),
            ("instance", Leaf),
            ("shape", Leaf),
        ],
    ),
    (
        "window",
        &[
            ("type", Leaf),
            ("pos", Leaf),
            ("size", Leaf),
            ("label", Leaf),
            ("region", Object(&REGION)),
            ("instance", Leaf),
        ],
    ),
]);

/// button の `light`。
static CONSOLE_LIGHT_REF: Shape = Shape::Plain(&[("target", Leaf), ("instance", Leaf)]);

static REGION: Shape = Shape::Plain(&[("min", Leaf), ("max", Leaf)]);

fn walk_object(value: &Value, shape: &Shape, path: &str, found: &mut Vec<UnknownField>) {
    let Value::Object(map) = value else { return };
    let Some(fields) = known_fields(map, shape) else {
        return;
    };
    for (key, value) in map {
        let path = field_path(path, key);
        match fields.iter().find(|(name, _)| name == key) {
            None => found.push(UnknownField { path }),
            Some((_, Leaf)) => {}
            Some((_, Object(shape))) => walk_object(value, shape, &path, found),
            Some((_, Array(shape))) => {
                for (i, item) in value.as_array().into_iter().flatten().enumerate() {
                    walk_object(item, shape, &format!("{path}[{i}]"), found);
                }
            }
            Some((_, Child::Map(shape))) => {
                for (name, item) in value.as_object().into_iter().flatten() {
                    walk_object(
                        item,
                        shape,
                        &format!("{path}[{}]", quoted(&abbreviated(name))),
                        found,
                    );
                }
            }
        }
    }
}

/// オブジェクトの既知のフィールド。`type` がない・未知なら `None`。
fn known_fields(map: &Map<String, Value>, shape: &Shape) -> Option<Fields> {
    match shape {
        Shape::Plain(fields) => Some(fields),
        Shape::Tagged(variants) => {
            let tag = map.get("type")?.as_str()?;
            variants
                .iter()
                .find(|(name, _)| *name == tag)
                .map(|(_, fields)| *fields)
        }
    }
}

/// `path` のオブジェクトの `key` の場所。識別子として書けないキーは `["..."]` にする。
fn field_path(path: &str, key: &str) -> String {
    let key = abbreviated(key);
    let is_identifier = key
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'$')
        && key.bytes().next().is_some_and(|b| !b.is_ascii_digit());
    if is_identifier {
        format!("{path}.{key}")
    } else {
        format!("{path}[{}]", quoted(&key))
    }
}

/// `MAX_NAME_CHARS` 文字を超える名前を省略する。
fn abbreviated(name: &str) -> Cow<'_, str> {
    match name.char_indices().nth(MAX_NAME_CHARS) {
        Some((end, _)) => Cow::Owned(format!("{}…", &name[..end])),
        None => Cow::Borrowed(name),
    }
}

/// JSON の文字列としての表記（引用符・エスケープ付き）。
fn quoted(s: &str) -> String {
    Value::from(s).to_string()
}

#[cfg(test)]
#[path = "unknown_fields_tests.rs"]
mod unknown_fields_tests;
