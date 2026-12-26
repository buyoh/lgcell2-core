//! 入力コンポーネントの値の強制。エンジンに依存せず、展開セルの値の配列に書き込む。

/// 強制した入力の値。tick の開始時に、ほかの入力コンポーネントの後で書き込む。
///
/// 強制する入力は少数（シナリオのイベントの数）なので、線形探索の `Vec` で持つ。
/// 強制がなければ `entries` は空で、tick ごとの処理は増えない。
#[derive(Debug, Clone, Default)]
pub(crate) struct InputOverrides {
    /// （展開セル, 値）。同じセルは 1 つだけ。
    entries: Vec<(usize, bool)>,
}

impl InputOverrides {
    /// 展開セル `cell` の値を `value` に固定する（固定済みなら置き換える）。`None` で解除する。
    pub fn set(&mut self, cell: usize, value: Option<bool>) {
        let found = self.entries.iter().position(|&(c, _)| c == cell);
        match (found, value) {
            (Some(i), Some(value)) => self.entries[i].1 = value,
            (None, Some(value)) => self.entries.push((cell, value)),
            (Some(i), None) => {
                self.entries.swap_remove(i);
            }
            (None, None) => {}
        }
    }

    /// 固定した値を対象セルに書き込む。
    pub fn apply(&self, cell_values: &mut [bool]) {
        for &(cell, value) in &self.entries {
            cell_values[cell] = value;
        }
    }
}
