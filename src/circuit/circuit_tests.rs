use std::collections::BTreeSet;
use std::sync::Arc;

use crate::circuit::{
    Circuit, CircuitBody, Generator, Input, ModuleInstance, Pos, SubCircuitDef, Wire, WireKind,
};

fn sample_cells() -> BTreeSet<Pos> {
    BTreeSet::from([Pos::new(0, 0), Pos::new(1, 0), Pos::new(2, 0)])
}

#[test]
fn circuit_builds_incoming_index() {
    let cells = sample_cells();
    let wires = vec![
        Wire::new(Pos::new(0, 0), Pos::new(2, 0), WireKind::Positive),
        Wire::new(Pos::new(1, 0), Pos::new(2, 0), WireKind::Negative),
    ];

    let circuit = Circuit::from_parts(cells, wires, Vec::new(), Vec::new(), Vec::new())
        .expect("circuit must be valid");

    assert_eq!(circuit.incoming_indices(Pos::new(2, 0)), &[0, 1]);
    assert!(circuit.incoming_indices(Pos::new(0, 0)).is_empty());
}

#[test]
fn circuit_keeps_cells_in_processing_order() {
    let cells = BTreeSet::from([Pos::new(1, 1), Pos::new(0, 3), Pos::new(1, -1)]);

    let circuit = Circuit::from_parts(cells, Vec::new(), Vec::new(), Vec::new(), Vec::new())
        .expect("circuit must be valid");

    assert_eq!(
        circuit.cells(),
        &[Pos::new(0, 3), Pos::new(1, -1), Pos::new(1, 1)]
    );
}

#[test]
fn circuit_rejects_unknown_wire_endpoint() {
    let cells = sample_cells();
    let wires = vec![Wire::new(
        Pos::new(9, 9),
        Pos::new(2, 0),
        WireKind::Positive,
    )];

    let err = Circuit::from_parts(cells, wires, Vec::new(), Vec::new(), Vec::new())
        .expect_err("must reject unknown src");
    assert!(matches!(
        err,
        crate::base::CircuitError::WireSrcNotFound(Pos { x: 9, y: 9 })
    ));
}

#[test]
fn circuit_adds_generator_targets_to_cells() {
    let cells = sample_cells();
    let wires = vec![Wire::new(
        Pos::new(0, 0),
        Pos::new(1, 0),
        WireKind::Positive,
    )];
    let inputs = vec![Input::Generator(
        Generator::new(Pos::new(9, 9), vec![true], false).unwrap(),
    )];

    let circuit = Circuit::from_parts(cells, wires, inputs, Vec::new(), Vec::new())
        .expect("circuit must be valid");

    assert!(circuit.cells().contains(&Pos::new(9, 9)));
    assert_eq!(circuit.inputs().len(), 1);
}

// --- モジュールを含む from_parts のテスト ---

/// 定義 inverter（in=(0,0)、out=(1,0)）。
fn inverter_def() -> Arc<SubCircuitDef> {
    let body = CircuitBody::new(
        BTreeSet::from([Pos::new(0, 0), Pos::new(1, 0)]),
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Negative,
        )],
        Vec::new(),
    )
    .expect("body must be valid");
    Arc::new(
        SubCircuitDef::new(
            "inverter".into(),
            body,
            vec![Pos::new(0, 0)],
            vec![Pos::new(1, 0)],
        )
        .expect("definition must be valid"),
    )
}

fn module(input: Pos, output: Pos) -> ModuleInstance {
    ModuleInstance::new(inverter_def(), vec![input], vec![output]).expect("module must be valid")
}

#[test]
fn circuit_from_parts_modules_valid() {
    let cells = BTreeSet::from([Pos::new(0, 0), Pos::new(1, 0)]);
    let wires = vec![Wire::new(
        Pos::new(0, 0),
        Pos::new(1, 0),
        WireKind::Negative,
    )];

    let circuit = Circuit::from_parts(
        cells,
        wires,
        Vec::new(),
        Vec::new(),
        vec![module(Pos::new(1, 0), Pos::new(2, 0))],
    )
    .expect("circuit must be valid");
    assert_eq!(circuit.modules().len(), 1);
    assert!(circuit.cells().contains(&Pos::new(2, 0)));
}

#[test]
fn circuit_from_parts_modules_rejects_output_with_incoming_wire() {
    let cells = BTreeSet::from([Pos::new(0, 0), Pos::new(1, 0), Pos::new(2, 0)]);
    let wires = vec![
        Wire::new(Pos::new(0, 0), Pos::new(1, 0), WireKind::Negative),
        Wire::new(Pos::new(1, 0), Pos::new(2, 0), WireKind::Positive),
    ];

    let err = Circuit::from_parts(
        cells,
        wires,
        Vec::new(),
        Vec::new(),
        vec![module(Pos::new(1, 0), Pos::new(2, 0))],
    )
    .expect_err("must reject output with incoming wire");
    assert!(matches!(
        err,
        crate::base::CircuitError::ModuleOutputHasIncomingWires(Pos { x: 2, y: 0 })
    ));
}

#[test]
fn circuit_from_parts_modules_rejects_duplicate_output() {
    let cells = BTreeSet::from([Pos::new(0, 0), Pos::new(1, 0)]);
    let wires = vec![Wire::new(
        Pos::new(0, 0),
        Pos::new(1, 0),
        WireKind::Negative,
    )];
    let module1 = module(Pos::new(3, 0), Pos::new(4, 0));
    let module2 = module(Pos::new(3, 0), Pos::new(4, 0));

    let err = Circuit::from_parts(cells, wires, Vec::new(), Vec::new(), vec![module1, module2])
        .expect_err("must reject duplicate module output");
    assert!(matches!(
        err,
        crate::base::CircuitError::DuplicateModuleOutput(Pos { x: 4, y: 0 })
    ));
}
