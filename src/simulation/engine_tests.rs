use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};

use crate::circuit::{
    Circuit, CircuitBody, Generator, Input, ModuleInstance, Output, Pos, SubCircuitDef, Tester,
    Wire, WireKind,
};
use crate::simulation::{OutputFormat, Rect, Simulator, SimulatorSimple, StepResult};

fn output_cell(sim: &SimulatorSimple, pos: Pos) -> Option<bool> {
    sim.last_output().cells.get(&pos).copied()
}

fn make_circuit(cells: &[Pos], wires: Vec<Wire>) -> Circuit {
    Circuit::from_parts(
        BTreeSet::from_iter(cells.iter().copied()),
        wires,
        Vec::new(),
        Vec::new(),
        Vec::new(),
    )
    .expect("valid circuit")
}

fn make_circuit_with_generators(
    cells: &[Pos],
    wires: Vec<Wire>,
    generators: Vec<Generator>,
) -> Circuit {
    let inputs = generators
        .into_iter()
        .map(Input::Generator)
        .collect::<Vec<_>>();
    Circuit::from_parts(
        BTreeSet::from_iter(cells.iter().copied()),
        wires,
        inputs,
        Vec::new(),
        Vec::new(),
    )
    .expect("valid circuit")
}

fn make_circuit_with_components(
    cells: &[Pos],
    wires: Vec<Wire>,
    inputs: Vec<Input>,
    outputs: Vec<Output>,
) -> Circuit {
    Circuit::from_parts(
        BTreeSet::from_iter(cells.iter().copied()),
        wires,
        inputs,
        outputs,
        Vec::new(),
    )
    .expect("valid circuit")
}

#[test]
fn positive_chain_propagates_within_one_tick() {
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0), Pos::new(2, 0)],
        vec![
            Wire::new(Pos::new(0, 0), Pos::new(1, 0), WireKind::Positive),
            Wire::new(Pos::new(1, 0), Pos::new(2, 0), WireKind::Positive),
        ],
    );

    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();

    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(false));
    assert_eq!(output_cell(&sim, Pos::new(2, 0)), Some(false));
}

#[test]
fn backward_wire_is_delayed_by_one_tick() {
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(1, 0),
            Pos::new(0, 0),
            WireKind::Positive,
        )],
    );

    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(0, 0)), Some(false));
}

#[test]
fn nand_is_constructed_by_two_negative_wires() {
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0), Pos::new(2, 0)],
        vec![
            Wire::new(Pos::new(0, 0), Pos::new(2, 0), WireKind::Negative),
            Wire::new(Pos::new(1, 0), Pos::new(2, 0), WireKind::Negative),
        ],
    );

    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(2, 0)), Some(true));
}

#[test]
fn step_can_pause_and_resume_without_behavior_change() {
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0), Pos::new(2, 0)],
        vec![
            Wire::new(Pos::new(0, 0), Pos::new(1, 0), WireKind::Positive),
            Wire::new(Pos::new(1, 0), Pos::new(2, 0), WireKind::Positive),
        ],
    );

    let mut by_tick = SimulatorSimple::new(circuit.clone());
    by_tick.tick();

    let mut by_step = SimulatorSimple::new(circuit);
    assert_eq!(by_step.step(), StepResult::Continue);
    assert_eq!(by_step.current_tick(), 0);
    assert_eq!(by_step.step(), StepResult::Continue);
    assert_eq!(by_step.step(), StepResult::TickComplete);

    assert_eq!(by_tick.last_output(), by_step.last_output());
}

#[test]
fn run_with_snapshots_collects_tick_states() {
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Positive,
        )],
    );

    let mut sim = SimulatorSimple::new(circuit);
    sim.set_cell(Pos::new(0, 0), true)
        .expect("state update must succeed");

    let snapshots = sim.run_with_snapshots(2);

    assert_eq!(snapshots.len(), 2);
    assert_eq!(snapshots[0].tick, Some(0));
    assert_eq!(snapshots[1].tick, Some(1));
    assert_eq!(snapshots[0].cells.get(&Pos::new(0, 0)), Some(&true));
    assert_eq!(snapshots[0].cells.get(&Pos::new(1, 0)), Some(&true));
}

#[test]
fn viewport_snapshot_filters_cells() {
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0), Pos::new(2, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Positive,
        )],
    );

    let mut sim = SimulatorSimple::with_output_format(
        circuit,
        OutputFormat::ViewPort(vec![Rect::new(Pos::new(1, 0), Pos::new(1, 0))]),
    );
    sim.tick();

    let snapshots = sim.run_with_snapshots(1);
    assert_eq!(snapshots[0].cells.len(), 1);
    assert!(snapshots[0].cells.contains_key(&Pos::new(1, 0)));
}

#[test]
fn set_cell_updates_last_output_immediately() {
    let circuit = make_circuit(&[Pos::new(0, 0)], vec![]);

    let mut sim = SimulatorSimple::new(circuit);
    sim.set_cell(Pos::new(0, 0), true)
        .expect("state update must succeed");

    assert_eq!(output_cell(&sim, Pos::new(0, 0)), Some(true));
}

#[test]
fn last_output_tick_is_none_before_first_tick() {
    let circuit = make_circuit(&[Pos::new(0, 0)], vec![]);
    let sim = SimulatorSimple::new(circuit);

    assert_eq!(sim.last_output().tick, None);
    assert_eq!(sim.current_tick(), 0);
}

#[test]
fn last_output_tick_is_completed_tick_number() {
    let circuit = make_circuit(&[Pos::new(0, 0)], vec![]);
    let mut sim = SimulatorSimple::new(circuit);

    sim.tick();
    assert_eq!(sim.last_output().tick, Some(0));
    assert_eq!(sim.current_tick(), 1);
}

#[test]
fn set_cell_keeps_last_output_tick_number() {
    let circuit = make_circuit(&[Pos::new(0, 0)], vec![]);
    let mut sim = SimulatorSimple::new(circuit);

    sim.tick();
    sim.set_cell(Pos::new(0, 0), true)
        .expect("state update must succeed");

    // replay_tick はセルだけを作り直し、直近に完了した tick の番号は保つ
    assert_eq!(sim.last_output().tick, Some(0));
    assert_eq!(output_cell(&sim, Pos::new(0, 0)), Some(true));
}

#[test]
fn set_cell_before_first_tick_keeps_tick_none() {
    let circuit = make_circuit(&[Pos::new(0, 0)], vec![]);
    let mut sim = SimulatorSimple::new(circuit);

    sim.set_cell(Pos::new(0, 0), true)
        .expect("state update must succeed");

    assert_eq!(sim.last_output().tick, None);
}

#[test]
fn replay_tick_rebuilds_output_after_output_format_change() {
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Positive,
        )],
    );

    let mut sim = SimulatorSimple::new(circuit);
    sim.set_cell(Pos::new(0, 0), true)
        .expect("state update must succeed");
    sim.set_output_format(OutputFormat::ViewPort(vec![Rect::new(
        Pos::new(1, 0),
        Pos::new(1, 0),
    )]));

    assert_eq!(sim.last_output().cells.len(), 2);

    sim.replay_tick();

    assert_eq!(sim.last_output().cells.len(), 1);
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(false));
}

#[test]
fn generator_non_loop_holds_last_value() {
    let circuit = make_circuit_with_generators(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Positive,
        )],
        vec![Generator::new(Pos::new(0, 0), vec![true, false], false).unwrap()],
    );

    let mut sim = SimulatorSimple::new(circuit);
    sim.run(3);

    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(false));
}

#[test]
fn generator_loop_repeats_pattern() {
    let circuit = make_circuit_with_generators(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Positive,
        )],
        vec![Generator::new(Pos::new(0, 0), vec![true, false], true).unwrap()],
    );

    let mut sim = SimulatorSimple::new(circuit);
    sim.run(3);

    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(true));
}

#[test]
fn generator_is_applied_when_stepping_cell_by_cell() {
    let circuit = make_circuit_with_generators(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Positive,
        )],
        vec![Generator::new(Pos::new(0, 0), vec![true], false).unwrap()],
    );

    let mut sim = SimulatorSimple::new(circuit);
    assert_eq!(sim.step(), StepResult::Continue);
    assert_eq!(sim.step(), StepResult::TickComplete);

    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(true));
}

#[test]
fn circuit_accessor_returns_original_circuit() {
    let cells = [Pos::new(0, 0), Pos::new(1, 0)];
    let wires = vec![Wire::new(
        Pos::new(0, 0),
        Pos::new(1, 0),
        WireKind::Positive,
    )];
    let circuit = make_circuit(&cells, wires);
    let sim = SimulatorSimple::new(circuit.clone());

    assert_eq!(sim.circuit().cells(), circuit.cells());
    assert_eq!(sim.circuit().wires(), circuit.wires());
}

#[test]
fn verify_testers_detects_mismatch_after_tick() {
    let circuit = make_circuit_with_components(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Positive,
        )],
        vec![Input::Generator(
            Generator::new(Pos::new(0, 0), vec![false], false).unwrap(),
        )],
        vec![Output::Tester(
            Tester::new(Pos::new(1, 0), vec![Some(true)], false).unwrap(),
        )],
    );

    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();

    let mismatches = sim.verify_testers();
    assert_eq!(mismatches.len(), 1);
    assert_eq!(mismatches[0].tick, 0);
    assert!(mismatches[0].expected);
    assert!(!mismatches[0].actual);
}

#[test]
fn run_with_verification_collects_all_tick_mismatches() {
    let circuit = make_circuit_with_components(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Positive,
        )],
        vec![Input::Generator(
            Generator::new(Pos::new(0, 0), vec![true, false], true).unwrap(),
        )],
        vec![Output::Tester(
            Tester::new(Pos::new(1, 0), vec![Some(false), Some(false)], true).unwrap(),
        )],
    );

    let mut sim = SimulatorSimple::new(circuit);
    let mismatches = sim.run_with_verification(2);

    assert_eq!(mismatches.len(), 1);
    assert_eq!(mismatches[0].tick, 0);
}

#[test]
fn is_updating_false_after_construction() {
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Positive,
        )],
    );
    let sim = SimulatorSimple::new(circuit);
    assert!(!sim.is_updating());
}

#[test]
fn is_updating_true_during_tick() {
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Positive,
        )],
    );
    let mut sim = SimulatorSimple::new(circuit);
    let result = sim.step();
    assert_eq!(result, StepResult::Continue);
    assert!(sim.is_updating());
}

#[test]
fn is_updating_false_after_tick_complete() {
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Positive,
        )],
    );
    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();
    assert!(!sim.is_updating());
}

#[derive(Debug)]
struct SnapshotCacheProbeSimulator {
    circuit: Circuit,
    tick: u64,
    last_output: crate::simulation::TickOutput,
    last_output_calls: Cell<u64>,
}

impl SnapshotCacheProbeSimulator {
    fn new() -> Self {
        let pos = Pos::new(0, 0);
        let circuit = make_circuit(&[pos], vec![]);
        Self {
            circuit,
            tick: 0,
            last_output: crate::simulation::TickOutput {
                tick: None,
                cells: HashMap::from([(pos, false)]),
            },
            last_output_calls: Cell::new(0),
        }
    }
}

impl Simulator for SnapshotCacheProbeSimulator {
    fn step(&mut self) -> StepResult {
        let pos = Pos::new(0, 0);
        let value = self.tick.is_multiple_of(2);
        self.last_output = crate::simulation::TickOutput {
            tick: Some(self.tick),
            cells: HashMap::from([(pos, value)]),
        };
        self.tick += 1;
        StepResult::TickComplete
    }

    fn verify_testers(&self) -> Vec<crate::simulation::TesterResult> {
        Vec::new()
    }

    fn circuit(&self) -> &Circuit {
        &self.circuit
    }

    fn set_cell(&mut self, _pos: Pos, _value: bool) -> Result<(), crate::base::SimulationError> {
        Ok(())
    }

    fn last_output(&self) -> &crate::simulation::TickOutput {
        self.last_output_calls.set(self.last_output_calls.get() + 1);
        &self.last_output
    }

    fn replay_tick(&mut self) {}

    fn current_tick(&self) -> u64 {
        self.tick
    }

    fn current_cell(&self) -> Option<crate::circuit::flat::CellAddr> {
        Some(crate::circuit::flat::CellAddr::new(
            crate::circuit::flat::InstanceId::ROOT,
            Pos::new(0, 0),
        ))
    }

    fn set_output_format(&mut self, _output_format: OutputFormat) {}

    fn is_updating(&self) -> bool {
        false
    }
}

#[test]
fn run_with_snapshots_uses_last_output_cache_per_tick() {
    let mut sim = SnapshotCacheProbeSimulator::new();

    let snapshots = sim.run_with_snapshots(3);

    assert_eq!(snapshots.len(), 3);
    assert_eq!(snapshots[0].tick, Some(0));
    assert_eq!(snapshots[1].tick, Some(1));
    assert_eq!(snapshots[2].tick, Some(2));
    assert_eq!(sim.last_output_calls.get(), 3);
}

/// 指定 tick に達したら決まったメッセージで panic するスタブ。
/// `run_with_snapshots` に巨大な tick 数を渡しても、テストを短時間で打ち切るために使う。
#[derive(Debug)]
struct StopAfterTicksSimulator {
    inner: SnapshotCacheProbeSimulator,
    limit: u64,
}

impl Simulator for StopAfterTicksSimulator {
    fn step(&mut self) -> StepResult {
        if self.inner.tick >= self.limit {
            panic!("stub: tick limit reached");
        }
        self.inner.step()
    }

    fn verify_testers(&self) -> Vec<crate::simulation::TesterResult> {
        self.inner.verify_testers()
    }

    fn circuit(&self) -> &Circuit {
        self.inner.circuit()
    }

    fn set_cell(&mut self, pos: Pos, value: bool) -> Result<(), crate::base::SimulationError> {
        self.inner.set_cell(pos, value)
    }

    fn last_output(&self) -> &crate::simulation::TickOutput {
        self.inner.last_output()
    }

    fn replay_tick(&mut self) {
        self.inner.replay_tick();
    }

    fn current_tick(&self) -> u64 {
        self.inner.current_tick()
    }

    fn current_cell(&self) -> Option<crate::circuit::flat::CellAddr> {
        self.inner.current_cell()
    }

    fn set_output_format(&mut self, output_format: OutputFormat) {
        self.inner.set_output_format(output_format);
    }

    fn is_updating(&self) -> bool {
        self.inner.is_updating()
    }
}

/// 修正前は `Vec::with_capacity(u64::MAX as usize)` が "capacity overflow" で panic していた。
/// 修正後は事前確保せずに tick を進め、スタブの panic で打ち切られる。
#[test]
#[should_panic(expected = "stub: tick limit reached")]
fn run_with_snapshots_does_not_preallocate_by_tick_count() {
    let mut sim = StopAfterTicksSimulator {
        inner: SnapshotCacheProbeSimulator::new(),
        limit: 3,
    };

    sim.run_with_snapshots(u64::MAX);
}

// --- Module simulation tests ---

fn make_inverter_def() -> std::sync::Arc<SubCircuitDef> {
    let cells = BTreeSet::from([Pos::new(0, 0), Pos::new(1, 0)]);
    let wires = vec![Wire::new(
        Pos::new(0, 0),
        Pos::new(1, 0),
        WireKind::Negative,
    )];
    let body = CircuitBody::new(cells, wires, Vec::new()).expect("valid body");
    std::sync::Arc::new(
        SubCircuitDef::new(
            "inverter".into(),
            body,
            vec![Pos::new(0, 0)],
            vec![Pos::new(1, 0)],
        )
        .expect("valid definition"),
    )
}

fn make_inverter_module(input_pos: Pos, output_pos: Pos) -> ModuleInstance {
    ModuleInstance::new(make_inverter_def(), vec![input_pos], vec![output_pos])
        .expect("valid module")
}

#[test]
fn module_inverter_false_to_true() {
    // (0,0) → module[inv] → (1,0)
    // 入力 false → NOT → 出力 true
    let module = make_inverter_module(Pos::new(0, 0), Pos::new(1, 0));
    let circuit = Circuit::from_parts(
        BTreeSet::from([Pos::new(0, 0)]),
        vec![],
        Vec::new(),
        Vec::new(),
        vec![module],
    )
    .expect("valid circuit");

    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();

    assert_eq!(output_cell(&sim, Pos::new(0, 0)), Some(false));
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(true));
}

#[test]
fn module_inverter_true_to_false() {
    // set_cell で入力を true にして tick
    let module = make_inverter_module(Pos::new(0, 0), Pos::new(1, 0));
    let circuit = Circuit::from_parts(
        BTreeSet::from([Pos::new(0, 0)]),
        vec![],
        Vec::new(),
        Vec::new(),
        vec![module],
    )
    .expect("valid circuit");

    let mut sim = SimulatorSimple::new(circuit);
    sim.set_cell(Pos::new(0, 0), true)
        .expect("set_cell must succeed");
    sim.tick();

    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(false));
}

#[test]
fn module_output_feeds_subsequent_cells() {
    // (0,0) → module[inv] → (1,0) → [negative wire] → (2,0)
    // false → NOT → true → NOT → false
    let module = make_inverter_module(Pos::new(0, 0), Pos::new(1, 0));
    let circuit = Circuit::from_parts(
        BTreeSet::from([Pos::new(0, 0), Pos::new(2, 0)]),
        vec![Wire::new(
            Pos::new(1, 0),
            Pos::new(2, 0),
            WireKind::Negative,
        )],
        Vec::new(),
        Vec::new(),
        vec![module],
    )
    .expect("valid circuit");

    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();

    // (0,0)=false → inv → (1,0)=true → neg → (2,0)=false
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(true));
    assert_eq!(output_cell(&sim, Pos::new(2, 0)), Some(false));
}

#[test]
fn module_with_generator_input() {
    // Generator: (0,0) = [true, false] loop
    // Module: (0,0) → inv → (1,0)
    let module = make_inverter_module(Pos::new(0, 0), Pos::new(1, 0));
    let circuit = Circuit::from_parts(
        BTreeSet::new(),
        vec![],
        vec![Input::Generator(
            Generator::new(Pos::new(0, 0), vec![true, false], true).unwrap(),
        )],
        Vec::new(),
        vec![module],
    )
    .expect("valid circuit");

    let mut sim = SimulatorSimple::new(circuit);

    // tick 0: generator=true → inv → false
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(false));

    // tick 1: generator=false → inv → true
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(true));
}

#[test]
fn two_modules_sharing_same_input() {
    // (0,0) → module_a[inv] → (1, 0)
    // (0,0) → module_b[inv] → (1, 1)
    let def = make_inverter_def();
    let module_a = ModuleInstance::new(def.clone(), vec![Pos::new(0, 0)], vec![Pos::new(1, 0)])
        .expect("valid module");
    let module_b =
        ModuleInstance::new(def, vec![Pos::new(0, 0)], vec![Pos::new(1, 1)]).expect("valid module");
    let circuit = Circuit::from_parts(
        BTreeSet::from([Pos::new(0, 0)]),
        vec![],
        Vec::new(),
        Vec::new(),
        vec![module_a, module_b],
    )
    .expect("valid circuit");

    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();

    // Both outputs should be true (NOT false = true)
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(true));
    assert_eq!(output_cell(&sim, Pos::new(1, 1)), Some(true));
}

#[test]
fn module_empty_modules_backward_compat() {
    // No modules — should behave exactly the same
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Negative,
        )],
    );

    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();

    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(true));
}

/// 01-empty-circuit-step-panic: セル数 0 の回路で step() が index out of bounds で panic していた。
/// 何も変化しない tick として進み、tick 番号とスナップショットが通常どおり更新されることを確認する。
#[test]
fn empty_circuit_advances_ticks_without_panic() {
    let mut sim = SimulatorSimple::new(make_circuit(&[], vec![]));

    assert_eq!(sim.step(), StepResult::TickComplete);
    assert_eq!(sim.current_tick(), 1);
    assert!(!sim.is_updating());

    let snapshots = sim.run_with_snapshots(2);
    assert_eq!(snapshots.len(), 2);
    assert_eq!(snapshots[1].tick, Some(2));
    assert!(snapshots[1].cells.is_empty());
    assert_eq!(sim.current_tick(), 3);
    assert!(sim.run_with_verification(2).is_empty());
}

/// 修正前は tick の途中の `set_cell` が `replay_tick()` で途中の値から出力を作り直し、
/// どの tick にも存在しない状態（generator → NOT → NOT で (0,0)=1, (1,0)=0, (2,0)=0）を
/// tick 番号を変えずに出力していた（code-review-2026-12-12/05 の 5-1）。
/// 更新中の `set_cell` はエラーにし、状態も出力も変えない。
#[test]
fn set_cell_while_updating_is_rejected_and_keeps_output() {
    let circuit = make_circuit_with_generators(
        &[Pos::new(0, 0), Pos::new(1, 0), Pos::new(2, 0), Pos::new(5, 5)],
        vec![
            Wire::new(Pos::new(0, 0), Pos::new(1, 0), WireKind::Negative),
            Wire::new(Pos::new(1, 0), Pos::new(2, 0), WireKind::Negative),
        ],
        vec![Generator::new(Pos::new(0, 0), vec![false, true], false).expect("valid generator")],
    );
    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();
    let before = sim.last_output().clone();

    // 次の tick の途中（generator が (0,0) に 1 を書いた直後）
    assert_eq!(sim.step(), StepResult::Continue);
    assert!(sim.is_updating());

    let err = sim
        .set_cell(Pos::new(5, 5), true)
        .expect_err("set_cell while updating must be rejected");
    assert!(matches!(
        err,
        crate::base::SimulationError::SetCellWhileUpdating(pos) if pos == Pos::new(5, 5)
    ));
    assert_eq!(sim.last_output(), &before);

    // 拒否した値は書き込まれていない
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(5, 5)), Some(false));
}
