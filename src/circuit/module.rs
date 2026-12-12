use std::sync::Arc;

use crate::base::CircuitError;
use crate::circuit::{PortColumn, Pos, SubCircuitDef};

/// インスタンスパス（例: `adder0/ha1`）でモジュール名を区切る文字。空のパスはルート回路。
pub const PATH_SEPARATOR: char = '/';

/// 定義を親回路に配置したモジュール（インスタンス）。定義は Arc で共有し、コピーしない。
///
/// 構築時に、モジュールポートの制約（ポート列・ポート数・空でないこと・出力列 > 入力列）を検証する。
/// 任意の名前を持てる。名前はインスタンスを観測・指定するためのもので（インスタンスパス）、
/// 同じ本体の中で一意（`CircuitBody::new` が検証する）。
#[derive(Debug, Clone)]
pub struct ModuleInstance {
    /// インスタンス名。空でなく `/` を含まない。
    name: Option<String>,
    def: Arc<SubCircuitDef>,
    /// モジュールの入力ポート（親座標）。
    input: PortColumn,
    /// モジュールの出力ポート（親座標）。
    output: PortColumn,
}

impl ModuleInstance {
    /// モジュールを構築する。
    ///
    /// Bug fix (code-review 06): 以前の `ResolvedModule::new` は検証をしない `pub fn` で、
    /// ポート数が定義と一致しないモジュールを Rust API から組み立てると、エンジンが
    /// 添字アクセスで panic していた。ポート数などの不変条件をここで検証し、`Err` を返す。
    pub fn new(
        def: Arc<SubCircuitDef>,
        input: Vec<Pos>,
        output: Vec<Pos>,
    ) -> Result<Self, CircuitError> {
        let input = PortColumn::new(input)?;
        let output = PortColumn::new(output)?;

        if input.len() != def.input().len() {
            return Err(CircuitError::SubInputCountMismatch {
                expected: def.input().len(),
                actual: input.len(),
            });
        }
        if output.len() != def.output().len() {
            return Err(CircuitError::SubOutputCountMismatch {
                expected: def.output().len(),
                actual: output.len(),
            });
        }

        // Bug fix: 以前はポート配列が空の定義もインスタンス化でき、出力が空のモジュールは
        // 評価のトリガー（最初の出力セル）がないため、黙って一度も評価されなかった。
        // フラット展開では、内部セルを差し込む位置（最初の出力セルの直前）が決まらない。
        // また入力が空だと、定義の入力ポートとネストしたモジュールの出力の重なりを
        // 帯制約で防げない（docs-ai/task/sub-circuit-flatten/03「セルの同一視」）。
        // ポート配列が空のモジュールのインスタンス化をエラーにする（spec-review 07 の決定）。
        let (Some(in_x), Some(out_x)) = (input.x(), output.x()) else {
            return Err(CircuitError::ModulePortEmpty);
        };
        if out_x <= in_x {
            return Err(CircuitError::ModuleOutputBeforeInput { in_x, out_x });
        }

        Ok(Self {
            name: None,
            def,
            input,
            output,
        })
    }

    /// 名前を付ける。名前が空、または `/`（インスタンスパスの区切り）を含むなら
    /// `InvalidModuleName` を返す。
    pub fn with_name(mut self, name: String) -> Result<Self, CircuitError> {
        if name.is_empty() || name.contains(PATH_SEPARATOR) {
            return Err(CircuitError::InvalidModuleName(name));
        }
        self.name = Some(name);
        Ok(self)
    }

    /// インスタンス名（あれば）。
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// 参照する定義。
    pub fn def(&self) -> &Arc<SubCircuitDef> {
        &self.def
    }

    /// モジュールの入力ポート（親座標）。
    pub fn input(&self) -> &PortColumn {
        &self.input
    }

    /// モジュールの出力ポート（親座標）。
    pub fn output(&self) -> &PortColumn {
        &self.output
    }
}

#[cfg(test)]
#[path = "module_tests.rs"]
mod module_tests;
