//! シナリオ JSON の入力モデル（DTO）。形式は docs/spec/scenario.md。
//!
//! 回路 JSON と違い、すべてのオブジェクトで未知のフィールドをエラーにする。
//! 値の範囲と参照の書き方の組み合わせは検証しない（`Scenario` の `TryFrom` が行う）。

use serde::{Deserialize, Deserializer};

/// シナリオ JSON のルート。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioJson {
    pub ticks: u64,
    /// 1 tick ごとに進める経過時間（ミリ秒、clock 用）。
    #[serde(default)]
    pub tick_duration_ms: u64,
    /// rand_in のシード。
    #[serde(default)]
    pub seed: u64,
    #[serde(default)]
    pub events: Vec<EventJson>,
    #[serde(default)]
    pub expect: Vec<ExpectJson>,
    #[serde(default)]
    pub observe: ObserveJson,
}

/// 操作 1 つ（`type` で区別する）。tick `tick` の開始前に適用する。
///
/// ボタンを指す操作は、（`instance`, `target`）か（`console`, `index`）のどちらかで参照を書く。
/// `deny_unknown_fields` と `flatten` は併用できないので、参照のフィールドを各バリアントに平らに持つ。
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum EventJson {
    /// GUI でボタンを押す操作。
    Press {
        tick: u64,
        #[serde(default)]
        instance: Option<String>,
        #[serde(default)]
        target: Option<[i32; 2]>,
        #[serde(default)]
        console: Option<String>,
        #[serde(default)]
        index: Option<usize>,
    },
    /// GUI でボタンを離す操作。
    Release {
        tick: u64,
        #[serde(default)]
        instance: Option<String>,
        #[serde(default)]
        target: Option<[i32; 2]>,
        #[serde(default)]
        console: Option<String>,
        #[serde(default)]
        index: Option<usize>,
    },
    /// ボタンの値をそのまま設定する。
    SetButton {
        tick: u64,
        #[serde(default)]
        instance: Option<String>,
        #[serde(default)]
        target: Option<[i32; 2]>,
        #[serde(default)]
        console: Option<String>,
        #[serde(default)]
        index: Option<usize>,
        value: bool,
    },
    /// セルの値を設定する。
    SetCell {
        tick: u64,
        #[serde(default)]
        instance: String,
        target: [i32; 2],
        value: bool,
    },
    /// 入力コンポーネントの出力を固定する。`null` で解除する。
    Force {
        tick: u64,
        #[serde(default)]
        instance: String,
        target: [i32; 2],
        /// キーの省略はエラーにする（書き忘れを解除として受け付けない）。`Option` のフィールドは省略すると
        /// `None` になるので、`deserialize_with` を付けて必須にする。
        #[serde(deserialize_with = "required_nullable")]
        value: Option<bool>,
    },
}

/// 期待値 1 つ。`tick` を省略すると最後の tick。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectJson {
    #[serde(default)]
    pub tick: Option<u64>,
    #[serde(default)]
    pub instance: String,
    pub target: [i32; 2],
    pub value: bool,
}

/// 出力する値の選び方。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObserveJson {
    #[serde(default)]
    pub mode: ObserveModeJson,
    /// 省略するとルートの全セル。
    #[serde(default)]
    pub cells: Option<Vec<CellSelectorJson>>,
}

/// 観測したセルの値の出し方。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObserveModeJson {
    #[default]
    Changes,
    All,
    Final,
    None,
}

/// 観測するセルの指定。領域（ルートだけ）か、セル 1 つ。
#[derive(Debug, Clone, Deserialize)]
#[serde(
    untagged,
    expecting = "expected {\"region\": {\"min\": [x, y], \"max\": [x, y]}} or {\"instance\": \"...\", \"target\": [x, y]} without other fields"
)]
pub enum CellSelectorJson {
    Region(RegionSelectorJson),
    Cell(CellJson),
}

/// ルート回路の矩形領域の指定。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionSelectorJson {
    pub region: RegionJson,
}

/// 矩形領域（含む-含む）。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionJson {
    pub min: [i32; 2],
    pub max: [i32; 2],
}

/// セルの参照（インスタンスパスと定義のローカル座標）。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellJson {
    #[serde(default)]
    pub instance: String,
    pub target: [i32; 2],
}

fn required_nullable<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<bool>, D::Error> {
    Option::deserialize(deserializer)
}
