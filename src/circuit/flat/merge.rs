//! 等価なセルのマージ: 常に同じ値を持つ展開セルを見つけ、OR 合成を値の写しに置き換える。

use crate::circuit::flat::{FlatCellKind, FlatWire};

/// 入力ワイヤがすべて即時の正ワイヤで、入力元がすべて同じ等価グループに属する `Computed` の
/// 展開セルを `Alias` にする（docs-ai/task/optimization/cell-merge-optimization.md）。
///
/// 等価グループは、即時の正ワイヤだけでつながり、tick の計算中にそのセルを計算した時点で
/// 代表元と同じ値になる展開セルの集まりである（`set_cell` で 1 つだけ書き換えると次の tick まで
/// 値がずれるので、tick をまたいで常に同じ値とは限らない）。
/// 入力元がすべて代表元 r と同じ値なら、OR 合成の結果も r の値になる。
/// 即時ワイヤの入力元は処理順で入力先より前にある（`flatten` の不変条件）ので、処理順に 1 回たどれば
/// 入力元のグループは確定しており、Union-Find は要らない。
///
/// `Alias` のセルを計算するときには入力元の値が今 tick の値になっているので、
/// 最初の入力ワイヤの入力元の値を写せばよい（代表元をたどる必要はない）。
pub(super) fn merge_equivalent_cells(
    kinds: &mut [FlatCellKind],
    incoming_start: &[u32],
    incoming: &[FlatWire],
) {
    // 各展開セルの等価グループの代表元（グループで処理順が最初のセル）
    let mut representative: Vec<u32> = (0..kinds.len() as u32).collect();
    for i in 0..kinds.len() {
        if kinds[i] != FlatCellKind::Computed {
            continue;
        }
        let wires = &incoming[incoming_start[i] as usize..incoming_start[i + 1] as usize];
        let Some(first) = wires.first() else {
            continue;
        };
        let group = representative[first.src as usize];
        let mergeable = wires.iter().all(|wire| {
            !wire.negative && !wire.delayed && representative[wire.src as usize] == group
        });
        if mergeable {
            representative[i] = group;
            kinds[i] = FlatCellKind::Alias;
        }
    }
}
