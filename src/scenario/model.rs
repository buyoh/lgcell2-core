//! シナリオのドメインの型。回路を知らない（参照の解決は `resolve`）。

use std::time::Duration;

use crate::base::{Pos, Rect, ScenarioError};
use crate::scenario::schema::{
    CellSelectorJson, EventJson, ExpectJson, ObserveJson, ObserveModeJson, ScenarioJson,
};

/// シナリオ。tick 数・時間・シード・操作・期待値・観測の指定を持つ。構築後は不変。
///
/// `TryFrom<ScenarioJson>` だけで作り、tick の範囲とボタンの参照の書き方を検証する。
#[derive(Debug, Clone)]
pub struct Scenario {
    ticks: u64,
    tick_duration: Duration,
    seed: u64,
    /// tick で安定ソート済み（同じ tick は書かれた順）。
    events: Vec<ScenarioEvent>,
    expects: Vec<Expect>,
    observe: Observe,
}

/// セルの参照（インスタンスパスと定義のローカル座標）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CellRef {
    /// インスタンスパス。空ならルート。
    pub instance: String,
    pub target: Pos,
}

/// ボタンの参照。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ButtonRef {
    /// 回路のボタンの target。
    Cell(CellRef),
    /// コンソールの部品（index は `components` の添字）が指すボタン。
    Console { name: String, index: usize },
}

/// 操作 1 つ。tick `tick` の開始前に適用する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioEvent {
    pub tick: u64,
    pub action: EventAction,
    /// シナリオ JSON の `events` の添字（エラーの場所用）。
    pub source_index: usize,
}

/// 操作の種類。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventAction {
    Press(ButtonRef),
    Release(ButtonRef),
    SetButton(ButtonRef, bool),
    SetCell(CellRef, bool),
    /// 入力コンポーネントの出力を固定する。None なら解除する。
    Force(CellRef, Option<bool>),
}

/// 期待値 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expect {
    /// 検証する tick。None なら最後の tick（ticks が 0 なら初期状態）。
    pub tick: Option<u64>,
    pub cell: CellRef,
    pub value: bool,
}

/// 観測したセルの値の出し方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObserveMode {
    /// 初期状態と、変わったセルだけ。
    Changes,
    /// 初期状態と、毎 tick の全部。
    All,
    /// 最後の状態だけ。
    Final,
    /// 出さない。
    None,
}

/// 観測するセルの指定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CellSelector {
    /// ルート回路の矩形の中のセル。
    Region(Rect),
    Cell(CellRef),
}

/// 出力する値の選び方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observe {
    pub mode: ObserveMode,
    /// None ならルートの全セル。
    pub cells: Option<Vec<CellSelector>>,
}

impl Scenario {
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// 1 tick ごとに進める経過時間。
    pub fn tick_duration(&self) -> Duration {
        self.tick_duration
    }

    /// rand_in のシード。
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// 操作（tick の順。同じ tick は書かれた順）。
    pub fn events(&self) -> &[ScenarioEvent] {
        &self.events
    }

    /// 期待値（書かれた順）。
    pub fn expects(&self) -> &[Expect] {
        &self.expects
    }

    pub fn observe(&self) -> &Observe {
        &self.observe
    }
}

impl TryFrom<ScenarioJson> for Scenario {
    type Error = ScenarioError;

    fn try_from(json: ScenarioJson) -> Result<Self, ScenarioError> {
        let ticks = json.ticks;
        let mut events = json
            .events
            .into_iter()
            .enumerate()
            .map(|(i, event)| event_from_json(i, event, ticks))
            .collect::<Result<Vec<_>, _>>()?;
        // 安定ソートなので、同じ tick の操作は書かれた順のまま
        events.sort_by_key(|event| event.tick);
        let expects = json
            .expect
            .into_iter()
            .enumerate()
            .map(|(i, expect)| expect_from_json(i, expect, ticks))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            ticks,
            tick_duration: Duration::from_millis(json.tick_duration_ms),
            seed: json.seed,
            events,
            expects,
            observe: observe_from_json(json.observe),
        })
    }
}

/// `events` の `index` 番目の場所の表記。
pub(super) fn event_location(index: usize) -> String {
    format!("events[{index}]")
}

/// `expect` の `index` 番目の場所の表記。
pub(super) fn expect_location(index: usize) -> String {
    format!("expect[{index}]")
}

fn cell_ref(instance: String, [x, y]: [i32; 2]) -> CellRef {
    CellRef {
        instance,
        target: Pos::new(x, y),
    }
}

/// ボタンの参照の書き方を確かめる。`target` か（`console`, `index`）のどちらか一方だけを受け付ける。
fn button_ref(
    source_index: usize,
    instance: Option<String>,
    target: Option<[i32; 2]>,
    console: Option<String>,
    index: Option<usize>,
) -> Result<ButtonRef, ScenarioError> {
    let invalid = |reason| {
        Err(ScenarioError::InvalidRef {
            location: event_location(source_index),
            reason,
        })
    };
    match (target, console, index) {
        (Some(_), Some(_), _) | (Some(_), _, Some(_)) => {
            invalid("specify either \"target\" or \"console\" with \"index\", not both")
        }
        (Some(target), None, None) => Ok(ButtonRef::Cell(cell_ref(
            instance.unwrap_or_default(),
            target,
        ))),
        (None, Some(_), Some(_)) if instance.is_some() => {
            invalid("\"instance\" cannot be used with \"console\"")
        }
        (None, Some(name), Some(index)) => Ok(ButtonRef::Console { name, index }),
        (None, Some(_), None) => invalid("\"console\" requires \"index\""),
        (None, None, Some(_)) => invalid("\"index\" requires \"console\""),
        (None, None, None) => invalid("specify \"target\", or \"console\" with \"index\""),
    }
}

fn event_from_json(
    source_index: usize,
    json: EventJson,
    ticks: u64,
) -> Result<ScenarioEvent, ScenarioError> {
    let (tick, action) = match json {
        EventJson::Press {
            tick,
            instance,
            target,
            console,
            index,
        } => {
            let button = button_ref(source_index, instance, target, console, index)?;
            (tick, EventAction::Press(button))
        }
        EventJson::Release {
            tick,
            instance,
            target,
            console,
            index,
        } => {
            let button = button_ref(source_index, instance, target, console, index)?;
            (tick, EventAction::Release(button))
        }
        EventJson::SetButton {
            tick,
            instance,
            target,
            console,
            index,
            value,
        } => {
            let button = button_ref(source_index, instance, target, console, index)?;
            (tick, EventAction::SetButton(button, value))
        }
        EventJson::SetCell {
            tick,
            instance,
            target,
            value,
        } => (
            tick,
            EventAction::SetCell(cell_ref(instance, target), value),
        ),
        EventJson::Force {
            tick,
            instance,
            target,
            value,
        } => (tick, EventAction::Force(cell_ref(instance, target), value)),
    };
    // tick 0 の操作は、初期状態の設定に使えるよう ticks が 0 でも受け付ける
    if tick >= ticks.max(1) {
        return Err(ScenarioError::TickOutOfRange {
            location: event_location(source_index),
            tick,
            ticks,
        });
    }
    Ok(ScenarioEvent {
        tick,
        action,
        source_index,
    })
}

fn expect_from_json(index: usize, json: ExpectJson, ticks: u64) -> Result<Expect, ScenarioError> {
    if let Some(tick) = json.tick
        && tick >= ticks
    {
        return Err(ScenarioError::TickOutOfRange {
            location: expect_location(index),
            tick,
            ticks,
        });
    }
    Ok(Expect {
        tick: json.tick,
        cell: cell_ref(json.instance, json.target),
        value: json.value,
    })
}

fn observe_from_json(json: ObserveJson) -> Observe {
    let pos = |[x, y]: [i32; 2]| Pos::new(x, y);
    let selector = |json| match json {
        CellSelectorJson::Region(s) => {
            CellSelector::Region(Rect::new(pos(s.region.min), pos(s.region.max)))
        }
        CellSelectorJson::Cell(cell) => CellSelector::Cell(cell_ref(cell.instance, cell.target)),
    };
    Observe {
        mode: match json.mode {
            ObserveModeJson::Changes => ObserveMode::Changes,
            ObserveModeJson::All => ObserveMode::All,
            ObserveModeJson::Final => ObserveMode::Final,
            ObserveModeJson::None => ObserveMode::None,
        },
        cells: json
            .cells
            .map(|cells| cells.into_iter().map(selector).collect()),
    }
}
