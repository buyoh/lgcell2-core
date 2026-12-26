//! 入力コンポーネントの値の強制。エンジンに依存せず、展開セルの値の配列に書き込む。

use std::collections::BTreeMap;

/// 強制した入力の値。tick の開始時に、ほかの入力コンポーネントの後で書き込む。
///
/// 強制する入力の数はシナリオで決まり上限がないので、設定・解除が線形探索にならないよう表で持つ。
/// 強制がなければ `values` は空で、tick ごとの処理は増えない。
#[derive(Debug, Clone, Default)]
pub(crate) struct InputOverrides {
    /// 展開セル → 固定した値。
    values: BTreeMap<usize, bool>,
}

impl InputOverrides {
    /// 展開セル `cell` の値を `value` に固定する（固定済みなら置き換える）。`None` で解除する。
    pub fn set(&mut self, cell: usize, value: Option<bool>) {
        match value {
            Some(value) => self.values.insert(cell, value),
            None => self.values.remove(&cell),
        };
    }

    /// 固定した値を対象セルに書き込む。
    pub fn apply(&self, cell_values: &mut [bool]) {
        for (&cell, &value) in &self.values {
            cell_values[cell] = value;
        }
    }
}
