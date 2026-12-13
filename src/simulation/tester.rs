//! テスター（Output コンポーネント）の検証。エンジンに依存せず、展開セルの値の配列から行う。

use crate::circuit::flat::{CellAddr, FlatCircuit};
use crate::circuit::{Output, OutputComponent};
use crate::simulation::engine::TesterResult;

/// 回路の Output コンポーネントの対象の展開セルを構築時に解決しておき、値の配列から検証する。
#[derive(Debug, Clone)]
pub struct TesterVerifier {
    /// `outputs` と同じ順の、対象の展開セル（インスタンスの中も含む）。
    cells: Vec<usize>,
}

impl TesterVerifier {
    /// `outputs` の対象を、展開済みの回路 `flat` の展開セルに解決する。
    ///
    /// インスタンスパスとセルの存在は `Circuit::from_parts` で検証済みであること。
    pub fn new(outputs: &[Output], flat: &FlatCircuit) -> Self {
        let cells = outputs
            .iter()
            .map(|output| {
                let instance = flat
                    .instance_by_path(output.instance())
                    .expect("output instance path must be valid");
                flat.index_of(CellAddr::new(instance, output.target()))
                    .expect("output target must be a cell of the instance")
            })
            .collect();
        Self { cells }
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
            self.cells.len(),
            "verify() must receive the same outputs as new()"
        );
        let mut mismatches = Vec::new();
        for (output, &index) in outputs.iter().zip(&self.cells) {
            match output {
                Output::Tester(tester) => {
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
            }
        }
        mismatches
    }
}
