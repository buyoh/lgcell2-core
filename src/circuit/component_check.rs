//! 入出力コンポーネントの target の検証のうち、ルート回路と定義で共通のもの。

use std::collections::HashSet;

use crate::base::CircuitError;
use crate::circuit::{CellColor3Light, CircuitBody, Pos};

/// 入力コンポーネント（generator・ボタン・rand_in・clock）の target の制約を検証し、target の集合を返す。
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

/// 表示コンポーネント（cell_light・cell_color3_light）の占有マスを検証する。
///
/// - cell_color3_light の右下のマスに、body のセルがない（`ColorLightBlankOccupied`）
/// - 表示コンポーネントの占有マスが重ならない（`DisplayFootprintOverlap`）。
///   cell_light は target の 1 マス、cell_color3_light は 4 マスを占める
///
/// cell_light どうし・cell_color3_light どうしの同じ target の重複は、呼び出し側で
/// `DuplicateOutputTarget` として先に検出しておくこと（既存のエラーを保つ）。
///
/// 端子・cell_light の target はすべて body のセルなので、ほかの表示コンポーネントが右下に重なる場合は、
/// 走査の順によらず右下の検査（`ColorLightBlankOccupied`）が先に当たる。
pub(crate) fn check_display_footprints<'a>(
    body: &CircuitBody,
    lights: impl IntoIterator<Item = Pos>,
    color_lights: impl IntoIterator<Item = &'a CellColor3Light>,
) -> Result<(), CircuitError> {
    let mut occupied: HashSet<Pos> = HashSet::new();
    for light in color_lights {
        let blank = light.blank();
        if body.contains_cell(blank) {
            return Err(CircuitError::ColorLightBlankOccupied(blank));
        }
        for pos in light.footprint() {
            if !occupied.insert(pos) {
                return Err(CircuitError::DisplayFootprintOverlap(pos));
            }
        }
    }
    for target in lights {
        if occupied.contains(&target) {
            return Err(CircuitError::DisplayFootprintOverlap(target));
        }
    }
    Ok(())
}
