use serde::{Serialize, Serializer};

use crate::base::{JsonError, ParseError, Pos, ScenarioError, SimulationError};

/// エラーを CLI / WASM の利用者へ返すための構造化された情報。
///
/// `code` は安定したエラーコード（互換性の対象）、`message` は `Display` と同じ文字列
/// （文言は互換性の対象外）。JSON にシリアライズすると `pos` は `[x, y]` になる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorInfo {
    pub code: &'static str,
    pub message: String,
    /// `InSubCircuit` をたどったサブ回路定義名（外側から）。トップレベルのエラーなら空。
    pub sub_circuit_path: Vec<String>,
    /// エラーに関係するセル（あれば）。`sub_circuit_path` が空でなければ、
    /// 最も内側のサブ回路定義の座標系での値。
    #[serde(serialize_with = "serialize_pos")]
    pub pos: Option<Pos>,
    /// `json` エラーの位置（1 始まりの行）。JSON 文字列の入力のときだけ持つ（JS の値の入力では None）。
    pub line: Option<usize>,
    /// `json` エラーの位置（serde_json の値。行頭からのバイト数で、EOF では 0 もありうる）。
    pub column: Option<usize>,
    /// エラーに関係するコンソールの名前。コンソールの幾何・参照のエラーと `duplicate-console-name` が持つ。
    pub console_name: Option<String>,
    /// エラーに関係するコンソール部品の添字（`consoles[].components` の 0 始まり）。コンソールの部品のエラーだけが持つ。
    pub console_component_index: Option<usize>,
    /// シナリオ JSON の中の場所（例: `events[3]`）。シナリオの参照・範囲のエラーだけが持つ。
    pub scenario_location: Option<String>,
}

impl ErrorInfo {
    /// コードとメッセージだけを持つ情報を作る（回路以外のエラー用）。
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            sub_circuit_path: Vec::new(),
            pos: None,
            line: None,
            column: None,
            console_name: None,
            console_component_index: None,
            scenario_location: None,
        }
    }

    /// シミュレーション出力 JSON の生成に失敗したエラー（CLI・WASM 共通）。
    pub fn output(message: impl Into<String>) -> Self {
        Self::new(OUTPUT_CODE, message)
    }
}

/// シミュレーション出力 JSON の生成失敗のコード。
pub const OUTPUT_CODE: &str = "output";

fn serialize_pos<S: Serializer>(pos: &Option<Pos>, serializer: S) -> Result<S::Ok, S::Error> {
    pos.map(|p| [p.x, p.y]).serialize(serializer)
}

impl ParseError {
    /// 構造化されたエラー情報に変換する。
    pub fn info(&self) -> ErrorInfo {
        let mut info = ErrorInfo::new(self.code(), self.to_string());
        let mut current = self;
        while let ParseError::InSubCircuit { name, source } = current {
            info.sub_circuit_path.push(name.clone());
            current = source;
        }
        match current {
            ParseError::Circuit(e) => {
                info.pos = e.pos();
                info.console_name = e.console_name().map(str::to_string);
                info.console_component_index = e.console_component_index();
            }
            ParseError::Format(e) => info.pos = e.pos(),
            ParseError::SubCircuitNotFound { pos, .. } => info.pos = *pos,
            // serde_json は位置と結び付かないエラー（I/O 等）で line = 0 を返す
            ParseError::Json(JsonError::Text(e)) if e.line() > 0 => {
                info.line = Some(e.line());
                info.column = Some(e.column());
            }
            _ => {}
        }
        info
    }
}

impl ScenarioError {
    /// 構造化されたエラー情報に変換する。
    pub fn info(&self) -> ErrorInfo {
        let mut info = ErrorInfo::new(self.code(), self.to_string());
        info.pos = self.pos();
        info.scenario_location = self.location().map(str::to_string);
        // serde_json は位置と結び付かないエラーで line = 0 を返す
        if let ScenarioError::Json(e) = self
            && e.line() > 0
        {
            info.line = Some(e.line());
            info.column = Some(e.column());
        }
        info
    }
}

impl SimulationError {
    /// 構造化されたエラー情報に変換する。
    pub fn info(&self) -> ErrorInfo {
        let mut info = ErrorInfo::new(self.code(), self.to_string());
        match self {
            SimulationError::UnknownCell(pos) | SimulationError::SetCellWhileUpdating(pos) => {
                info.pos = Some(*pos)
            }
            // pos はルートの座標として扱われるので、インスタンスのローカル座標は返さない
            SimulationError::NotInteractiveInput { instance, pos }
            | SimulationError::NotInputTarget { instance, pos } => {
                if instance.is_empty() {
                    info.pos = Some(*pos)
                }
            }
            SimulationError::OutputLimitExceeded { .. }
            | SimulationError::UnknownInstance(_)
            | SimulationError::InvalidTimeAdvance { .. }
            // Pos で表せない座標なので pos はない
            | SimulationError::InvalidCoordinate { .. }
            | SimulationError::InvalidMaxSteps(_) => {}
        }
        info
    }
}
