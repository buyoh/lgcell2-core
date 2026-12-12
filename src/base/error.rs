/// Errors that occur during circuit structure validation.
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

    #[error("input target {0} must not have incoming wires")]
    InputTargetHasIncomingWires(crate::base::Pos),

    #[error("duplicate input target is not allowed: {0}")]
    DuplicateInputTarget(crate::base::Pos),

    #[error("generator pattern must not be empty: {0}")]
    EmptyGeneratorPattern(crate::base::Pos),

    #[error("duplicate output target is not allowed: {0}")]
    DuplicateOutputTarget(crate::base::Pos),

    #[error("tester expected pattern must not be empty: {0}")]
    EmptyTesterPattern(crate::base::Pos),

    #[error("module output {0} must not have incoming wires")]
    ModuleOutputHasIncomingWires(crate::base::Pos),

    #[error("duplicate module output: {0}")]
    DuplicateModuleOutput(crate::base::Pos),

    #[error("module output {0} must not be an input component target")]
    ModuleOutputIsInputTarget(crate::base::Pos),

    #[error(
        "module output column x ({out_x}) must be greater than module input column x ({in_x})"
    )]
    ModuleOutputBeforeInput { in_x: i32, out_x: i32 },

    #[error(
        "port column constraint violated at {0}: ports must share same x and have y ascending by 1 in array order"
    )]
    InvalidPortColumn(crate::base::Pos),

    #[error("sub_input count mismatch: expected {expected}, got {actual}")]
    SubInputCountMismatch { expected: usize, actual: usize },

    #[error("sub_output count mismatch: expected {expected}, got {actual}")]
    SubOutputCountMismatch { expected: usize, actual: usize },

    #[error("sub_output column x ({out_x}) must be greater than sub_input column x ({in_x})")]
    SubOutputBeforeSubInput { in_x: i32, out_x: i32 },

    #[error("sub_input {0} must not have incoming wires within sub-circuit")]
    SubInputHasIncomingWires(crate::base::Pos),
}

/// Errors that occur during format conversion (wire kind, pattern, etc.).
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error("wire kind must be positive or negative: {0}")]
    InvalidWireKind(String),

    #[error("invalid pattern character: '{0}' (expected '0' or '1')")]
    InvalidPatternChar(char),

    #[error("invalid expected pattern character: '{0}' (expected '0', '1', or 'x')")]
    InvalidExpectedPatternChar(char),
}

/// Errors that occur during JSON parsing and circuit construction.
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error(transparent)]
    Format(#[from] FormatError),

    #[error(transparent)]
    Json(#[from] serde_json::Error),

    #[error(transparent)]
    Circuit(#[from] CircuitError),

    #[error("sub-circuit not found: {0}")]
    SubCircuitNotFound(String),

    #[error("circular dependency detected in sub-circuits: {0}")]
    CircularDependency(String),

    #[error("unknown module type: {0} (expected \"sub\")")]
    UnknownModuleType(String),

    #[error("module of type \"sub\" requires sub_circuit field")]
    MissingSubCircuitField,

    /// サブ回路定義 `subs.<name>` の中で見つかったエラー。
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

    /// `subs.<name>` の中で見つかったエラーを `InSubCircuit` で包む。
    pub(crate) fn in_sub_circuit(name: &str, source: ParseError) -> ParseError {
        ParseError::InSubCircuit {
            name: name.to_string(),
            source: Box::new(source),
        }
    }
}

/// Errors that occur during simulation execution.
#[derive(Debug, thiserror::Error)]
pub enum SimulationError {
    #[error("unknown cell at {0}")]
    UnknownCell(crate::base::Pos),
}
