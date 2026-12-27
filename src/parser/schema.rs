//! 回路 JSON（スキーマ v2）の入力モデル（DTO）。WASM の型付き入力も兼ねる。
//!
//! wasm feature のときは Tsify を derive し、TS の型定義を出力する（型定義のためだけで、
//! `from_wasm_abi` は付けない。WASM 側は `JsValue` で受け取り、自分で変換する）。
//! スキーマは docs/spec/circuit-json.md を参照。
//!
//! フィールドを足したら、未知のフィールドの検出の表（`unknown_fields.rs`）と、全フィールドを書いた
//! リソーステスト（`resources/tests/simulation/schema/all_fields/circuit.json`）にも足す。

use std::collections::HashMap;

use serde::{Deserialize, Deserializer};

/// 回路 JSON（スキーマ v2）のルート。WASM の型付き入力も兼ねる。
#[derive(Debug, Default, Clone, Deserialize)]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify), tsify(hashmap_as_object))]
pub struct CircuitJson {
    pub wires: Vec<WireJson>,
    /// generator / tester / ボタン（toggle_btn・pulse_btn・push_btn）/ rand_in / clock / cell_light / cell_color3_light。
    #[serde(default)]
    pub components: Vec<ComponentJson>,
    #[serde(default)]
    pub modules: Vec<ModuleJson>,
    /// 定義のマップ。キーの重複はエラー（コード `json`）。
    #[serde(default, deserialize_with = "deserialize_defs")]
    pub defs: HashMap<String, DefJson>,
    /// コンソール（GUI 向けの操作画面）の配列。配列の順が表示順。省略は空（`null` は json エラー）。
    /// docs/spec/circuit-json.md の「Console オブジェクト」。定義（`defs.<name>`）には置けない
    /// （定義に書いても、ルートに旧形式の `console`（単数）を書いても、未知のフィールドとして無視する）。
    #[serde(default)]
    pub consoles: Vec<ConsoleJson>,

    // 旧スキーマのフィールド。現れた時点でデシリアライズエラーにする。
    #[serde(default, rename = "input", deserialize_with = "reject_root_input")]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_input: Option<LegacyField>,
    #[serde(default, rename = "output", deserialize_with = "reject_root_output")]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_output: Option<LegacyField>,
    #[serde(default, rename = "subs", deserialize_with = "reject_subs")]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_subs: Option<LegacyField>,
    // 旧 WASM 型付き入力（WasmCircuitInput）と、さらに古い回路 JSON のフィールド。
    // 未移行の呼び出し元が generator のない回路を黙って構築しないよう、同じく拒否する。
    #[serde(default, rename = "generators", deserialize_with = "reject_generators")]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_generators: Option<LegacyField>,
    #[serde(default, rename = "testers", deserialize_with = "reject_testers")]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_testers: Option<LegacyField>,
    #[serde(
        default,
        rename = "sub_circuits",
        deserialize_with = "reject_sub_circuits"
    )]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_sub_circuits: Option<LegacyField>,
}

/// モジュール（定義を親に配置したもの）。
#[derive(Debug, Default, Clone, Deserialize)]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub struct ModuleJson {
    /// インスタンス名（任意）。同じ本体の中で一意。インスタンスパス（例: `adder0/ha1`）で使う。
    #[serde(default)]
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub name: Option<String>,
    /// 参照する定義名（`defs` のキー）。
    pub def: String,
    /// モジュールの入力ポート（親座標）。
    #[serde(rename = "in")]
    pub input: Vec<[i32; 2]>,
    /// モジュールの出力ポート（親座標）。
    #[serde(rename = "out")]
    pub output: Vec<[i32; 2]>,

    // 旧スキーマのフィールド。
    #[serde(default, rename = "type", deserialize_with = "reject_module_type")]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_type: Option<LegacyField>,
    #[serde(
        default,
        rename = "sub_circuit",
        deserialize_with = "reject_module_sub_circuit"
    )]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_sub_circuit: Option<LegacyField>,
    #[serde(default, rename = "input", deserialize_with = "reject_module_input")]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_input: Option<LegacyField>,
    #[serde(default, rename = "output", deserialize_with = "reject_module_output")]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_output: Option<LegacyField>,
}

/// 定義（`defs.<name>`）。
#[derive(Debug, Default, Clone, Deserialize)]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub struct DefJson {
    pub wires: Vec<WireJson>,
    /// 定義の入力ポート（定義ローカル座標）。
    #[serde(rename = "in")]
    pub input: Vec<[i32; 2]>,
    /// 定義の出力ポート（定義ローカル座標）。
    #[serde(rename = "out")]
    pub output: Vec<[i32; 2]>,
    /// ネストしたモジュール。
    #[serde(default)]
    pub modules: Vec<ModuleJson>,
    /// 定義の中の UI コンポーネント（ボタン・rand_in・clock・cell_light・cell_color3_light）。インスタンスごとに実体化される。
    #[serde(default)]
    pub components: Vec<DefComponentJson>,

    // 旧スキーマのフィールド。
    #[serde(default, rename = "sub_input", deserialize_with = "reject_sub_input")]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_sub_input: Option<LegacyField>,
    #[serde(default, rename = "sub_output", deserialize_with = "reject_sub_output")]
    #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
    pub legacy_sub_output: Option<LegacyField>,
}

/// ワイヤ。数が多いので、JSON のキーと極性の値は 1 文字にする。
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub struct WireJson {
    /// 入力元セルの座標。
    #[serde(rename = "s")]
    pub src: [i32; 2],
    /// 出力先セルの座標。
    #[serde(rename = "d")]
    pub dst: [i32; 2],
    /// 極性。
    #[serde(rename = "k")]
    pub kind: WireKindJson,
    /// 遅延の有無の宣言（省略可）。遅延は座標で決まり（`d < s` なら 1 tick）、宣言と違えば
    /// エラー（`wire-delay-mismatch`）。シミュレーションの意味は変えない。
    #[serde(default)]
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub expect_delayed: Option<bool>,
}

/// ワイヤの極性（`p` = positive、`n` = negative）。未知の値は serde のエラー（コード `json`）になる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub enum WireKindJson {
    #[serde(rename = "p")]
    Positive,
    #[serde(rename = "n")]
    Negative,
}

/// clock の切り替わりの間隔（秒）。8 種類以外の値（`"1/40"`、数値の `1` など）は serde のエラー（コード `json`）になる。
///
/// 数値を受け付けないのは、`"1"` と `1` の両方を書けると表記がぶれるため。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub enum ClockIntervalJson {
    #[serde(rename = "10")]
    Sec10,
    #[serde(rename = "5")]
    Sec5,
    #[serde(rename = "2")]
    Sec2,
    #[serde(rename = "1")]
    Sec1,
    #[serde(rename = "1/2")]
    Div2,
    #[serde(rename = "1/10")]
    Div10,
    #[serde(rename = "1/30")]
    Div30,
    #[serde(rename = "1/60")]
    Div60,
}

/// コンポーネント（`type` で区別する）。
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub enum ComponentJson {
    Generator {
        target: [i32; 2],
        pattern: String,
        #[serde(default, rename = "loop")]
        is_loop: bool,
    },
    Tester {
        target: [i32; 2],
        expected: String,
        #[serde(default, rename = "loop")]
        is_loop: bool,
        /// 観測対象のインスタンスパス（例: `"adder0/ha1"`）。省略・空ならルート回路で、
        /// 指定すると `target` はそのインスタンスの定義のローカル座標になる。
        #[serde(default)]
        #[cfg_attr(feature = "wasm", tsify(optional))]
        instance: Option<String>,
    },
    /// 押す度に値が切り替わるボタン（GUI から操作する。CLI では常に false）。
    ToggleBtn {
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    /// 押したあと 1 tick だけ true を出力するボタン。
    PulseBtn {
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    /// 押している間だけ true を出力するボタン。
    PushBtn {
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    /// 対象セルが true のとき点灯するライト（表示の指定だけで、シミュレーションに影響しない）。
    CellLight {
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    /// tick ごとに true / false を等確率で出力するランダム入力。値はシミュレータのシードで決まる。
    RandIn {
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    /// 経過時間に合わせて切り替わる入力。`interval` は切り替わりの間隔（秒）。
    Clock {
        target: [i32; 2],
        interval: ClockIntervalJson,
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    /// 3 端子（R = target、G = 右、B = 下）の値を 8 色で表示する 2×2 のライト（右下は端子のないマス）。
    CellColor3Light {
        /// 左上の座標（R 端子）。
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
}

impl ComponentJson {
    /// 対象セルの座標。
    pub fn target(&self) -> [i32; 2] {
        match self {
            ComponentJson::Generator { target, .. }
            | ComponentJson::Tester { target, .. }
            | ComponentJson::ToggleBtn { target, .. }
            | ComponentJson::PulseBtn { target, .. }
            | ComponentJson::PushBtn { target, .. }
            | ComponentJson::CellLight { target, .. }
            | ComponentJson::RandIn { target, .. }
            | ComponentJson::Clock { target, .. }
            | ComponentJson::CellColor3Light { target, .. } => *target,
        }
    }

    /// 観測対象のインスタンスパス。tester の `instance` だけが持ち、ほかは空。
    pub fn instance(&self) -> &str {
        match self {
            ComponentJson::Tester { instance, .. } => instance.as_deref().unwrap_or(""),
            ComponentJson::Generator { .. }
            | ComponentJson::ToggleBtn { .. }
            | ComponentJson::PulseBtn { .. }
            | ComponentJson::PushBtn { .. }
            | ComponentJson::CellLight { .. }
            | ComponentJson::RandIn { .. }
            | ComponentJson::Clock { .. }
            | ComponentJson::CellColor3Light { .. } => "",
        }
    }

    /// 入力コンポーネント（generator・ボタン・rand_in・clock）なら true、
    /// 出力（tester・cell_light・cell_color3_light）なら false。
    pub fn is_input(&self) -> bool {
        match self {
            ComponentJson::Generator { .. }
            | ComponentJson::ToggleBtn { .. }
            | ComponentJson::PulseBtn { .. }
            | ComponentJson::PushBtn { .. }
            | ComponentJson::RandIn { .. }
            | ComponentJson::Clock { .. } => true,
            ComponentJson::Tester { .. }
            | ComponentJson::CellLight { .. }
            | ComponentJson::CellColor3Light { .. } => false,
        }
    }
}

/// 定義（`defs.<name>.components`）の中に置ける UI コンポーネント（`type` で区別する）。
///
/// generator / tester はルートだけに置ける。この enum に含めないことで、serde の未知の variant
/// （コード `json`）として拒否し、TS の型でも書けないようにする。
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub enum DefComponentJson {
    ToggleBtn {
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    PulseBtn {
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    PushBtn {
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    CellLight {
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    /// tick ごとに true / false を等確率で出力するランダム入力。値はシミュレータのシードで決まる。
    RandIn {
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    /// 経過時間に合わせて切り替わる入力。`interval` は切り替わりの間隔（秒）。
    Clock {
        target: [i32; 2],
        interval: ClockIntervalJson,
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
    /// 3 端子（R = target、G = 右、B = 下）の値を 8 色で表示する 2×2 のライト（右下は端子のないマス）。
    CellColor3Light {
        /// 左上の座標（R 端子）。
        target: [i32; 2],
        /// UI コンポーネントは `instance` を持たない（`reject_ui_instance`）。
        #[serde(default, rename = "instance", deserialize_with = "reject_ui_instance")]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
}

/// コンソール（回路のグリッドとは別の、GUI 向けの操作画面）。
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub struct ConsoleJson {
    /// コンソール名（空でない、回路の中で一意）。GUI がコンソールを指す識別子。
    pub name: String,
    /// 表示用の名前（省略可、`null` も省略と同じ。値は検証しない）。
    #[serde(default)]
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub title: Option<String>,
    /// 基準サイズ `[幅, 高さ]`（正の有限の実数）。
    pub viewport: [f64; 2],
    /// コンソール部品（描画順。後ろが上）。
    #[serde(default)]
    pub components: Vec<ConsoleComponentJson>,
}

/// コンソール部品（`type` で区別する）。`pos` は左上の位置、`size` は大きさ（ビューポートと同じ単位）。
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub enum ConsoleComponentJson {
    /// 回路のボタン（toggle_btn・pulse_btn・push_btn）を操作する。
    Button {
        pos: [f64; 2],
        size: [f64; 2],
        /// 表示用の文字列（省略可）。
        #[serde(default)]
        #[cfg_attr(feature = "wasm", tsify(optional))]
        label: Option<String>,
        /// 操作するボタンの target（`instance` の定義のローカル座標）。
        target: [i32; 2],
        /// ボタンのあるインスタンスのパス。省略・空ならルート回路。
        #[serde(default)]
        #[cfg_attr(feature = "wasm", tsify(optional))]
        instance: Option<String>,
        /// 表示に使うライト（省略可）。省略すると、操作するボタンのセルの値で表示する。
        #[serde(default)]
        #[cfg_attr(feature = "wasm", tsify(optional))]
        light: Option<ConsoleLightRefJson>,
    },
    /// 回路のライト（cell_light・cell_color3_light）を表示する。
    Light {
        pos: [f64; 2],
        size: [f64; 2],
        /// 表示用の文字列（省略可）。
        #[serde(default)]
        #[cfg_attr(feature = "wasm", tsify(optional))]
        label: Option<String>,
        /// 表示する cell_light の target、または cell_color3_light の左上（`instance` の定義のローカル座標）。
        target: [i32; 2],
        /// ライトのあるインスタンスのパス。省略・空ならルート回路。
        #[serde(default)]
        #[cfg_attr(feature = "wasm", tsify(optional))]
        instance: Option<String>,
        /// ライトの形（省略可）。省略・`null` は円。
        #[serde(default)]
        #[cfg_attr(feature = "wasm", tsify(optional))]
        shape: Option<ConsoleLightShapeJson>,
    },
    /// ルート回路の矩形領域を映す。
    Window {
        pos: [f64; 2],
        size: [f64; 2],
        /// 表示用の文字列（省略可）。
        #[serde(default)]
        #[cfg_attr(feature = "wasm", tsify(optional))]
        label: Option<String>,
        /// 映すルート回路の領域（含む-含む）。
        region: ConsoleRegionJson,
        /// ウィンドウは `instance` を持たない（`reject_console_window_instance`）。
        #[serde(
            default,
            rename = "instance",
            deserialize_with = "reject_console_window_instance"
        )]
        #[cfg_attr(feature = "wasm", tsify(type = "never", optional))]
        unsupported_instance: Option<LegacyField>,
    },
}

/// コンソールの light の形（`circle` = 部品の矩形に内接する円、`rect` = 部品の矩形）。
/// 未知の値は serde のエラー（コード `json`）になる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub enum ConsoleLightShapeJson {
    Circle,
    Rect,
}

/// コンソールの button の `light`（ボタンの表示に使うライトの参照）。
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub struct ConsoleLightRefJson {
    /// cell_light の target、または cell_color3_light の左上（`instance` の定義のローカル座標）。
    pub target: [i32; 2],
    /// ライトのあるインスタンスのパス。省略・空ならルート回路（ボタンの `instance` は引き継がない）。
    #[serde(default)]
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub instance: Option<String>,
}

/// コンソールのウィンドウが映す矩形領域（含む-含む、セル単位）。
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
pub struct ConsoleRegionJson {
    pub min: [i32; 2],
    pub max: [i32; 2],
}

/// 受け付けないフィールドの型。値を持たない（`Option<LegacyField>` は常に None）。
/// 旧スキーマのフィールドと、UI コンポーネントの `instance` の拒否に使う。
#[derive(Debug, Clone, Copy)]
pub enum LegacyField {}

/// 旧スキーマのフィールドを拒否する関数を定義する。値は読まずにエラーを返す。
///
/// serde の構造体の Visitor は、キーを読んだ時点でそのフィールドをデシリアライズし、
/// 必須フィールドの欠落はマップを読み終えてから判定する。そのため、旧スキーマのオブジェクト
/// （`def` がなく `sub_circuit` がある、など）でも、`missing field` より先にこのエラーになる。
macro_rules! legacy_field_rejector {
    ($name:ident, $old:literal, $new:literal) => {
        fn $name<'de, D: Deserializer<'de>>(_: D) -> Result<Option<LegacyField>, D::Error> {
            Err(serde::de::Error::custom(concat!(
                "legacy schema field '",
                $old,
                "' is not supported; use '",
                $new,
                "'"
            )))
        }
    };
}

legacy_field_rejector!(reject_root_input, "input", "components");
legacy_field_rejector!(reject_root_output, "output", "components");
legacy_field_rejector!(reject_subs, "subs", "defs");
legacy_field_rejector!(reject_generators, "generators", "components");
legacy_field_rejector!(reject_testers, "testers", "components");
legacy_field_rejector!(reject_sub_circuits, "sub_circuits", "defs");
legacy_field_rejector!(reject_module_type, "type", "def");
legacy_field_rejector!(reject_module_sub_circuit, "sub_circuit", "def");
legacy_field_rejector!(reject_module_input, "input", "in");
legacy_field_rejector!(reject_module_output, "output", "out");
legacy_field_rejector!(reject_sub_input, "sub_input", "in");
legacy_field_rejector!(reject_sub_output, "sub_output", "out");

/// UI コンポーネント（ボタン・rand_in・clock・cell_light・cell_color3_light）の `instance` を拒否する。値は読まずにエラーを返す。
///
/// tester と同じつもりで `instance` を書くと、無視した場合はルートのセル（新しく作られる孤立したセルを
/// 含む）を指してしまう。インスタンスの中に置くには定義の `components` に置く。
fn reject_ui_instance<'de, D: Deserializer<'de>>(_: D) -> Result<Option<LegacyField>, D::Error> {
    Err(serde::de::Error::custom(
        "UI components (buttons, rand_in, clock, cell_light, cell_color3_light) do not support 'instance'; place them in the definition's components instead",
    ))
}

/// コンソールのウィンドウの `instance` を拒否する。値は読まずにエラーを返す。
///
/// 無視すると、インスタンスの中を映すつもりの指定で黙ってルートの領域を映してしまう（`reject_ui_instance` と同じ理由）。
fn reject_console_window_instance<'de, D: Deserializer<'de>>(
    _: D,
) -> Result<Option<LegacyField>, D::Error> {
    Err(serde::de::Error::custom(
        "console window does not support 'instance'; the region always refers to the root circuit",
    ))
}

/// `defs` を、キーの重複を拒否してデシリアライズする。
///
/// Bug fix (code-review 14): serde の既定の HashMap は重複キーを後勝ちで上書きするため、
/// 同名の定義を黙って受理していた。重複キーを serde のエラー（コード `json`）にする。
fn deserialize_defs<'de, D>(deserializer: D) -> Result<HashMap<String, DefJson>, D::Error>
where
    D: Deserializer<'de>,
{
    /// `defs` のマップを読み、キーの重複を検出する Visitor。
    struct DefsVisitor;

    impl<'de> serde::de::Visitor<'de> for DefsVisitor {
        type Value = HashMap<String, DefJson>;

        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a map of definitions")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut defs = HashMap::new();
            // キーを読んだ直後に重複を確かめる。next_entry で値まで読むと、
            // serde_json が付ける位置が値の末尾になり、重複したキーから離れる。
            while let Some(name) = map.next_key::<String>()? {
                if defs.contains_key(&name) {
                    return Err(serde::de::Error::custom(format!(
                        "duplicate def name: {name}"
                    )));
                }
                let def = map.next_value::<DefJson>()?;
                defs.insert(name, def);
            }
            Ok(defs)
        }
    }

    deserializer.deserialize_map(DefsVisitor)
}
