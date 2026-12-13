//! テスター（Output コンポーネント）の検証。エンジンに依存せず、展開セルの値の配列から行う。

use crate::circuit::flat::{CellAddr, FlatCircuit};
use crate::circuit::{Output, OutputComponent};
use crate::simulation::engine::TesterResult;

/// 回路のテスターの対象の展開セルを構築時に解決しておき、値の配列から検証する。
///
/// 表示コンポーネント（`Output::CellLight`・`Output::CellColor3Light`）は表示の指定で検証しないので、構築時に除き、tick ごとの検証では走査しない。
#[derive(Debug, Clone)]
pub struct TesterVerifier {
    /// テスターごとの（`outputs` の添字, 対象の展開セル）。インスタンスの中も含む。
    testers: Vec<(usize, usize)>,
    /// `new` に渡した `outputs` の長さ（`verify` に同じものが渡されたかの確認用）。
    output_count: usize,
}

impl TesterVerifier {
    /// `outputs` のテスターの対象を、展開済みの回路 `flat` の展開セルに解決する。
    ///
    /// インスタンスパスとセルの存在は `Circuit::from_parts` で検証済みであること。
    pub fn new(outputs: &[Output], flat: &FlatCircuit) -> Self {
        let testers = outputs
            .iter()
            .enumerate()
            .filter(|(_, output)| matches!(output, Output::Tester(_)))
            .map(|(i, output)| {
                let instance = flat
                    .instance_by_path(output.instance())
                    .expect("output instance path must be valid");
                let cell = flat
                    .index_of(CellAddr::new(instance, output.target()))
                    .expect("output target must be a cell of the instance");
                (i, cell)
            })
            .collect();
        Self {
            testers,
            output_count: outputs.len(),
        }
    }

    /// tick `observed_tick` の完了時点の値 `values` を、`outputs`（`new` と同じもの）の期待値と比べ、
    /// 不一致を返す。
    pub fn verify(
        &self,
        outputs: &[Output],
        values: &[bool],
        observed_tick: u64,
    ) -> Vec<TesterResult> {
        debug_assert_eq!(
            outputs.len(),
            self.output_count,
            "verify() must receive the same outputs as new()"
        );
        let mut mismatches = Vec::new();
        for &(i, index) in &self.testers {
            let Output::Tester(tester) = &outputs[i] else {
                unreachable!("TesterVerifier::new keeps only testers");
            };
            if let Some(expected) = tester.expected_at(observed_tick) {
                let actual = values[index];
                if actual != expected {
                    mismatches.push(TesterResult {
                        instance: tester.instance().to_string(),
                        target: tester.target(),
                        tick: observed_tick,
                        expected,
                        actual,
                    });
                }
            }
        }
        mismatches
    }
}
