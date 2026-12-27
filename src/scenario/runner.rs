//! シナリオの実行。シミュレータを進めながら操作を適用し、検証し、レコードを `ScenarioSink` に渡す。

use std::time::Duration;

use crate::base::{Pos, ScenarioError};
use crate::circuit::{ButtonKind, Circuit};
use crate::scenario::model::{CellRef, ObserveMode, Scenario};
use crate::scenario::resolve::{ResolvedEvent, ResolvedOp, ResolvedScenario};
use crate::simulation::{Simulator, SimulatorSimple};

/// レコードの出力先。出力形式（JSON Lines、テスト用の収集）を実行から分ける。
pub trait ScenarioSink {
    type Error;
    /// 最初に 1 回。
    fn header(&mut self, header: &Header<'_>) -> Result<(), Self::Error>;
    /// 観測したセルの値。
    fn state(&mut self, record: &StateRecord<'_>) -> Result<(), Self::Error>;
    /// 検証の不一致 1 件。その tick の `state` の後。
    fn mismatch(&mut self, mismatch: &Mismatch<'_>) -> Result<(), Self::Error>;
    /// 最後に 1 回。
    fn summary(&mut self, summary: &ScenarioSummary) -> Result<(), Self::Error>;
}

/// 実行の条件と、観測するセルの一覧。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header<'a> {
    pub ticks: u64,
    pub seed: u64,
    /// 観測するセル。`StateRecord` の値と添字は、この順。
    pub cells: &'a [CellRef],
}

/// 観測したセルの値のレコード。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateRecord<'a> {
    /// tick 0 の操作を適用した後の初期状態。
    Initial { values: &'a [bool] },
    /// 全部の値。tick は、tick を 1 つも実行していなければ None。
    Values {
        tick: Option<u64>,
        values: &'a [bool],
    },
    /// 直前に出した状態から変わったセルの（添字, 値）。添字の昇順。
    Changes {
        tick: u64,
        changes: &'a [(usize, bool)],
    },
}

/// 不一致の検出元。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MismatchSource {
    /// 回路の tester。
    Tester,
    /// シナリオの `expect`。
    Expect,
}

/// 検証の不一致 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch<'a> {
    pub source: MismatchSource,
    /// 検証した tick。初期状態の検証なら None。
    pub tick: Option<u64>,
    /// インスタンスパス。空ならルート。
    pub instance: &'a str,
    pub target: Pos,
    pub expected: bool,
    pub actual: bool,
}

/// 実行の結果の要約。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScenarioSummary {
    pub ticks: u64,
    pub tester_mismatches: u64,
    pub expect_mismatches: u64,
}

impl ScenarioSummary {
    /// すべての検証が一致したか。
    pub fn passed(&self) -> bool {
        self.tester_mismatches == 0 && self.expect_mismatches == 0
    }
}

/// 回路とシナリオの組。構築時にシミュレータを作って参照を解決する。
///
/// シミュレータを外から受け取らないので、「構築直後」「解決した添字と同じ展開」という前提が崩れない。
#[derive(Debug, Clone)]
pub struct ScenarioRun {
    simulator: SimulatorSimple,
    resolved: ResolvedScenario,
    ticks: u64,
    tick_duration: Duration,
    mode: ObserveMode,
}

impl ScenarioRun {
    /// 参照の誤りは、実行の前にすべてここで検出する。
    pub fn new(circuit: Circuit, scenario: &Scenario) -> Result<Self, ScenarioError> {
        let mut simulator = SimulatorSimple::new(circuit);
        simulator.set_random_seed(scenario.seed());
        let resolved = ResolvedScenario::new(scenario, &simulator)?;
        Ok(Self {
            simulator,
            resolved,
            ticks: scenario.ticks(),
            tick_duration: scenario.tick_duration(),
            mode: scenario.observe().mode,
        })
    }

    /// 最後まで実行する。`sink` のエラーで中断する。
    ///
    /// tick ごとに、操作の適用 → 実行 → 観測した値 → tester → 期待値 → 経過時間の前進、の順に進める。
    /// メモリ使用量は回路とシナリオの大きさで決まり、tick 数によらない。
    pub fn run<S: ScenarioSink>(self, sink: &mut S) -> Result<ScenarioSummary, S::Error> {
        let Self {
            mut simulator,
            resolved,
            ticks,
            tick_duration,
            mode,
        } = self;
        let mut events = resolved.events.as_slice();
        let mut expects = resolved.expects.as_slice();
        let mut observation = Observation::new(&resolved.observed_cells);
        let mut summary = ScenarioSummary {
            ticks,
            tester_mismatches: 0,
            expect_mismatches: 0,
        };

        apply_events(&mut simulator, take_while(&mut events, |e| e.tick == 0));
        sink.header(&Header {
            ticks,
            seed: simulator.random_seed(),
            cells: &resolved.observed,
        })?;
        observation.update(simulator.completed_values());
        if matches!(mode, ObserveMode::Changes | ObserveMode::All) {
            sink.state(&StateRecord::Initial {
                values: &observation.values,
            })?;
        }
        if ticks == 0 && mode == ObserveMode::Final {
            sink.state(&StateRecord::Values {
                tick: None,
                values: &observation.values,
            })?;
        }

        // 実行前の状態（ticks が 0 のときの期待値）、続いて各 tick を検証する
        let mut check_expects =
            |values: &[bool], tick: Option<u64>, sink: &mut S| -> Result<u64, S::Error> {
                let mut count = 0;
                for expect in take_while(&mut expects, |e| e.tick == tick) {
                    let actual = values[expect.index];
                    if actual != expect.value {
                        count += 1;
                        sink.mismatch(&Mismatch {
                            source: MismatchSource::Expect,
                            tick,
                            instance: &expect.cell.instance,
                            target: expect.cell.target,
                            expected: expect.value,
                            actual,
                        })?;
                    }
                }
                Ok(count)
            };
        summary.expect_mismatches += check_expects(simulator.completed_values(), None, sink)?;

        for tick in 0..ticks {
            if tick > 0 {
                apply_events(&mut simulator, take_while(&mut events, |e| e.tick == tick));
            }
            simulator.tick();

            match mode {
                ObserveMode::Changes => {
                    let changes = observation.update(simulator.completed_values());
                    if !changes.is_empty() {
                        sink.state(&StateRecord::Changes { tick, changes })?;
                    }
                }
                ObserveMode::All => {
                    observation.update(simulator.completed_values());
                    sink.state(&StateRecord::Values {
                        tick: Some(tick),
                        values: &observation.values,
                    })?;
                }
                ObserveMode::Final if tick + 1 == ticks => {
                    observation.update(simulator.completed_values());
                    sink.state(&StateRecord::Values {
                        tick: Some(tick),
                        values: &observation.values,
                    })?;
                }
                ObserveMode::Final | ObserveMode::None => {}
            }

            for result in simulator.verify_testers() {
                summary.tester_mismatches += 1;
                sink.mismatch(&Mismatch {
                    source: MismatchSource::Tester,
                    tick: Some(result.tick),
                    instance: &result.instance,
                    target: result.target,
                    expected: result.expected,
                    actual: result.actual,
                })?;
            }
            summary.expect_mismatches +=
                check_expects(simulator.completed_values(), Some(tick), sink)?;

            simulator.advance_time(tick_duration);
        }
        sink.summary(&summary)?;
        Ok(summary)
    }
}

/// 観測するセルの、直前に出した値。
struct Observation<'a> {
    /// 観測するセルの展開セル。
    cells: &'a [usize],
    values: Vec<bool>,
    /// 直前の `update` で変わったセルの（`cells` の添字, 値）。
    changes: Vec<(usize, bool)>,
}

impl<'a> Observation<'a> {
    fn new(cells: &'a [usize]) -> Self {
        Self {
            cells,
            values: vec![false; cells.len()],
            changes: Vec::new(),
        }
    }

    /// 展開セルの値 `all` から観測するセルの値を取り直し、変わったセルを返す。
    fn update(&mut self, all: &[bool]) -> &[(usize, bool)] {
        self.changes.clear();
        for (i, (&cell, value)) in self.cells.iter().zip(&mut self.values).enumerate() {
            if *value != all[cell] {
                *value = all[cell];
                self.changes.push((i, *value));
            }
        }
        &self.changes
    }
}

/// `items` の先頭から条件を満たす要素を取り出し、`items` をその後ろに進める。
fn take_while<'a, T>(items: &mut &'a [T], condition: impl Fn(&T) -> bool) -> &'a [T] {
    let count = items.iter().take_while(|item| condition(item)).count();
    let (taken, rest) = items.split_at(count);
    *items = rest;
    taken
}

/// 操作を順に適用する。参照は解決済みなので失敗しない。
fn apply_events(simulator: &mut SimulatorSimple, events: &[ResolvedEvent]) {
    for &ResolvedEvent { cell, op, .. } in events {
        match op {
            ResolvedOp::Press(ButtonKind::Toggle) => {
                // 現在の値（次の tick で書き込まれる値）の反転。同じ tick に 2 回押すと元に戻る
                let current = simulator
                    .button_at(cell)
                    .expect("button refs are resolved")
                    .value;
                set_button(simulator, cell, !current);
            }
            ResolvedOp::Press(ButtonKind::Pulse | ButtonKind::Push) => {
                set_button(simulator, cell, true);
            }
            ResolvedOp::Release(ButtonKind::Push) => set_button(simulator, cell, false),
            ResolvedOp::Release(ButtonKind::Toggle | ButtonKind::Pulse) => {}
            ResolvedOp::SetButton(value) => set_button(simulator, cell, value),
            ResolvedOp::SetCell(value, pos) => simulator
                .set_cell_at(cell, pos, value)
                .expect("events are applied between ticks"),
            ResolvedOp::Force(value) => simulator.set_input_override_at(cell, value),
        }
    }
}

/// 解決済みのボタンの値を設定する。
fn set_button(simulator: &mut SimulatorSimple, cell: usize, value: bool) {
    let found = simulator.set_button_at(cell, value);
    assert!(found, "button refs are resolved");
}

#[cfg(test)]
#[path = "runner_tests.rs"]
mod runner_tests;
