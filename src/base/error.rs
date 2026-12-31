/// Errors that occur during circuit structure validation.
///
/// variant を追加したら、`code()` に加えて `error_tests.rs` の `all_codes()` にも追加する。
#[derive(Debug, thiserror::Error)]
pub enum CircuitError {
    #[error("self-loop wire is not allowed: src={}, dst={}", .src, .dst)]
    SelfLoop {
        src: crate::base::Pos,
        dst: crate::base::Pos,
    },

    #[error("wire src does not exist in cells: {0}")]
    WireSrcNotFound(crate::base::Pos),

    #[error("wire dst does not exist in cells: {0}")]
    WireDstNotFound(crate::base::Pos),

    #[error("duplicate wire is not allowed: src={}, dst={}", .src, .dst)]
    DuplicateWire {
        src: crate::base::Pos,
        dst: crate::base::Pos,
    },

    /// ワイヤの遅延の宣言（回路 JSON の `expect_delayed`）が、座標で決まる遅延と違う。
    #[error(
        "wire is {} by coordinates but declared \"expect_delayed\": {declared}: src={src}, dst={dst}",
        if *.declared { "not delayed" } else { "delayed" }
    )]
    WireDelayMismatch {
        src: crate::base::Pos,
        dst: crate::base::Pos,
        declared: bool,
    },

    #[error("input target {0} must not have incoming wires")]
    InputTargetHasIncomingWires(crate::base::Pos),

    #[error("duplicate input target is not allowed: {0}")]
    DuplicateInputTarget(crate::base::Pos),

    #[error("generator pattern must not be empty: {0}")]
    EmptyGeneratorPattern(crate::base::Pos),

    #[error("duplicate output target is not allowed: {0}")]
    DuplicateOutputTarget(crate::base::Pos),

    /// tester の期待パターンが空。pos は観測対象（instance が空でなければ、そのインスタンスの定義のローカル座標）。
    #[error("tester expected pattern must not be empty: {pos}{}", in_instance(.instance))]
    EmptyTesterPattern {
        pos: crate::base::Pos,
        instance: String,
    },

    #[error("module output {0} must not have incoming wires")]
    ModuleOutputHasIncomingWires(crate::base::Pos),

    #[error("duplicate module output: {0}")]
    DuplicateModuleOutput(crate::base::Pos),

    #[error("module output {0} must not be an input component target")]
    ModuleOutputIsInputTarget(crate::base::Pos),

    /// pos はモジュールの位置（`module_anchor`）。def は参照する定義名。
    #[error(
        "module output column x ({out_x}) must be greater than module input column x ({in_x}){}",
        module_location(.def, Some(*.pos))
    )]
    ModuleOutputBeforeInput {
        in_x: i32,
        out_x: i32,
        def: String,
        pos: crate::base::Pos,
    },

    #[error(
        "port column constraint violated at {0}: ports must share same x and have y ascending by 1 in array order"
    )]
    InvalidPortColumn(crate::base::Pos),

    /// pos はモジュールの位置（`module_anchor`。ポートが両方空なら None）。def は参照する定義名。
    #[error(
        "module input port count mismatch: definition has {expected}, module has {actual}{}",
        module_location(.def, *.pos)
    )]
    SubInputCountMismatch {
        expected: usize,
        actual: usize,
        def: String,
        pos: Option<crate::base::Pos>,
    },

    #[error(
        "module output port count mismatch: definition has {expected}, module has {actual}{}",
        module_location(.def, *.pos)
    )]
    SubOutputCountMismatch {
        expected: usize,
        actual: usize,
        def: String,
        pos: Option<crate::base::Pos>,
    },

    #[error(
        "definition output column x ({out_x}) must be greater than definition input column x ({in_x})"
    )]
    SubOutputBeforeSubInput { in_x: i32, out_x: i32 },

    #[error("definition input port {0} must not have incoming wires within the definition")]
    SubInputHasIncomingWires(crate::base::Pos),

    #[error(
        "cell {0} in definition must lie after all input ports and before all output ports (lexicographic order)"
    )]
    SubCellOutsideBand(crate::base::Pos),

    /// pos はモジュールの位置（`module_anchor`。ポートが両方空なら None）。def は参照する定義名。
    #[error(
        "module input and output ports must both be non-empty{}",
        module_location(.def, *.pos)
    )]
    ModulePortEmpty {
        def: String,
        pos: Option<crate::base::Pos>,
    },

    #[error("port cell {0} does not exist in the definition body")]
    PortCellNotFound(crate::base::Pos),

    #[error("expanded {kind} count {actual} exceeds limit {limit}")]
    ExpansionLimitExceeded {
        kind: ExpansionKind,
        limit: u64,
        actual: u64,
    },

    #[error("module nesting depth exceeds limit {limit}")]
    NestingDepthLimitExceeded { limit: u32 },

    /// モジュール名が空、または `/`（インスタンスパスの区切り）を含む。pos はモジュールの位置。
    #[error(
        "invalid module name {name:?}: must be non-empty and must not contain '/'{}",
        module_location(.def, Some(*.pos))
    )]
    InvalidModuleName {
        name: String,
        def: String,
        pos: crate::base::Pos,
    },

    /// 同じ本体（ルートまたは 1 つの定義）の中で、モジュール名が重複している。
    /// def・pos は重複した 2 つ目（配列で後ろ）のモジュールのもの。
    #[error("duplicate module name: {name}{}", module_location(.def, Some(*.pos)))]
    DuplicateModuleName {
        name: String,
        def: String,
        pos: crate::base::Pos,
    },

    /// インスタンスパス（モジュール名を `/` でつないだもの）がどのインスタンスも指さない。
    /// referrer はパスを参照した要素（tester・コンソールの部品）。
    #[error("unknown instance path: {instance:?} ({referrer})")]
    InstanceNotFound {
        instance: String,
        referrer: InstanceReferrer,
    },

    /// 同じインスタンスの同じセルを対象にする Output が複数ある（インスタンスの中を指すもの）。
    /// ルートのセルの重複は `DuplicateOutputTarget`。
    #[error("duplicate output target is not allowed: {pos} in instance {instance:?}")]
    DuplicateInstanceOutputTarget {
        instance: String,
        pos: crate::base::Pos,
    },

    /// インスタンスパスが指す定義の本体に、指定した座標のセルがない。
    #[error("cell {pos} does not exist in instance {instance:?}")]
    InstanceCellNotFound {
        instance: String,
        pos: crate::base::Pos,
    },

    /// 定義の中のボタンが、定義の入力ポート・出力ポートのセルにある。
    #[error("button {0} must not be on a definition port")]
    ButtonOnDefPort(crate::base::Pos),

    /// 定義の中の UI コンポーネントの target が、定義の本体のセルでない。
    #[error("component target {0} does not exist in the definition body")]
    ComponentTargetNotFound(crate::base::Pos),

    /// UI コンポーネントを（中のモジュールも含めて）持つ定義のモジュールに、名前がない。pos はモジュールの位置。
    #[error(
        "module of definition {def:?} must have a name because the definition contains UI components (directly or in nested modules){}",
        module_at(Some(*.pos))
    )]
    UnnamedInstanceWithUiComponent { def: String, pos: crate::base::Pos },

    /// 定義の中の rand_in が、定義の入力ポート・出力ポートのセルにある。
    #[error("rand_in {0} must not be on a definition port")]
    RandomInputOnDefPort(crate::base::Pos),

    /// 定義の中の clock が、定義の入力ポート・出力ポートのセルにある。
    #[error("clock {0} must not be on a definition port")]
    ClockOnDefPort(crate::base::Pos),

    /// cell_color3_light の左上の x または y が `i32::MAX`（右・下のマスの座標が作れない）。
    #[error("cell_color3_light at {0} is out of range: its right and bottom cells must fit in i32")]
    ColorLightOutOfRange(crate::base::Pos),

    /// 表示コンポーネント（cell_light・cell_color3_light）の占有マスが重なる。pos は重なったマス。
    #[error("display components must not overlap: {0}")]
    DisplayFootprintOverlap(crate::base::Pos),

    /// cell_color3_light の右下（端子のないマス）にセルがある。pos は右下のマス。
    #[error("cell {0} must be empty because it is the blank cell of a cell_color3_light")]
    ColorLightBlankOccupied(crate::base::Pos),

    /// コンソールのビューポートの幅・高さが有限の正の数でない。console はコンソール名。
    #[error("console {console:?} viewport must have finite positive width and height")]
    InvalidConsoleViewport { console: String },

    /// コンソール部品の pos が有限の 0 以上の数でない、または size が有限の正の数でない。
    /// index はそのコンソールの部品の添字。
    #[error(
        "console {console:?} component #{index} must have a finite non-negative pos and a finite positive size"
    )]
    InvalidConsoleComponentRect { console: String, index: usize },

    /// コンソール部品がビューポートに収まらない。
    #[error("console {console:?} component #{index} must lie within the viewport")]
    ConsoleComponentOutOfViewport { console: String, index: usize },

    /// コンソールのウィンドウの領域の min が max を超える。
    #[error("console {console:?} window #{index} region min must not exceed max")]
    InvalidConsoleWindowRegion { console: String, index: usize },

    /// コンソールのボタンの参照先が、回路のボタンでない。pos はインスタンスの定義のローカル座標。
    #[error(
        "console {console:?} button #{index} target {pos} is not a button{}",
        in_instance(.instance)
    )]
    ConsoleTargetNotButton {
        console: String,
        index: usize,
        instance: String,
        pos: crate::base::Pos,
    },

    /// コンソールのライトの参照先が、回路のライト（cell_light・cell_color3_light の左上）でない。
    #[error(
        "console {console:?} light #{index} target {pos} is not a cell_light or cell_color3_light{}",
        in_instance(.instance)
    )]
    ConsoleTargetNotLight {
        console: String,
        index: usize,
        instance: String,
        pos: crate::base::Pos,
    },

    /// コンソールのボタンの `light` の参照先が、回路のライト（cell_light・cell_color3_light の左上）でない。
    #[error(
        "console {console:?} button #{index} light target {pos} is not a cell_light or cell_color3_light{}",
        in_instance(.instance)
    )]
    ConsoleButtonLightNotLight {
        console: String,
        index: usize,
        instance: String,
        pos: crate::base::Pos,
    },

    /// コンソール名が空。名前の規則を足したときにメッセージを変えずに済むよう、名前を持つ。
    #[error("invalid console name {0:?}: must be non-empty")]
    InvalidConsoleName(String),

    /// コンソール名が重複している（重複した名前）。
    #[error("duplicate console name: {0:?}")]
    DuplicateConsoleName(String),
}

/// エラーメッセージのインスタンスパスの部分。ルート（空）なら空文字列。
fn in_instance(instance: &str) -> String {
    if instance.is_empty() {
        String::new()
    } else {
        format!(" in instance {instance:?}")
    }
}

/// モジュールのエラーの発生元の部分: ` (module of definition "<def>" at <pos>)`、
/// pos がなければ ` (module of definition "<def>")`。
fn module_location(def: &str, pos: Option<crate::base::Pos>) -> String {
    match pos {
        Some(pos) => format!(" (module of definition {def:?} at {pos})"),
        None => format!(" (module of definition {def:?})"),
    }
}

/// 位置だけのモジュールの発生元の部分: ` (module at <pos>)`、pos がなければ空文字列。
/// 定義名をメッセージの別の場所で言うか、定義がない（`SubCircuitNotFound`）エラー用。
fn module_at(pos: Option<crate::base::Pos>) -> String {
    pos.map(|pos| format!(" (module at {pos})"))
        .unwrap_or_default()
}

/// tester の位置の表記。ルートなら `tester at <pos>`、インスタンスなら
/// `tester with local target <pos> in instance "<path>"`（`InstanceReferrer::Tester` の表記とそろえる）。
fn tester_location(target: &crate::base::Pos, instance: &str) -> String {
    if instance.is_empty() {
        format!("tester at {target}")
    } else {
        let referrer = InstanceReferrer::Tester { target: *target };
        format!("{referrer}{}", in_instance(instance))
    }
}

/// インスタンスパスを参照する要素（`CircuitError::InstanceNotFound` の発生元）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstanceReferrer {
    /// `instance` を指定した tester。target はインスタンスの定義のローカル座標。
    Tester { target: crate::base::Pos },
    /// コンソールの button。console はコンソール名、index はそのコンソールの `components` の添字。
    ConsoleButton { console: String, index: usize },
    /// コンソールの light。
    ConsoleLight { console: String, index: usize },
    /// コンソールの button の `light`。
    ConsoleButtonLight { console: String, index: usize },
}

impl std::fmt::Display for InstanceReferrer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InstanceReferrer::Tester { target } => write!(f, "tester with local target {target}"),
            InstanceReferrer::ConsoleButton { console, index } => {
                write!(f, "console {console:?} button #{index}")
            }
            InstanceReferrer::ConsoleLight { console, index } => {
                write!(f, "console {console:?} light #{index}")
            }
            InstanceReferrer::ConsoleButtonLight { console, index } => {
                write!(f, "console {console:?} button #{index} light")
            }
        }
    }
}

/// 展開サイズの上限を超えた項目（`CircuitError::ExpansionLimitExceeded` 用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpansionKind {
    Cells,
    Wires,
    Instances,
}

impl std::fmt::Display for ExpansionKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ExpansionKind::Cells => "cells",
            ExpansionKind::Wires => "wires",
            ExpansionKind::Instances => "instances",
        })
    }
}

/// パターン文字列の変換のエラー。どのコンポーネントのパターンか（target。tester はインスタンスパスも）と、
/// 不正な文字の位置（index。0 始まり、`char` 単位）を持つ。
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    /// generator の pattern の不正な文字。target はルートの座標。
    #[error(
        "invalid pattern character: '{ch}' (expected '0' or '1') (generator at {target}, index {index})"
    )]
    InvalidPatternChar {
        ch: char,
        index: usize,
        target: crate::base::Pos,
    },

    /// tester の expected の不正な文字。instance が空でなければ target はその定義のローカル座標。
    #[error(
        "invalid expected pattern character: '{ch}' (expected '0', '1', or 'x') ({}, index {index})",
        tester_location(.target, .instance)
    )]
    InvalidExpectedPatternChar {
        ch: char,
        index: usize,
        target: crate::base::Pos,
        instance: String,
    },
}

/// Errors that occur during JSON parsing and circuit construction.
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error(transparent)]
    Format(#[from] FormatError),

    /// JSON の構文・スキーマのエラー（コード `json`）。
    #[error(transparent)]
    Json(JsonError),

    #[error(transparent)]
    Circuit(#[from] CircuitError),

    /// モジュールの参照する定義がない。name は参照した定義名、pos はモジュールの位置
    /// （`module_anchor`。ポートが両方空なら None）。
    #[error("definition not found: {name}{}", module_at(*.pos))]
    SubCircuitNotFound {
        name: String,
        pos: Option<crate::base::Pos>,
    },

    #[error("circular dependency detected in definitions: {0}")]
    CircularDependency(String),

    /// サブ回路定義 `defs.<name>` の中で見つかったエラー。
    /// `CircularDependency` と `Json` は包まない。
    #[error("in sub-circuit '{name}': {source}")]
    InSubCircuit {
        name: String,
        source: Box<ParseError>,
    },
}

impl ParseError {
    /// `InSubCircuit` を再帰的に剥がし、最も内側のエラーを返す。
    pub fn innermost(&self) -> &ParseError {
        match self {
            ParseError::InSubCircuit { source, .. } => source.innermost(),
            other => other,
        }
    }

    /// `defs.<name>` の中で見つかったエラーを `InSubCircuit` で包む。
    pub(crate) fn in_sub_circuit(name: &str, source: ParseError) -> ParseError {
        ParseError::InSubCircuit {
            name: name.to_string(),
            source: Box::new(source),
        }
    }
}

/// JSON の構文・スキーマのエラーの中身。入力の形によって元のエラーが異なる。
#[derive(Debug, thiserror::Error)]
pub enum JsonError {
    /// JSON 文字列のパースのエラー。行・列番号を持つ。
    #[error(transparent)]
    Text(serde_json::Error),

    /// JS の値（WASM の型付き入力）のデシリアライズのエラーのメッセージ。行・列番号はない。
    /// base 層が serde-wasm-bindgen に依存しないよう、メッセージだけを持つ。
    #[error("{0}")]
    Value(String),
}

impl From<serde_json::Error> for ParseError {
    fn from(e: serde_json::Error) -> Self {
        ParseError::Json(JsonError::Text(e))
    }
}

/// シナリオ（`scenario`）の読み込みと、回路に対する参照の解決のエラー。
///
/// location はシナリオ JSON の中の場所（`events[3]`、`expect[1]`、`observe.cells[0]`。元の配列の添字）。
/// pos はインスタンスの定義のローカル座標（instance が空ならルートの座標）。
#[derive(Debug, thiserror::Error)]
pub enum ScenarioError {
    /// JSON の構文・型の誤り、未知のフィールド、必須フィールドの欠落。
    #[error("invalid scenario: {0}")]
    Json(serde_json::Error),

    /// ボタンの参照の書き方（`target` と `console`・`index` の組み合わせ）の誤り。
    #[error("{location}: invalid button reference: {reason}")]
    InvalidRef {
        location: String,
        reason: &'static str,
    },

    /// 操作・期待値の tick が、実行する tick の範囲の外。
    #[error("{location}: tick {tick} is out of range (ticks is {ticks})")]
    TickOutOfRange {
        location: String,
        tick: u64,
        ticks: u64,
    },

    #[error("{location}: unknown instance path: {path:?}")]
    UnknownInstance { location: String, path: String },

    #[error("{location}: cell {pos} does not exist{}", in_instance(.instance))]
    UnknownCell {
        location: String,
        instance: String,
        pos: crate::base::Pos,
    },

    #[error("{location}: {pos} is not a button{}", in_instance(.instance))]
    NotButton {
        location: String,
        instance: String,
        pos: crate::base::Pos,
    },

    /// コンソールの部品が `button` でない。セルを指していないので `NotButton` と分ける（コードは同じ）。
    #[error("{location}: console {name:?} component #{index} is not a button")]
    ConsoleComponentNotButton {
        location: String,
        name: String,
        index: usize,
    },

    #[error(
        "{location}: {pos} is not the target of an input component{}",
        in_instance(.instance)
    )]
    NotInput {
        location: String,
        instance: String,
        pos: crate::base::Pos,
    },

    /// 名前のコンソールがないか、部品の添字が範囲の外。
    #[error("{location}: console {name:?} component #{index} does not exist")]
    UnknownConsole {
        location: String,
        name: String,
        index: usize,
    },
}

/// Errors that occur during simulation execution.
#[derive(Debug, thiserror::Error)]
pub enum SimulationError {
    #[error("unknown cell at {0}")]
    UnknownCell(crate::base::Pos),

    /// tick の途中（`is_updating()`）に `set_cell` を呼んだ。
    #[error("cannot set cell {0} while a tick is in progress")]
    SetCellWhileUpdating(crate::base::Pos),

    /// 結果全体を返す実行（WASM の `simulate`）で、出力 JSON の大きさが上限を超える。
    #[error("simulation output exceeds limit of {limit_bytes} bytes")]
    OutputLimitExceeded { limit_bytes: u64 },

    /// インスタンスパスがどのインスタンスも指さない。
    #[error("unknown instance path: {0:?}")]
    UnknownInstance(String),

    /// インスタンスパスとローカル座標が指すセルが、ボタン（インタラクティブ入力）でない。
    #[error("no interactive input at {pos} in instance {instance:?}")]
    NotInteractiveInput {
        instance: String,
        pos: crate::base::Pos,
    },

    /// インスタンスパスとローカル座標が指すセルが、入力コンポーネント（generator・ボタン・rand_in・clock）の
    /// target でない。
    #[error("no input component at {pos} in instance {instance:?}")]
    NotInputTarget {
        instance: String,
        pos: crate::base::Pos,
    },

    /// 経過時間を進める量（WASM の `advanceTime` のミリ秒）が、有限の 0 以上の数でないか、大きすぎる。
    /// ms は渡された値の表示（`f64` は `Eq` を持たないため文字列で持つ）。
    #[error("invalid time advance: {ms} ms (must be a finite non-negative number)")]
    InvalidTimeAdvance { ms: String },

    /// 座標（WASM の `setCell` などの `x` / `y`）が整数でないか、i32 の範囲外。
    /// x / y は渡された値の表示（`Pos` で表せないため文字列で持つ）。
    #[error("invalid coordinate: ({x}, {y}) (must be signed 32-bit integers)")]
    InvalidCoordinate { x: String, y: String },

    /// 外部（WASM API）から渡されたステップ数が、32 ビットの符号なし整数でない。
    #[error("invalid max steps: {0} (must be an integer from 0 to 4294967295)")]
    InvalidMaxSteps(String),
}

// ---- エラーコード ----
//
// コードは variant ごとに 1 つの kebab-case 固定文字列で、互換性の対象である。
// variant 名やメッセージを変えてもコードは変えない。
// 一覧は docs/spec/circuit-json.md の「制約とエラー」が正本。

impl CircuitError {
    /// 安定したエラーコードを返す。
    pub fn code(&self) -> &'static str {
        match self {
            CircuitError::SelfLoop { .. } => "self-loop",
            CircuitError::WireSrcNotFound(_) => "wire-src-not-found",
            CircuitError::WireDstNotFound(_) => "wire-dst-not-found",
            CircuitError::DuplicateWire { .. } => "duplicate-wire",
            CircuitError::WireDelayMismatch { .. } => "wire-delay-mismatch",
            CircuitError::InputTargetHasIncomingWires(_) => "input-target-has-incoming-wires",
            CircuitError::DuplicateInputTarget(_) => "duplicate-input-target",
            CircuitError::EmptyGeneratorPattern(_) => "empty-generator-pattern",
            CircuitError::DuplicateOutputTarget(_) => "duplicate-output-target",
            CircuitError::EmptyTesterPattern { .. } => "empty-tester-pattern",
            CircuitError::ModuleOutputHasIncomingWires(_) => "module-output-has-incoming-wires",
            CircuitError::DuplicateModuleOutput(_) => "duplicate-module-output",
            CircuitError::ModuleOutputIsInputTarget(_) => "module-output-is-input-target",
            CircuitError::ModuleOutputBeforeInput { .. } => "module-output-before-input",
            CircuitError::InvalidPortColumn(_) => "port-column-invalid",
            CircuitError::SubInputCountMismatch { .. } => "sub-input-count-mismatch",
            CircuitError::SubOutputCountMismatch { .. } => "sub-output-count-mismatch",
            CircuitError::SubOutputBeforeSubInput { .. } => "sub-output-before-sub-input",
            CircuitError::SubInputHasIncomingWires(_) => "sub-input-has-incoming-wires",
            CircuitError::SubCellOutsideBand(_) => "sub-cell-outside-band",
            CircuitError::ModulePortEmpty { .. } => "module-port-empty",
            CircuitError::PortCellNotFound(_) => "port-cell-not-found",
            CircuitError::ExpansionLimitExceeded { .. } => "expansion-limit-exceeded",
            CircuitError::NestingDepthLimitExceeded { .. } => "nesting-depth-limit-exceeded",
            CircuitError::InvalidModuleName { .. } => "invalid-module-name",
            CircuitError::DuplicateModuleName { .. } => "duplicate-module-name",
            CircuitError::InstanceNotFound { .. } => "instance-not-found",
            CircuitError::DuplicateInstanceOutputTarget { .. } => {
                "duplicate-instance-output-target"
            }
            CircuitError::InstanceCellNotFound { .. } => "instance-cell-not-found",
            CircuitError::ButtonOnDefPort(_) => "button-on-def-port",
            CircuitError::ComponentTargetNotFound(_) => "component-target-not-found",
            CircuitError::UnnamedInstanceWithUiComponent { .. } => {
                "unnamed-instance-with-ui-component"
            }
            CircuitError::RandomInputOnDefPort(_) => "random-input-on-def-port",
            CircuitError::ClockOnDefPort(_) => "clock-on-def-port",
            CircuitError::ColorLightOutOfRange(_) => "color-light-out-of-range",
            CircuitError::DisplayFootprintOverlap(_) => "display-footprint-overlap",
            CircuitError::ColorLightBlankOccupied(_) => "color-light-blank-occupied",
            CircuitError::InvalidConsoleViewport { .. } => "invalid-console-viewport",
            CircuitError::InvalidConsoleComponentRect { .. } => "invalid-console-component-rect",
            CircuitError::ConsoleComponentOutOfViewport { .. } => {
                "console-component-out-of-viewport"
            }
            CircuitError::InvalidConsoleWindowRegion { .. } => "invalid-console-window-region",
            CircuitError::ConsoleTargetNotButton { .. } => "console-target-not-button",
            CircuitError::ConsoleTargetNotLight { .. } => "console-target-not-light",
            CircuitError::ConsoleButtonLightNotLight { .. } => "console-button-light-not-light",
            CircuitError::InvalidConsoleName(_) => "invalid-console-name",
            CircuitError::DuplicateConsoleName(_) => "duplicate-console-name",
        }
    }
}

// ---- エラーに関係するセル ----

impl CircuitError {
    /// エラーに関係するセルの座標を返す（あれば）。
    /// ワイヤのエラー（`SelfLoop` / `DuplicateWire` / `WireDelayMismatch`）は `src` を返す。
    pub fn pos(&self) -> Option<crate::base::Pos> {
        match self {
            CircuitError::SelfLoop { src, .. }
            | CircuitError::DuplicateWire { src, .. }
            | CircuitError::WireDelayMismatch { src, .. } => Some(*src),
            CircuitError::WireSrcNotFound(pos)
            | CircuitError::WireDstNotFound(pos)
            | CircuitError::InputTargetHasIncomingWires(pos)
            | CircuitError::DuplicateInputTarget(pos)
            | CircuitError::EmptyGeneratorPattern(pos)
            | CircuitError::DuplicateOutputTarget(pos)
            | CircuitError::ModuleOutputHasIncomingWires(pos)
            | CircuitError::DuplicateModuleOutput(pos)
            | CircuitError::ModuleOutputIsInputTarget(pos)
            | CircuitError::InvalidPortColumn(pos)
            | CircuitError::SubInputHasIncomingWires(pos)
            | CircuitError::SubCellOutsideBand(pos)
            | CircuitError::PortCellNotFound(pos)
            | CircuitError::ButtonOnDefPort(pos)
            | CircuitError::ComponentTargetNotFound(pos)
            | CircuitError::RandomInputOnDefPort(pos)
            | CircuitError::ClockOnDefPort(pos)
            | CircuitError::ColorLightOutOfRange(pos)
            | CircuitError::DisplayFootprintOverlap(pos)
            | CircuitError::ColorLightBlankOccupied(pos) => Some(*pos),
            // モジュールの位置（module_anchor）
            CircuitError::ModuleOutputBeforeInput { pos, .. }
            | CircuitError::InvalidModuleName { pos, .. }
            | CircuitError::DuplicateModuleName { pos, .. }
            | CircuitError::UnnamedInstanceWithUiComponent { pos, .. } => Some(*pos),
            CircuitError::SubInputCountMismatch { pos, .. }
            | CircuitError::SubOutputCountMismatch { pos, .. }
            | CircuitError::ModulePortEmpty { pos, .. } => *pos,
            // ルートならルートの座標。インスタンスのローカル座標はルートの座標として扱われてしまうので返さない
            CircuitError::ConsoleTargetNotButton { instance, pos, .. }
            | CircuitError::ConsoleTargetNotLight { instance, pos, .. }
            | CircuitError::ConsoleButtonLightNotLight { instance, pos, .. }
            | CircuitError::EmptyTesterPattern { instance, pos } => {
                instance.is_empty().then_some(*pos)
            }
            CircuitError::SubOutputBeforeSubInput { .. }
            | CircuitError::ExpansionLimitExceeded { .. }
            | CircuitError::NestingDepthLimitExceeded { .. }
            // 参照元の tester の target はローカル座標、コンソールの部品はグリッドの外なので pos はない
            | CircuitError::InstanceNotFound { .. }
            | CircuitError::DuplicateInstanceOutputTarget { .. }
            // pos はインスタンスの定義のローカル座標で、ルートや定義名（sub_circuit_path）と対応しないので返さない
            | CircuitError::InstanceCellNotFound { .. }
            | CircuitError::InvalidConsoleViewport { .. }
            | CircuitError::InvalidConsoleComponentRect { .. }
            | CircuitError::ConsoleComponentOutOfViewport { .. }
            | CircuitError::InvalidConsoleWindowRegion { .. }
            | CircuitError::InvalidConsoleName(_)
            | CircuitError::DuplicateConsoleName(_) => None,
        }
    }
}

impl CircuitError {
    /// エラーに関係するコンソール部品の添字（そのコンソールの `components` の 0 始まり）を返す（あれば）。
    /// コンソールの部品のエラーだけが持つ（`InvalidConsoleViewport` と名前のエラーはコンソール全体のエラーなので持たない）。
    pub fn console_component_index(&self) -> Option<usize> {
        match self {
            CircuitError::InvalidConsoleComponentRect { index, .. }
            | CircuitError::ConsoleComponentOutOfViewport { index, .. }
            | CircuitError::InvalidConsoleWindowRegion { index, .. }
            | CircuitError::ConsoleTargetNotButton { index, .. }
            | CircuitError::ConsoleTargetNotLight { index, .. }
            | CircuitError::ConsoleButtonLightNotLight { index, .. } => Some(*index),
            CircuitError::InstanceNotFound {
                referrer:
                    InstanceReferrer::ConsoleButton { index, .. }
                    | InstanceReferrer::ConsoleLight { index, .. }
                    | InstanceReferrer::ConsoleButtonLight { index, .. },
                ..
            } => Some(*index),
            _ => None,
        }
    }

    /// エラーに関係するコンソールの名前を返す（あれば）。コンソールの幾何・参照のエラーと、
    /// `DuplicateConsoleName`（重複した名前。2 つ目のコンソールを指すが、名前だけではどちらか区別できない）が持つ。
    /// `InvalidConsoleName` は名前が空で識別子にならないので持たない。
    pub fn console_name(&self) -> Option<&str> {
        match self {
            CircuitError::InvalidConsoleViewport { console }
            | CircuitError::InvalidConsoleComponentRect { console, .. }
            | CircuitError::ConsoleComponentOutOfViewport { console, .. }
            | CircuitError::InvalidConsoleWindowRegion { console, .. }
            | CircuitError::ConsoleTargetNotButton { console, .. }
            | CircuitError::ConsoleTargetNotLight { console, .. }
            | CircuitError::ConsoleButtonLightNotLight { console, .. }
            | CircuitError::DuplicateConsoleName(console) => Some(console),
            CircuitError::InstanceNotFound {
                referrer:
                    InstanceReferrer::ConsoleButton { console, .. }
                    | InstanceReferrer::ConsoleLight { console, .. }
                    | InstanceReferrer::ConsoleButtonLight { console, .. },
                ..
            } => Some(console),
            _ => None,
        }
    }
}

impl FormatError {
    /// エラーに関係するセルを返す。generator は target、tester はルートを指すときだけ target
    /// （インスタンスを指す tester の target はローカル座標なので返さない）。
    pub fn pos(&self) -> Option<crate::base::Pos> {
        match self {
            FormatError::InvalidPatternChar { target, .. } => Some(*target),
            FormatError::InvalidExpectedPatternChar {
                target, instance, ..
            } => instance.is_empty().then_some(*target),
        }
    }

    /// 安定したエラーコードを返す。
    pub fn code(&self) -> &'static str {
        match self {
            FormatError::InvalidPatternChar { .. } => "invalid-pattern-char",
            FormatError::InvalidExpectedPatternChar { .. } => "invalid-expected-pattern-char",
        }
    }
}

impl ParseError {
    /// 安定したエラーコードを返す。
    /// `InSubCircuit` は最も内側のエラーのコードを返す（定義名は `ErrorInfo::sub_circuit_path`）。
    pub fn code(&self) -> &'static str {
        match self {
            ParseError::Format(e) => e.code(),
            ParseError::Json(_) => "json",
            ParseError::Circuit(e) => e.code(),
            ParseError::SubCircuitNotFound { .. } => "sub-circuit-not-found",
            ParseError::CircularDependency(_) => "circular-dependency",
            ParseError::InSubCircuit { source, .. } => source.code(),
        }
    }
}

impl ScenarioError {
    /// 安定したエラーコードを返す。
    pub fn code(&self) -> &'static str {
        match self {
            ScenarioError::Json(_) => "scenario-json",
            ScenarioError::InvalidRef { .. } => "scenario-invalid-ref",
            ScenarioError::TickOutOfRange { .. } => "scenario-tick-out-of-range",
            ScenarioError::UnknownInstance { .. } => "scenario-unknown-instance",
            ScenarioError::UnknownCell { .. } => "scenario-unknown-cell",
            ScenarioError::NotButton { .. } | ScenarioError::ConsoleComponentNotButton { .. } => {
                "scenario-not-button"
            }
            ScenarioError::NotInput { .. } => "scenario-not-input",
            ScenarioError::UnknownConsole { .. } => "scenario-unknown-console",
        }
    }

    /// シナリオ JSON の中の場所（JSON のエラーは行・列で示すので持たない）。
    pub fn location(&self) -> Option<&str> {
        match self {
            ScenarioError::Json(_) => None,
            ScenarioError::InvalidRef { location, .. }
            | ScenarioError::TickOutOfRange { location, .. }
            | ScenarioError::UnknownInstance { location, .. }
            | ScenarioError::UnknownCell { location, .. }
            | ScenarioError::NotButton { location, .. }
            | ScenarioError::ConsoleComponentNotButton { location, .. }
            | ScenarioError::NotInput { location, .. }
            | ScenarioError::UnknownConsole { location, .. } => Some(location),
        }
    }

    /// エラーに関係するルートのセル。インスタンスのローカル座標は、ルートの座標として扱われてしまうので返さない。
    pub fn pos(&self) -> Option<crate::base::Pos> {
        match self {
            ScenarioError::UnknownCell { instance, pos, .. }
            | ScenarioError::NotButton { instance, pos, .. }
            | ScenarioError::NotInput { instance, pos, .. } => instance.is_empty().then_some(*pos),
            ScenarioError::Json(_)
            | ScenarioError::InvalidRef { .. }
            | ScenarioError::TickOutOfRange { .. }
            | ScenarioError::UnknownInstance { .. }
            | ScenarioError::ConsoleComponentNotButton { .. }
            | ScenarioError::UnknownConsole { .. } => None,
        }
    }
}

impl SimulationError {
    /// 安定したエラーコードを返す。
    pub fn code(&self) -> &'static str {
        match self {
            SimulationError::UnknownCell(_) => "unknown-cell",
            SimulationError::SetCellWhileUpdating(_) => "set-cell-while-updating",
            SimulationError::OutputLimitExceeded { .. } => "output-limit-exceeded",
            SimulationError::UnknownInstance(_) => "unknown-instance",
            SimulationError::NotInteractiveInput { .. } => "not-interactive-input",
            SimulationError::NotInputTarget { .. } => "not-input-target",
            SimulationError::InvalidTimeAdvance { .. } => "invalid-time-advance",
            SimulationError::InvalidCoordinate { .. } => "invalid-coordinate",
            SimulationError::InvalidMaxSteps(_) => "invalid-max-steps",
        }
    }
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod error_tests;
