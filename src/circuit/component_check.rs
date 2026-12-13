//! 入出力コンポーネントの target の検証のうち、ルート回路と定義で共通のもの。

use std::collections::HashSet;

use crate::base::CircuitError;
use crate::circuit::{CircuitBody, Pos};

/// 入力コンポーネント（generator・ボタン）の target の制約を検証し、target の集合を返す。
///
/// - target に入力ワイヤがない（外部駆動セルなので、ワイヤで駆動できない）
/// - target が重複しない
/// - target がモジュールの出力ポートでない（モジュールが駆動するセルなので）
///
/// target は `body` のセルであること（呼び出し側で加える・確かめる）。
pub(crate) fn check_input_targets(
    body: &CircuitBody,
    targets: impl IntoIterator<Item = Pos>,
) -> Result<HashSet<Pos>, CircuitError> {
    let mut seen: HashSet<Pos> = HashSet::new();
    for target in targets {
        if !body.incoming_indices(target).is_empty() {
            return Err(CircuitError::InputTargetHasIncomingWires(target));
        }
        if !seen.insert(target) {
            return Err(CircuitError::DuplicateInputTarget(target));
        }
    }

    for module in body.modules() {
        for &pos in module.output().as_slice() {
            if seen.contains(&pos) {
                return Err(CircuitError::ModuleOutputIsInputTarget(pos));
            }
        }
    }
    Ok(seen)
}
