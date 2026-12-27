use serde::{Deserialize, Serialize};
use tsify_next::Tsify;

/// 展開サイズの上限の指定（`fromJson` / コンストラクタの `limits` 引数）。
///
/// 上限は引き下げだけができる。省略した項目と、ビルド定数の上限（`ExpansionLimits::DEFAULT`）を
/// 超える値は、ビルド定数の上限になる。
#[derive(Debug, Default, Deserialize, Tsify)]
pub struct WasmExpansionLimits {
    /// 展開セル数の上限。
    #[serde(default)]
    #[tsify(optional)]
    pub cells: Option<u64>,
    /// 展開後のワイヤ数の上限。
    #[serde(default)]
    #[tsify(optional)]
    pub wires: Option<u64>,
    /// インスタンス数の上限。
    #[serde(default)]
    #[tsify(optional)]
    pub instances: Option<u64>,
    /// モジュールのネストの深さの上限。
    #[serde(default)]
    #[tsify(optional)]
    pub depth: Option<u32>,
}

impl From<WasmExpansionLimits> for crate::circuit::ExpansionLimits {
    fn from(limits: WasmExpansionLimits) -> Self {
        let d = Self::DEFAULT;
        Self::lowered(
            limits.cells.unwrap_or(d.cells),
            limits.wires.unwrap_or(d.wires),
            limits.instances.unwrap_or(d.instances),
            limits.depth.unwrap_or(d.depth),
        )
    }
}

/// ボタンの種類（回路 JSON の `type` と同じ文字列）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum WasmButtonKind {
    ToggleBtn,
    PulseBtn,
    PushBtn,
}

impl From<crate::circuit::ButtonKind> for WasmButtonKind {
    fn from(kind: crate::circuit::ButtonKind) -> Self {
        match kind {
            crate::circuit::ButtonKind::Toggle => Self::ToggleBtn,
            crate::circuit::ButtonKind::Pulse => Self::PulseBtn,
            crate::circuit::ButtonKind::Push => Self::PushBtn,
        }
    }
}

/// ボタン（インタラクティブ入力）の情報（`getInteractiveInputs`）。
#[derive(Debug, Serialize, Tsify)]
#[tsify(into_wasm_abi)]
pub struct WasmInteractiveInput {
    /// インスタンスパス。空文字列ならルート。
    pub instance: String,
    /// インスタンスの定義のローカル座標。
    pub x: i32,
    pub y: i32,
    pub kind: WasmButtonKind,
    /// 現在の値（次の tick で書き込まれる値）。pulse は tick の完了後 false。
    pub value: bool,
}

/// 出力コンポーネントの種類（回路 JSON の `type` と同じ文字列）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum WasmOutputKind {
    Tester,
    CellLight,
    /// 3 bit カラーライト。座標は左上（R 端子）。
    CellColor3Light,
}

impl From<crate::circuit::OutputKind> for WasmOutputKind {
    fn from(kind: crate::circuit::OutputKind) -> Self {
        match kind {
            crate::circuit::OutputKind::Tester => Self::Tester,
            crate::circuit::OutputKind::CellLight => Self::CellLight,
            crate::circuit::OutputKind::CellColor3Light => Self::CellColor3Light,
        }
    }
}

/// 出力コンポーネントの情報（`getOutputComponents`）。
#[derive(Debug, Serialize, Tsify)]
#[tsify(into_wasm_abi)]
pub struct WasmOutputComponent {
    /// インスタンスパス。空文字列ならルート（tester の `instance`、または定義の中の表示コンポーネントのインスタンス）。
    pub instance: String,
    /// インスタンスの定義のローカル座標。cell_color3_light は左上（R 端子）。
    pub x: i32,
    pub y: i32,
    pub kind: WasmOutputKind,
}

/// コンソールの配置（`getConsoles` の要素）。回路 JSON の `consoles[]` と同じ形で、参照先の種類（`kind`）を解決して加える。
#[derive(Debug, Serialize, Tsify)]
#[tsify(into_wasm_abi)]
pub struct WasmConsole {
    /// コンソール名（回路の中で一意）。GUI がコンソールを指す識別子。
    pub name: String,
    /// 表示用の名前。回路 JSON で省略したときはキーがない（GUI は name を表示する）。
    #[serde(skip_serializing_if = "Option::is_none")]
    #[tsify(optional)]
    pub title: Option<String>,
    /// ビューポートの [幅, 高さ]。
    pub viewport: [f64; 2],
    /// コンソール部品。回路 JSON の `consoles[].components` の順（描画順。後ろが上）。
    pub components: Vec<WasmConsoleComponent>,
}

/// コンソール部品（`type` で区別する）。`pos` は左上の位置、`size` は大きさ（ビューポートと同じ単位）。
///
/// 既存の戻り値型は座標を平らな `x` / `y` で返すが、コンソール部品は位置・大きさ・参照先の 3 つの座標を持ち、
/// 平らにすると名前がぶつかるので、回路 JSON の `consoles[].components` と同じ配列の形にそろえる。
#[derive(Debug, Serialize, Tsify)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WasmConsoleComponent {
    Button {
        pos: [f64; 2],
        size: [f64; 2],
        #[serde(skip_serializing_if = "Option::is_none")]
        #[tsify(optional)]
        label: Option<String>,
        /// インスタンスパス。空文字列ならルート（回路 JSON で省略した場合も空文字列）。
        instance: String,
        /// 参照するボタンの target（インスタンスの定義のローカル座標）。
        target: [i32; 2],
        /// 参照するボタンの種類。押したときの挙動（toggle / pulse / push）を決める。
        kind: WasmButtonKind,
        /// 表示に使うライト。回路 JSON で省略したときはキーがなく、ボタンのセルの値で表示する。
        #[serde(skip_serializing_if = "Option::is_none")]
        #[tsify(optional)]
        light: Option<WasmConsoleLightRef>,
    },
    Light {
        pos: [f64; 2],
        size: [f64; 2],
        #[serde(skip_serializing_if = "Option::is_none")]
        #[tsify(optional)]
        label: Option<String>,
        /// インスタンスパス。空文字列ならルート。
        instance: String,
        /// 参照するライトの target（cell_color3_light は左上）。
        target: [i32; 2],
        /// 参照する出力コンポーネントの種類（`cell_light` / `cell_color3_light`）。
        kind: WasmOutputKind,
        /// ライトの形。回路 JSON で省略・`null` のときは `circle`（常にキーがある）。
        shape: WasmConsoleLightShape,
    },
    Window {
        pos: [f64; 2],
        size: [f64; 2],
        #[serde(skip_serializing_if = "Option::is_none")]
        #[tsify(optional)]
        label: Option<String>,
        /// 映すルート回路の領域（含む-含む）。
        region: WasmConsoleRegion,
    },
}

/// コンソールの light の形（`circle` = 部品の矩形に内接する円、`rect` = 部品の矩形）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum WasmConsoleLightShape {
    Circle,
    Rect,
}

impl From<crate::circuit::ConsoleLightShape> for WasmConsoleLightShape {
    fn from(shape: crate::circuit::ConsoleLightShape) -> Self {
        match shape {
            crate::circuit::ConsoleLightShape::Circle => Self::Circle,
            crate::circuit::ConsoleLightShape::Rect => Self::Rect,
        }
    }
}

/// コンソールの button の表示に使うライトの参照。
#[derive(Debug, Serialize, Tsify)]
pub struct WasmConsoleLightRef {
    /// インスタンスパス。空文字列ならルート。
    pub instance: String,
    /// 参照するライトの target（cell_color3_light は左上）。
    pub target: [i32; 2],
    /// 参照する出力コンポーネントの種類（`cell_light` / `cell_color3_light`）。
    pub kind: WasmOutputKind,
}

/// ウィンドウが映す矩形領域（含む-含む）。
#[derive(Debug, Serialize, Tsify)]
pub struct WasmConsoleRegion {
    pub min: [i32; 2],
    pub max: [i32; 2],
}

/// 単一セルの状態。
#[derive(Debug, Serialize, Tsify)]
#[tsify(into_wasm_abi)]
pub struct WasmCellState {
    pub x: i32,
    pub y: i32,
    pub value: bool,
}

/// tick 実行後の結果。
/// `tick` は完了した tick 数（`currentTick` と同じ。tick 番号ではない）で、JavaScript では `bigint`。
//
// Bug fix: 以前は `large_number_types_as_bigints` を指定しておらず、`tick` は JS の
// `number` になっていた。serde-wasm-bindgen の既定の設定では 2^53 − 1 を超える u64 は
// シリアライズエラーとなり、tsify-next がそのエラーで panic していた（release では abort）。
// `large_number_types_as_bigints` を指定し、常に `bigint` として変換する。
// この属性は TS の型定義と変換設定の両方を決めるため、両者はずれない。
#[derive(Debug, Serialize, Tsify)]
#[tsify(into_wasm_abi, large_number_types_as_bigints)]
pub struct WasmTickResult {
    pub tick: u64,
    pub cells: Vec<WasmCellState>,
}

/// ステップ分割実行の結果。
#[derive(Debug, Serialize, Tsify)]
#[tsify(into_wasm_abi)]
pub struct WasmStepRunResult {
    /// 実行したステップ（セル）数。`max_steps` 以下。
    pub steps_executed: u32,
    /// 完了した tick 数。0 または 1（`completed` と同値）。
    /// tick 番号が必要な場合は `currentTick` を使う。
    pub ticks_completed: u32,
    pub completed: bool,
}

/// 失敗時に throw されるエラーの追加プロパティ。
///
/// 実際に throw される値は `Error` インスタンスで、`message`（`Error` 標準）に加えて
/// このフィールドを持つ。内容は `crate::base::ErrorInfo` と同じで、フィールドを変えるときは両方をそろえる。
/// `missing_as_null`: `Option` の TS 型を `T | null` にし、`to_js_error` が出す `null` と一致させる。
#[derive(Debug, Serialize, Tsify)]
#[tsify(missing_as_null)]
pub struct WasmErrorInfo {
    /// 安定したエラーコード（kebab-case）。
    pub code: String,
    pub message: String,
    /// `InSubCircuit` をたどったサブ回路定義名（外側から）。
    pub sub_circuit_path: Vec<String>,
    /// 関係するセル `[x, y]`。サブ回路内のエラーでは最も内側の定義の座標系。
    pub pos: Option<[i32; 2]>,
    /// JSON 構文・スキーマエラーの位置。行は 1 始まり、列は行頭からのバイト数（EOF では 0 もありうる）。
    pub line: Option<usize>,
    pub column: Option<usize>,
    /// 関係するコンソールの名前。コンソールの幾何・参照のエラーと `duplicate-console-name` が持つ。
    pub console_name: Option<String>,
    /// 関係するコンソール部品の添字（`consoles[].components` の 0 始まり）。コンソールの部品のエラーだけが持つ。
    pub console_component_index: Option<usize>,
    /// シナリオ JSON の中の場所。シナリオは WASM に公開していないので、常に `null`。
    pub scenario_location: Option<String>,
}

impl From<crate::base::ErrorInfo> for WasmErrorInfo {
    fn from(info: crate::base::ErrorInfo) -> Self {
        Self {
            code: info.code.to_string(),
            message: info.message,
            sub_circuit_path: info.sub_circuit_path,
            pos: info.pos.map(|p| [p.x, p.y]),
            line: info.line,
            column: info.column,
            console_name: info.console_name,
            console_component_index: info.console_component_index,
            scenario_location: info.scenario_location,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 回帰テスト: WasmTickResult.tick は既定の設定では 2^53 超でシリアライズエラーとなり
    // tsify-next が panic していた。`large_number_types_as_bigints` が有効であれば、
    // serde-wasm-bindgen 0.6.5 の `serialize_u64` は常に `Ok(BigInt)` を返す（ser.rs）。
    // 2^53 超の値で実際に変換するには JS の実行環境が必要なため、ここでは属性が
    // 有効であること（変換設定と TS の型定義）を確認する。

    #[test]
    fn tick_result_serializes_large_numbers_as_bigint() {
        // 設定は定数なので、コンパイル時に検査する（clippy::assertions_on_constants）
        const { assert!(<WasmTickResult as Tsify>::SERIALIZATION_CONFIG.large_number_types_as_bigints) };
    }

    #[test]
    fn tick_result_declares_tick_as_bigint() {
        let decl = <WasmTickResult as Tsify>::DECL;
        // doc コメントにも `tick: bigint` が含まれるため、interface のフィールド宣言（`;` 付き）で確認する
        assert!(decl.contains("tick: bigint;"), "unexpected DECL: {decl}");
        assert!(!decl.contains("tick: number;"), "unexpected DECL: {decl}");
    }
}
