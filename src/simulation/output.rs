//! 出力キャッシュ（`TickOutput`）の切り出し。エンジンに依存せず、展開セルの値の配列から作る。

use crate::circuit::Pos;
use crate::simulation::engine::{OutputFormat, TickOutput};

/// 出力形式（`OutputFormat`）に合わせて、展開セルの値から `TickOutput` のセルを切り出す。
///
/// 出力に含めるルートのセル（座標と展開セル）を構築時に計算しておくので、
/// tick ごとの切り出しは配列を 1 回なめるだけで済む（ViewPort の矩形判定は構築時だけ）。
#[derive(Debug, Clone)]
pub struct OutputProjector {
    /// 出力に含めるルートのセルの (座標, 展開セル)。
    cells: Vec<(Pos, usize)>,
}

impl OutputProjector {
    /// `root_positions`（ルートのセルの座標）と `root_cells`（同じ順の展開セル）から、
    /// `format` が含めるセルを選ぶ。
    pub fn new(root_positions: &[Pos], root_cells: &[u32], format: &OutputFormat) -> Self {
        let all = root_positions
            .iter()
            .zip(root_cells)
            .map(|(&pos, &index)| (pos, index as usize));
        let cells = match format {
            OutputFormat::AllCell => all.collect(),
            OutputFormat::ViewPort(rects) => all
                .filter(|(pos, _)| rects.iter().any(|rect| rect.contains(*pos)))
                .collect(),
        };
        Self { cells }
    }

    /// 展開セルの値 `values` から、tick 番号 `tick` の出力を作る。
    pub fn project(&self, values: &[bool], tick: Option<u64>) -> TickOutput {
        TickOutput {
            tick,
            cells: self
                .cells
                .iter()
                .map(|&(pos, index)| (pos, values[index]))
                .collect(),
        }
    }
}
