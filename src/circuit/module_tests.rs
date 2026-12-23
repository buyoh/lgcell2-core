use std::collections::BTreeSet;
use std::sync::Arc;

use crate::base::CircuitError;
use crate::circuit::{CircuitBody, ModuleInstance, Pos, SubCircuitDef, Wire, WireKind};

/// 入出力が n 個ずつの反転の定義（in=(0, 0..n)、out=(1, 0..n)）。
fn inverters_def(n: i32) -> Arc<SubCircuitDef> {
    let input: Vec<Pos> = (0..n).map(|y| Pos::new(0, y)).collect();
    let output: Vec<Pos> = (0..n).map(|y| Pos::new(1, y)).collect();
    let wires = (0..n)
        .map(|y| Wire::new(Pos::new(0, y), Pos::new(1, y), WireKind::Negative))
        .collect();
    let cells: BTreeSet<Pos> = input.iter().chain(&output).copied().collect();
    let body = CircuitBody::new(cells, wires, Vec::new()).expect("body must be valid");
    Arc::new(SubCircuitDef::new("inv".into(), body, input, output).expect("def must be valid"))
}

/// code-review 06: 修正前は `ResolvedModule::new` がポート数を検証せず、
/// 定義より入力ポートの少ないモジュールでエンジンが添字アクセスの panic を起こしていた。
#[test]
fn new_rejects_port_count_mismatch() {
    let err = ModuleInstance::new(
        inverters_def(2),
        vec![Pos::new(2, 0)],
        vec![Pos::new(3, 0), Pos::new(3, 1)],
    )
    .expect_err("must reject input count mismatch");
    assert!(matches!(
        err,
        CircuitError::SubInputCountMismatch {
            expected: 2,
            actual: 1,
            ..
        }
    ));

    let err = ModuleInstance::new(
        inverters_def(1),
        vec![Pos::new(2, 0)],
        vec![Pos::new(3, 0), Pos::new(3, 1)],
    )
    .expect_err("must reject output count mismatch");
    assert!(matches!(
        err,
        CircuitError::SubOutputCountMismatch {
            expected: 1,
            actual: 2,
            ..
        }
    ));
}

#[test]
fn new_rejects_invalid_port_column_different_x() {
    let err = ModuleInstance::new(
        inverters_def(2),
        vec![Pos::new(1, 0), Pos::new(2, 1)],
        vec![Pos::new(3, 0), Pos::new(3, 1)],
    )
    .expect_err("must reject invalid port column");
    assert!(matches!(
        err,
        CircuitError::InvalidPortColumn(Pos { x: 2, y: 1 })
    ));
}

/// 修正前は `ports[0].y + i as i32` が i32 の上限を超え、debug では overflow の panic、
/// release ではラップして連続していないポート列を受理していた。
#[test]
fn new_rejects_port_column_wrapping_at_i32_boundary() {
    let err = ModuleInstance::new(
        inverters_def(2),
        vec![Pos::new(1, i32::MAX), Pos::new(1, i32::MIN)],
        vec![Pos::new(2, 0), Pos::new(2, 1)],
    )
    .expect_err("must reject port column wrapping around i32 boundary");
    assert!(matches!(err, CircuitError::InvalidPortColumn(pos) if pos == Pos::new(1, i32::MIN)));
}

#[test]
fn new_accepts_port_column_ending_at_i32_max() {
    let module = ModuleInstance::new(
        inverters_def(2),
        vec![Pos::new(1, i32::MAX - 1), Pos::new(1, i32::MAX)],
        vec![Pos::new(2, i32::MAX - 1), Pos::new(2, i32::MAX)],
    )
    .expect("contiguous port column ending at i32::MAX must be valid");
    assert_eq!(module.input().index_of(Pos::new(1, i32::MAX)), Some(1));
}

/// 定義ポートのセルが本体にない定義は、Rust API からだけ組み立てられる
/// （JSON ではパーサがポートのセルを必ず加える）。
#[test]
fn def_rejects_port_cell_missing_from_body() {
    let body = CircuitBody::new(BTreeSet::from([Pos::new(0, 0)]), Vec::new(), Vec::new())
        .expect("body must be valid");
    let err = SubCircuitDef::new("d".into(), body, vec![Pos::new(0, 0)], vec![Pos::new(1, 0)])
        .expect_err("must reject missing port cell");
    assert!(matches!(
        err,
        CircuitError::PortCellNotFound(Pos { x: 1, y: 0 })
    ));
}

/// 定義の本体は構築済みで UI コンポーネントの target を加えられない。パーサは先にセルを加えるが、
/// Rust API から本体の外の target を渡すと、検証しなければ flatten・シミュレータの解決で panic する。
#[test]
fn with_components_rejects_target_outside_body() {
    use crate::circuit::{
        Button, ButtonKind, CellColor3Light, CellLight, DefComponents, RandomInput,
    };

    let reject = |components: DefComponents| {
        Arc::try_unwrap(inverters_def(1))
            .expect("unique")
            .with_components(components)
            .expect_err("must reject")
    };
    let outside = Pos::new(5, 5);
    let cases = [
        DefComponents {
            buttons: vec![Button::new(ButtonKind::Push, outside)],
            ..Default::default()
        },
        DefComponents {
            random_inputs: vec![RandomInput::new(outside)],
            ..Default::default()
        },
        DefComponents {
            lights: vec![CellLight::new(outside)],
            ..Default::default()
        },
        DefComponents {
            color_lights: vec![CellColor3Light::new(outside).unwrap()],
            ..Default::default()
        },
    ];
    for components in cases {
        let err = reject(components);
        assert!(matches!(err, CircuitError::ComponentTargetNotFound(p) if p == outside));
    }

    // cell_color3_light は 3 端子すべてが本体のセルであること（左上 (0, 0) は入力ポートだが、G 端子 (1, 0) は
    // 出力ポート、B 端子 (0, 1) は本体にない）
    let err = reject(DefComponents {
        color_lights: vec![CellColor3Light::new(Pos::new(0, 0)).unwrap()],
        ..Default::default()
    });
    assert!(matches!(err, CircuitError::ComponentTargetNotFound(p) if p == Pos::new(0, 1)));
}
