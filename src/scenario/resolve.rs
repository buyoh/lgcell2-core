//! シナリオの参照（インスタンス・セル・ボタン・コンソール）を、回路に対して解決する。

use std::collections::HashSet;

use crate::base::{Pos, ScenarioError};
use crate::circuit::flat::CellAddr;
use crate::circuit::{ButtonKind, ConsoleComponentKind};
use crate::scenario::model::{
    ButtonRef, CellRef, CellSelector, EventAction, Expect, Observe, Scenario, ScenarioEvent,
    event_location, expect_location,
};
use crate::simulation::{Simulator, SimulatorSimple};

/// 回路に対して解決したシナリオの参照。添字は展開セルで、解決に使ったシミュレータの展開にだけ有効。
///
/// 解決ですべての参照の誤りを検出するので、実行時の操作は失敗しない。
#[derive(Debug, Clone)]
pub(super) struct ResolvedScenario {
    /// 観測するセル（出力の `cells` の順）。
    pub observed: Vec<CellRef>,
    /// `observed` の展開セル（同じ順）。
    pub observed_cells: Vec<usize>,
    /// 操作（tick の順）。
    pub events: Vec<ResolvedEvent>,
    /// 期待値（tick の順。同じ tick は書かれた順）。
    pub expects: Vec<ResolvedExpect>,
}

/// 参照を解決した操作。
#[derive(Debug, Clone)]
pub(super) struct ResolvedEvent {
    pub tick: u64,
    pub cell: CellRef,
    pub op: ResolvedOp,
}

/// 操作の種類。`ResolvedEvent::cell` に対して行う。
#[derive(Debug, Clone, Copy)]
pub(super) enum ResolvedOp {
    Press(ButtonKind),
    Release(ButtonKind),
    SetButton(bool),
    SetCell(bool),
    Force(Option<bool>),
}

/// 参照を解決した期待値。
#[derive(Debug, Clone)]
pub(super) struct ResolvedExpect {
    /// 検証する tick。None は初期状態（ticks が 0 のときだけ）。
    pub tick: Option<u64>,
    pub cell: CellRef,
    /// `cell` の展開セル。
    pub index: usize,
    pub value: bool,
}

impl ResolvedScenario {
    pub fn new(scenario: &Scenario, simulator: &SimulatorSimple) -> Result<Self, ScenarioError> {
        let events = scenario
            .events()
            .iter()
            .map(|event| resolve_event(simulator, event))
            .collect::<Result<_, _>>()?;
        let mut expects = scenario
            .expects()
            .iter()
            .enumerate()
            .map(|(i, expect)| resolve_expect(simulator, i, expect, scenario.ticks()))
            .collect::<Result<Vec<_>, _>>()?;
        expects.sort_by_key(|expect| expect.tick);
        let (observed, observed_cells) = resolve_observe(simulator, scenario.observe())?;
        Ok(Self {
            observed,
            observed_cells,
            events,
            expects,
        })
    }
}

fn resolve_event(
    simulator: &SimulatorSimple,
    event: &ScenarioEvent,
) -> Result<ResolvedEvent, ScenarioError> {
    let location = || event_location(event.source_index);
    let (cell, op) = match &event.action {
        EventAction::Press(button) => {
            let (cell, kind) = resolve_button(simulator, location, button)?;
            (cell, ResolvedOp::Press(kind))
        }
        EventAction::Release(button) => {
            let (cell, kind) = resolve_button(simulator, location, button)?;
            (cell, ResolvedOp::Release(kind))
        }
        EventAction::SetButton(button, value) => {
            let (cell, _) = resolve_button(simulator, location, button)?;
            (cell, ResolvedOp::SetButton(*value))
        }
        EventAction::SetCell(cell, value) => {
            resolve_cell(simulator, location, cell)?;
            (cell.clone(), ResolvedOp::SetCell(*value))
        }
        EventAction::Force(cell, value) => {
            let is_input = simulator
                .is_input_target(&cell.instance, cell.target)
                .map_err(|_| unknown_instance(location(), cell))?;
            if !is_input {
                return Err(ScenarioError::NotInput {
                    location: location(),
                    instance: cell.instance.clone(),
                    pos: cell.target,
                });
            }
            (cell.clone(), ResolvedOp::Force(*value))
        }
    };
    Ok(ResolvedEvent {
        tick: event.tick,
        cell,
        op,
    })
}

fn resolve_expect(
    simulator: &SimulatorSimple,
    index: usize,
    expect: &Expect,
    ticks: u64,
) -> Result<ResolvedExpect, ScenarioError> {
    Ok(ResolvedExpect {
        // 省略は最後の tick。ticks が 0 なら None（初期状態）
        tick: expect.tick.or_else(|| ticks.checked_sub(1)),
        cell: expect.cell.clone(),
        index: resolve_cell(simulator, || expect_location(index), &expect.cell)?,
        value: expect.value,
    })
}

/// 観測するセルを、セレクタの順（領域の中は処理順）に並べる。同じ指定（インスタンスパスと座標）は最初だけ残す。
fn resolve_observe(
    simulator: &SimulatorSimple,
    observe: &Observe,
) -> Result<(Vec<CellRef>, Vec<usize>), ScenarioError> {
    let root_cell = |&target: &Pos| CellRef {
        instance: String::new(),
        target,
    };
    let root_cells = simulator.circuit().cells();
    let Some(selectors) = &observe.cells else {
        let indices = simulator.flat().root_cells();
        return Ok((
            root_cells.iter().map(root_cell).collect(),
            indices.iter().map(|&i| i as usize).collect(),
        ));
    };

    let mut seen = HashSet::new();
    let (mut cells, mut indices) = (Vec::new(), Vec::new());
    let mut add = |cell: CellRef, index: usize| {
        if seen.insert(cell.clone()) {
            cells.push(cell);
            indices.push(index);
        }
    };
    for (i, selector) in selectors.iter().enumerate() {
        match selector {
            CellSelector::Region(region) => {
                for pos in root_cells.iter().filter(|pos| region.contains(**pos)) {
                    let index = simulator
                        .flat()
                        .root_index(*pos)
                        .expect("root cells must be in the flat circuit");
                    add(root_cell(pos), index);
                }
            }
            CellSelector::Cell(cell) => {
                let index = resolve_cell(simulator, || format!("observe.cells[{i}]"), cell)?;
                add(cell.clone(), index);
            }
        }
    }
    Ok((cells, indices))
}

/// セルの参照を展開セルに解決する。
fn resolve_cell(
    simulator: &SimulatorSimple,
    location: impl Fn() -> String,
    cell: &CellRef,
) -> Result<usize, ScenarioError> {
    let flat = simulator.flat();
    let instance = flat
        .instance_by_path(&cell.instance)
        .ok_or_else(|| unknown_instance(location(), cell))?;
    flat.index_of(CellAddr::new(instance, cell.target))
        .ok_or_else(|| ScenarioError::UnknownCell {
            location: location(),
            instance: cell.instance.clone(),
            pos: cell.target,
        })
}

/// ボタンの参照を、回路のボタンとその種類に解決する。コンソールの部品なら、部品が指すボタンにする。
fn resolve_button(
    simulator: &SimulatorSimple,
    location: impl Fn() -> String,
    button: &ButtonRef,
) -> Result<(CellRef, ButtonKind), ScenarioError> {
    let cell = match button {
        ButtonRef::Cell(cell) => cell.clone(),
        ButtonRef::Console { name, index } => {
            let component = simulator
                .circuit()
                .consoles()
                .iter()
                .find(|console| console.name().as_str() == name)
                .and_then(|console| console.components().get(*index))
                .ok_or_else(|| ScenarioError::UnknownConsole {
                    location: location(),
                    name: name.clone(),
                    index: *index,
                })?;
            let ConsoleComponentKind::Button { button, .. } = &component.kind else {
                return Err(ScenarioError::ConsoleComponentNotButton {
                    location: location(),
                    name: name.clone(),
                    index: *index,
                });
            };
            CellRef {
                instance: button.instance.clone(),
                target: button.target,
            }
        }
    };
    let state = simulator
        .button(&cell.instance, cell.target)
        .map_err(|_| unknown_instance(location(), &cell))?;
    match state.map(|state| state.kind) {
        Some(kind) => Ok((cell, kind)),
        None => Err(ScenarioError::NotButton {
            location: location(),
            instance: cell.instance,
            pos: cell.target,
        }),
    }
}

/// `SimulatorSimple` の参照の読み出しが返すエラーは、パスが不明な場合（`UnknownInstance`）だけ。
fn unknown_instance(location: String, cell: &CellRef) -> ScenarioError {
    ScenarioError::UnknownInstance {
        location,
        path: cell.instance.clone(),
    }
}
