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

/// `last_output()` の呼び出し回数を数える Simulator のスタブ。
/// 既定実装（`run_with_snapshots` など）が出力キャッシュを何回読むかを確かめる。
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
        &[
            Pos::new(0, 0),
            Pos::new(1, 0),
            Pos::new(2, 0),
            Pos::new(5, 5),
        ],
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

/// 等価なセルのマージ（docs-ai/task/optimization/cell-merge-optimization.md）の結果が、
/// マージしない場合の OR 合成と同じ値になる。
/// (0,0) のグループから 2 経路で入る (2,0) は (0,0) の値を写し、
/// 別のグループ（(0,1)）からも入る (3,0) は OR 合成のまま計算する。
#[test]
fn merged_cells_follow_their_group_and_others_are_ored() {
    let circuit = make_circuit_with_generators(
        &[
            Pos::new(0, 0),
            Pos::new(0, 1),
            Pos::new(1, 0),
            Pos::new(1, 1),
            Pos::new(2, 0),
            Pos::new(3, 0),
        ],
        vec![
            Wire::new(Pos::new(0, 0), Pos::new(1, 0), WireKind::Positive),
            Wire::new(Pos::new(0, 0), Pos::new(1, 1), WireKind::Positive),
            Wire::new(Pos::new(1, 0), Pos::new(2, 0), WireKind::Positive),
            Wire::new(Pos::new(1, 1), Pos::new(2, 0), WireKind::Positive),
            Wire::new(Pos::new(2, 0), Pos::new(3, 0), WireKind::Positive),
            Wire::new(Pos::new(0, 1), Pos::new(3, 0), WireKind::Positive),
        ],
        vec![
            Generator::new(Pos::new(0, 0), vec![false, true, false, true], false)
                .expect("valid generator"),
            Generator::new(Pos::new(0, 1), vec![false, false, true, true], false)
                .expect("valid generator"),
        ],
    );
    let mut sim = SimulatorSimple::new(circuit);

    let snapshots = sim.run_with_snapshots(4);

    let values: Vec<(bool, bool)> = snapshots
        .iter()
        .map(|s| (s.cells[&Pos::new(2, 0)], s.cells[&Pos::new(3, 0)]))
        .collect();
    assert_eq!(
        values,
        vec![(false, false), (true, true), (false, true), (true, true)]
    );
}

/// 出力キャッシュは読まれたときに作る（code-review-2026-12-12/07 案 2）。
/// tick の途中で初めて読んでも、途中の値ではなく直近に完了した tick の値を返す。
#[test]
fn last_output_first_read_during_update_returns_completed_tick() {
    let circuit = make_circuit_with_generators(
        &[Pos::new(0, 0), Pos::new(1, 0), Pos::new(2, 0)],
        vec![
            Wire::new(Pos::new(0, 0), Pos::new(1, 0), WireKind::Negative),
            Wire::new(Pos::new(1, 0), Pos::new(2, 0), WireKind::Negative),
        ],
        vec![Generator::new(Pos::new(0, 0), vec![false, true], false).expect("valid generator")],
    );
    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();

    // 次の tick の途中（generator が (0,0) に 1 を書き、(1,0) を 0 にした直後）。ここで初めて読む
    assert_eq!(sim.step(), StepResult::Continue);
    assert_eq!(sim.step(), StepResult::Continue);
    assert!(sim.is_updating());

    let output = sim.last_output();
    assert_eq!(output.tick, Some(0));
    assert_eq!(output.cells.get(&Pos::new(0, 0)), Some(&false));
    assert_eq!(output.cells.get(&Pos::new(1, 0)), Some(&true));
    assert_eq!(output.cells.get(&Pos::new(2, 0)), Some(&false));

    sim.tick();
    let output = sim.last_output();
    assert_eq!(output.tick, Some(1));
    assert_eq!(output.cells.get(&Pos::new(0, 0)), Some(&true));
    assert_eq!(output.cells.get(&Pos::new(1, 0)), Some(&false));
    assert_eq!(output.cells.get(&Pos::new(2, 0)), Some(&true));
}

/// 出力キャッシュを一度も読まずに出力形式を変えても、`replay_tick()` までは変更前の形式のまま。
#[test]
fn set_output_format_without_reading_keeps_previous_format_until_replay() {
    let circuit = make_circuit(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Negative,
        )],
    );
    let mut sim = SimulatorSimple::new(circuit);
    sim.run(3);

    sim.set_output_format(OutputFormat::ViewPort(vec![Rect::new(
        Pos::new(1, 0),
        Pos::new(1, 0),
    )]));
    assert_eq!(sim.last_output().cells.len(), 2);
    assert_eq!(sim.last_output().tick, Some(2));

    sim.replay_tick();
    assert_eq!(sim.last_output().cells.len(), 1);
    assert_eq!(sim.last_output().tick, Some(2));
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(true));

    // 以降の tick も新しい形式
    sim.tick();
    assert_eq!(sim.last_output().cells.len(), 1);
}

/// tick の途中で、出力キャッシュが空のまま出力形式を変えても、直近に完了した tick の値を
/// 変更前の形式で返す。
#[test]
fn set_output_format_during_update_with_empty_cache_keeps_completed_tick() {
    let circuit = make_circuit_with_generators(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Negative,
        )],
        vec![Generator::new(Pos::new(0, 0), vec![false, true], false).expect("valid generator")],
    );
    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();
    assert_eq!(sim.step(), StepResult::Continue);

    sim.set_output_format(OutputFormat::ViewPort(vec![Rect::new(
        Pos::new(1, 0),
        Pos::new(1, 0),
    )]));

    let output = sim.last_output();
    assert_eq!(output.tick, Some(0));
    assert_eq!(output.cells.len(), 2);
    assert_eq!(output.cells.get(&Pos::new(0, 0)), Some(&false));
    assert_eq!(output.cells.get(&Pos::new(1, 0)), Some(&true));
}

/// tick の途中の `replay_tick` は、途中まで計算した値から出力を作る（tick 番号は直近に完了した tick）。
#[test]
fn replay_tick_during_update_projects_partial_values() {
    let circuit = make_circuit_with_generators(
        &[Pos::new(0, 0), Pos::new(1, 0)],
        vec![Wire::new(
            Pos::new(0, 0),
            Pos::new(1, 0),
            WireKind::Negative,
        )],
        vec![Generator::new(Pos::new(0, 0), vec![false, true], false).expect("valid generator")],
    );
    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();
    // (0,0) に generator の 1 を書いた直後。(1,0) は前 tick の 1 のまま
    assert_eq!(sim.step(), StepResult::Continue);

    sim.replay_tick();

    let output = sim.last_output();
    assert_eq!(output.tick, Some(0));
    assert_eq!(output.cells.get(&Pos::new(0, 0)), Some(&true));
    assert_eq!(output.cells.get(&Pos::new(1, 0)), Some(&true));

    // tick が完了すると、完了した tick の値に戻る
    assert_eq!(sim.step(), StepResult::TickComplete);
    assert_eq!(sim.last_output().tick, Some(1));
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(false));
}

/// `Alias` のセル（サブ回路の出力ポートを経由して等価グループに入るものを含む）に `set_cell` で
/// 書いた値は、次の tick で等価グループの値に戻る。
#[test]
fn set_cell_on_alias_cell_is_recomputed_from_group_next_tick() {
    let circuit = crate::parser::json::parse_circuit_json(
        r#"{
          "wires": [ { "src": [1, 0], "dst": [2, 0], "kind": "positive" } ],
          "modules": [ { "def": "buffer", "in": [[0, 0]], "out": [[1, 0]] } ],
          "defs": {
            "buffer": {
              "wires": [ { "src": [0, 0], "dst": [1, 0], "kind": "positive" } ],
              "in": [[0, 0]], "out": [[1, 0]]
            }
          }
        }"#,
    )
    .expect("valid circuit");
    let mut sim = SimulatorSimple::new(circuit);
    let flat = sim.flat();
    let kind_of = |x, y| flat.kind(flat.root_index(Pos::new(x, y)).expect("root cell"));
    // モジュールの出力ポート (1,0) と、その先の (2,0) は (0,0) のグループ
    assert_eq!(kind_of(1, 0), crate::circuit::flat::FlatCellKind::Alias);
    assert_eq!(kind_of(2, 0), crate::circuit::flat::FlatCellKind::Alias);

    sim.set_cell(Pos::new(2, 0), true).expect("valid cell");
    assert_eq!(output_cell(&sim, Pos::new(2, 0)), Some(true));
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(2, 0)), Some(false));

    sim.set_cell(Pos::new(0, 0), true).expect("valid cell");
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(true));
    assert_eq!(output_cell(&sim, Pos::new(2, 0)), Some(true));
}

/// `set_cell` を続けて呼ぶと、出力キャッシュには最後までの書き込みがすべて反映される。
#[test]
fn consecutive_set_cell_calls_are_all_reflected_in_output() {
    let circuit = make_circuit(&[Pos::new(0, 0), Pos::new(1, 0)], vec![]);
    let mut sim = SimulatorSimple::new(circuit);
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(0, 0)), Some(false));

    sim.set_cell(Pos::new(0, 0), true).expect("valid cell");
    sim.set_cell(Pos::new(1, 0), true).expect("valid cell");

    assert_eq!(output_cell(&sim, Pos::new(0, 0)), Some(true));
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(true));
    assert_eq!(sim.last_output().tick, Some(0));
}

/// インスタンスパスで、モジュールの内部セル・定義ポート（別名）・ネストしたインスタンスの
/// セルを読む（spec-review-2026-12-12/05 案 B）。値は直近に完了した tick のもの。
#[test]
fn instance_cell_reads_cells_inside_named_instances() {
    let circuit = crate::parser::json::parse_circuit_json(
        r#"{
          "wires": [
            { "src": [0, 0], "dst": [2, 0], "kind": "positive" },
            { "src": [0, 0], "dst": [2, 4], "kind": "positive" }
          ],
          "components": [{ "type": "generator", "target": [0, 0], "pattern": "01" }],
          "modules": [
            { "name": "l0", "def": "latch", "in": [[2, 0]], "out": [[6, 0]] },
            { "name": "w", "def": "wrap", "in": [[2, 4]], "out": [[6, 4]] }
          ],
          "defs": {
            "latch": {
              "wires": [
                { "src": [0, 0], "dst": [1, 0], "kind": "positive" },
                { "src": [1, 0], "dst": [3, 0], "kind": "positive" },
                { "src": [2, 0], "dst": [3, 0], "kind": "positive" },
                { "src": [3, 0], "dst": [2, 0], "kind": "positive" }
              ],
              "in": [[0, 0]],
              "out": [[3, 0]]
            },
            "wrap": {
              "wires": [],
              "modules": [{ "name": "inner", "def": "latch", "in": [[0, 0]], "out": [[3, 0]] }],
              "in": [[0, 0]],
              "out": [[3, 0]]
            }
          }
        }"#,
    )
    .expect("circuit must parse");
    let mut sim = SimulatorSimple::new(circuit);
    let cell = |sim: &SimulatorSimple, path: &str, x: i32, y: i32| {
        sim.instance_cell(path, Pos::new(x, y))
            .expect("path must resolve")
    };

    // set_cell で親側のセルに書いた値は、同一視した定義の入力ポートからすぐ読める
    sim.set_cell(Pos::new(2, 0), true).expect("root cell");
    assert_eq!(cell(&sim, "l0", 0, 0), Some(true));
    sim.set_cell(Pos::new(2, 0), false).expect("root cell");

    sim.run(2); // 入力 0 → 1。ラッチの出力は 1 になり、保持セル (2,0) は前 tick の出力 0
    assert_eq!(cell(&sim, "l0", 3, 0), Some(true));
    assert_eq!(cell(&sim, "l0", 2, 0), Some(false));
    // 定義の入力ポートは、同一視した親側のセル (2,0) の値
    assert_eq!(cell(&sim, "l0", 0, 0), Some(true));
    assert_eq!(cell(&sim, "", 2, 0), Some(true));
    assert_eq!(cell(&sim, "w/inner", 3, 0), Some(true));
    assert_eq!(cell(&sim, "w/inner", 2, 0), Some(false));

    // tick の途中でも、途中の値ではなく直近に完了した tick の値を返す。
    // 保持セル (2,0) を計算し終えた直後（この tick では 1 になる）まで進める
    let l0 = sim.flat().instance_by_path("l0").expect("l0 exists");
    let hold = sim
        .flat()
        .index_of(crate::circuit::flat::CellAddr::new(l0, Pos::new(2, 0)))
        .expect("hold cell exists");
    for _ in 0..=hold {
        assert_eq!(sim.step(), StepResult::Continue);
    }
    assert!(sim.is_updating());
    assert_eq!(cell(&sim, "l0", 2, 0), Some(false));
    sim.tick();
    assert_eq!(cell(&sim, "l0", 2, 0), Some(true));

    // セルがなければ None、パスが指すインスタンスがなければエラー
    assert_eq!(cell(&sim, "l0", 9, 9), None);
    for path in ["x", "l0/x", "w/inner/x", "latch", "l0/"] {
        let err = sim
            .instance_cell(path, Pos::new(0, 0))
            .expect_err("unknown path must be rejected");
        assert_eq!(err.code(), "unknown-instance", "path {path:?}");
    }
}

/// インスタンスの中を指す tester の不一致は、インスタンスパスとローカル座標で報告する。
#[test]
fn tester_mismatch_in_instance_reports_instance_and_local_target() {
    let circuit = crate::parser::json::parse_circuit_json(
        r#"{
          "wires": [],
          "components": [{ "type": "tester", "instance": "n", "target": [1, 0], "expected": "0" }],
          "modules": [{ "name": "n", "def": "inv", "in": [[0, 0]], "out": [[4, 0]] }],
          "defs": {
            "inv": {
              "wires": [
                { "src": [0, 0], "dst": [1, 0], "kind": "negative" },
                { "src": [1, 0], "dst": [2, 0], "kind": "positive" }
              ],
              "in": [[0, 0]],
              "out": [[2, 0]]
            }
          }
        }"#,
    )
    .expect("circuit must parse");
    let mut sim = SimulatorSimple::new(circuit);

    let mismatches = sim.run_with_verification(1);

    assert_eq!(
        mismatches,
        vec![crate::simulation::TesterResult {
            instance: "n".to_string(),
            target: Pos::new(1, 0),
            tick: 0,
            expected: false,
            actual: true,
        }]
    );
}

// ---- ボタン（インタラクティブ入力）----

/// toggle (0,0) / pulse (0,1) / push (0,2) と、それぞれの先の正ワイヤ (1,y)、ボタンでないセル (2,0)。
fn button_circuit() -> SimulatorSimple {
    let circuit = crate::parser::json::parse_circuit_json(
        r#"{
          "wires": [
            { "src": [0, 0], "dst": [1, 0], "kind": "positive" },
            { "src": [0, 1], "dst": [1, 1], "kind": "positive" },
            { "src": [0, 2], "dst": [1, 2], "kind": "positive" },
            { "src": [1, 0], "dst": [2, 0], "kind": "positive" }
          ],
          "components": [
            { "type": "toggle_btn", "target": [0, 0] },
            { "type": "pulse_btn", "target": [0, 1] },
            { "type": "push_btn", "target": [0, 2] }
          ]
        }"#,
    )
    .expect("valid circuit");
    SimulatorSimple::new(circuit)
}

#[test]
fn toggle_and_push_buttons_hold_value_until_changed() {
    let mut sim = button_circuit();
    for (x, y) in [(0, 0), (0, 2)] {
        sim.set_button("", Pos::new(x, y), true).expect("button");
        // 値は保持され、次の tick の開始時にセルへ書き込まれる
        assert!(sim.buttons().any(|b| b.target == Pos::new(x, y) && b.value));
        sim.tick();
        assert_eq!(output_cell(&sim, Pos::new(x + 1, y)), Some(true));
        sim.tick();
        assert_eq!(output_cell(&sim, Pos::new(x + 1, y)), Some(true));

        sim.set_button("", Pos::new(x, y), false).expect("button");
        sim.tick();
        assert_eq!(output_cell(&sim, Pos::new(x + 1, y)), Some(false));
    }
}

#[test]
fn pulse_button_is_true_for_one_tick() {
    let mut sim = button_circuit();
    let pulse = Pos::new(0, 1);
    // 2 回続けて押しても 1 tick だけ
    sim.set_button("", pulse, true).expect("button");
    sim.set_button("", pulse, true).expect("button");
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(1, 1)), Some(true));
    // 書き込んだ時点で false に戻る
    assert!(sim.buttons().any(|b| b.target == pulse && !b.value));
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(1, 1)), Some(false));

    // tick の前に false を設定すると取り消される
    sim.set_button("", pulse, true).expect("button");
    sim.set_button("", pulse, false).expect("button");
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(1, 1)), Some(false));
}

/// tick の途中の set_button は、その tick の apply_inputs が済んでいるので次の tick から効く。
#[test]
fn set_button_while_updating_applies_from_next_tick() {
    let mut sim = button_circuit();
    assert_eq!(sim.step(), StepResult::Continue);
    assert!(sim.is_updating());
    sim.set_button("", Pos::new(0, 0), true)
        .expect("set_button is allowed while updating");
    sim.tick(); // 途中の tick の残り
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(false));
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(true));
}

#[test]
fn set_button_rejects_non_button_cells_and_unknown_instances() {
    use crate::base::SimulationError;
    let mut sim = button_circuit();
    for pos in [Pos::new(2, 0), Pos::new(9, 9)] {
        assert!(matches!(
            sim.set_button("", pos, true),
            Err(SimulationError::NotInteractiveInput { ref instance, pos: p }) if instance.is_empty() && p == pos
        ));
    }
    assert!(matches!(
        sim.set_button("missing", Pos::new(0, 0), true),
        Err(SimulationError::UnknownInstance(_))
    ));
}

/// 定義の中のボタンはインスタンスごとに実体化し、値は独立する。
/// また、ルートのボタンを置いたモジュールの入力ポートは、子の定義の入力ポートの座標では押せない。
#[test]
fn def_buttons_are_independent_per_instance() {
    use crate::base::SimulationError;
    let circuit = crate::parser::json::parse_circuit_json(
        r#"{
          "wires": [],
          "components": [ { "type": "toggle_btn", "target": [0, 0] } ],
          "modules": [
            { "name": "a", "def": "panel", "in": [[0, 0]], "out": [[1, 0]] },
            { "name": "b", "def": "panel", "in": [[0, 2]], "out": [[1, 2]] }
          ],
          "defs": {
            "panel": {
              "wires": [ { "src": [1, 0], "dst": [2, 0], "kind": "positive" } ],
              "in": [[0, 0]], "out": [[2, 0]],
              "components": [ { "type": "push_btn", "target": [1, 0] } ]
            }
          }
        }"#,
    )
    .expect("valid circuit");
    let mut sim = SimulatorSimple::new(circuit);
    let listed: Vec<(String, Pos)> = sim
        .buttons()
        .map(|b| (b.instance.to_string(), b.target))
        .collect();
    assert_eq!(
        listed,
        vec![
            (String::new(), Pos::new(0, 0)),
            ("a".to_string(), Pos::new(1, 0)),
            ("b".to_string(), Pos::new(1, 0)),
        ]
    );

    sim.set_button("b", Pos::new(1, 0), true).expect("button");
    sim.tick();
    assert_eq!(output_cell(&sim, Pos::new(1, 0)), Some(false));
    assert_eq!(output_cell(&sim, Pos::new(1, 2)), Some(true));
    assert_eq!(
        sim.instance_cell("a", Pos::new(1, 0)).ok(),
        Some(Some(false))
    );
    assert_eq!(
        sim.instance_cell("b", Pos::new(1, 0)).ok(),
        Some(Some(true))
    );

    // a の定義の入力ポート (0,0) は、ルートのボタン (0,0) と同じ展開セル
    assert!(matches!(
        sim.set_button("a", Pos::new(0, 0), true),
        Err(SimulationError::NotInteractiveInput { .. })
    ));
}

/// ネストしたインスタンスのボタン・ライト: パス（`o/i`）での指定、一覧の順序（ルート、続いてパス順）、
/// 子の定義の入力ポートの座標で親の定義のボタンを押せないこと。
#[test]
fn nested_def_buttons_are_addressed_by_path() {
    use crate::base::SimulationError;
    use crate::circuit::OutputKind;
    // outer: ボタン (1,0) を inner の入力ポートにつなぐ。inner: ボタン (1,0)・ライト (2,0)
    let circuit = crate::parser::json::parse_circuit_json(
        r#"{
          "wires": [],
          "modules": [ { "name": "o", "def": "outer", "in": [[0, 0]], "out": [[1, 0]] } ],
          "defs": {
            "inner": {
              "wires": [
                { "src": [0, 0], "dst": [2, 0], "kind": "positive" },
                { "src": [1, 0], "dst": [2, 0], "kind": "positive" }
              ],
              "in": [[0, 0]], "out": [[2, 0]],
              "components": [
                { "type": "toggle_btn", "target": [1, 0] },
                { "type": "cell_light", "target": [2, 0] }
              ]
            },
            "outer": {
              "wires": [],
              "modules": [ { "name": "i", "def": "inner", "in": [[1, 0]], "out": [[2, 0]] } ],
              "in": [[0, 0]], "out": [[3, 0]],
              "components": [ { "type": "push_btn", "target": [1, 0] } ]
            }
          }
        }"#,
    )
    .expect("valid circuit");
    let mut sim = SimulatorSimple::new(circuit);

    let buttons: Vec<(String, Pos)> = sim
        .buttons()
        .map(|b| (b.instance.to_string(), b.target))
        .collect();
    assert_eq!(
        buttons,
        vec![
            ("o".to_string(), Pos::new(1, 0)),
            ("o/i".to_string(), Pos::new(1, 0)),
        ]
    );
    let outputs: Vec<(OutputKind, String, Pos)> = sim
        .output_components()
        .map(|c| (c.kind, c.instance.to_string(), c.target))
        .collect();
    assert_eq!(
        outputs,
        vec![(OutputKind::CellLight, "o/i".to_string(), Pos::new(2, 0))]
    );

    sim.set_button("o/i", Pos::new(1, 0), true).expect("button");
    sim.tick();
    assert_eq!(
        sim.instance_cell("o/i", Pos::new(2, 0)).ok(),
        Some(Some(true))
    );
    assert_eq!(
        sim.instance_cell("o", Pos::new(1, 0)).ok(),
        Some(Some(false))
    );

    // o/i の定義の入力ポート (0,0) は、o のボタン (1,0) と同じ展開セル
    assert!(matches!(
        sim.set_button("o/i", Pos::new(0, 0), true),
        Err(SimulationError::NotInteractiveInput { .. })
    ));
}
