use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::panic::AssertUnwindSafe;
use std::rc::Rc;
use std::time::Duration;

use lgcell2_core::circuit::{Circuit, Pos};
use lgcell2_core::parser::json::parse_circuit_json;
use lgcell2_core::platform::console::{Console, KeyInput};

use crate::view::run_view_loop_with_config;

/// スタブの Console が記録する呼び出しと、返すキー入力の列。テストから共有して読む。
#[derive(Debug, Default)]
struct StubData {
    entered: bool,
    /// `leave_alternate_screen` の呼び出し回数。
    leave_count: usize,
    events: VecDeque<Option<KeyInput>>,
    frames: Vec<String>,
}

/// 端末の代わりに、入力を `StubData` の列から返し、出力を `StubData` に記録する Console。
#[derive(Debug, Clone)]
struct StubConsole {
    size: (u16, u16),
    data: Rc<RefCell<StubData>>,
}

impl StubConsole {
    fn new(size: (u16, u16), events: Vec<Option<KeyInput>>) -> Self {
        Self {
            size,
            data: Rc::new(RefCell::new(StubData {
                events: events.into(),
                ..Default::default()
            })),
        }
    }
}

impl Console for StubConsole {
    fn size(&self) -> Result<(u16, u16), String> {
        Ok(self.size)
    }

    fn enter_alternate_screen(&mut self) -> Result<(), String> {
        self.data.borrow_mut().entered = true;
        Ok(())
    }

    fn leave_alternate_screen(&mut self) -> Result<(), String> {
        self.data.borrow_mut().leave_count += 1;
        Ok(())
    }

    fn write_frame(&mut self, content: &str) -> Result<(), String> {
        self.data.borrow_mut().frames.push(content.to_string());
        Ok(())
    }

    fn poll_event(&self, _timeout: Option<Duration>) -> Result<Option<KeyInput>, String> {
        let next = self.data.borrow_mut().events.pop_front().unwrap_or(None);
        Ok(next)
    }
}

/// `write_frame` が失敗する（`panic` なら panic する）Console。キー入力は常に `q`。
struct BrokenWriteConsole {
    data: Rc<RefCell<StubData>>,
    panic: bool,
}

impl Console for BrokenWriteConsole {
    fn size(&self) -> Result<(u16, u16), String> {
        Ok((20, 4))
    }

    fn enter_alternate_screen(&mut self) -> Result<(), String> {
        self.data.borrow_mut().entered = true;
        Ok(())
    }

    fn leave_alternate_screen(&mut self) -> Result<(), String> {
        self.data.borrow_mut().leave_count += 1;
        Ok(())
    }

    fn write_frame(&mut self, _content: &str) -> Result<(), String> {
        if self.panic {
            panic!("write_frame panicked");
        }
        Err("write failed".to_string())
    }

    fn poll_event(&self, _timeout: Option<Duration>) -> Result<Option<KeyInput>, String> {
        Ok(Some(KeyInput::Char('q')))
    }
}

fn single_cell_circuit() -> Circuit {
    let mut cells = BTreeSet::new();
    cells.insert(Pos::new(0, 0));
    Circuit::from_parts(cells, vec![], Vec::new(), Vec::new(), Vec::new())
        .expect("circuit must be valid")
}

/// 修正前は Ctrl+C が無視され、`q` 以外で終了できなかった。一時停止中でも終了する。
#[test]
fn ctrl_c_exits_even_while_paused() {
    let events = vec![Some(KeyInput::Char(' ')), Some(KeyInput::Interrupt)];
    let console = StubConsole::new((20, 4), events);
    let data = Rc::clone(&console.data);

    let result = run_view_loop_with_config(
        console,
        single_cell_circuit(),
        Duration::from_millis(200),
        Some(10),
    );

    assert!(result.is_ok());
    let borrowed = data.borrow();
    assert_eq!(borrowed.leave_count, 1);
    // 最初の描画と、Space の後の描画だけ（Ctrl+C でループを抜ける）
    assert_eq!(borrowed.frames.len(), 2);
}

#[test]
fn q_key_exits_and_restores_terminal() {
    let console = StubConsole::new((20, 4), vec![Some(KeyInput::Char('q'))]);
    let data = Rc::clone(&console.data);

    let result = run_view_loop_with_config(
        console,
        single_cell_circuit(),
        Duration::from_millis(200),
        Some(10),
    );

    assert!(result.is_ok());
    let borrowed = data.borrow();
    assert!(borrowed.entered);
    assert_eq!(borrowed.leave_count, 1);
    assert!(!borrowed.frames.is_empty());
}

#[test]
fn space_toggles_pause_in_status_bar() {
    let console = StubConsole::new(
        (60, 4),
        vec![Some(KeyInput::Char(' ')), Some(KeyInput::Char('q'))],
    );
    let data = Rc::clone(&console.data);

    let result = run_view_loop_with_config(
        console,
        single_cell_circuit(),
        Duration::from_millis(200),
        Some(10),
    );

    assert!(result.is_ok());
    let borrowed = data.borrow();
    let last_frame = borrowed.frames.last().expect("frame should exist");
    assert!(last_frame.contains("paused"));
}

#[test]
fn arrow_key_scrolls_viewport_coordinates() {
    let console = StubConsole::new(
        (60, 4),
        vec![
            Some(KeyInput::Right),
            Some(KeyInput::Down),
            Some(KeyInput::Char('q')),
        ],
    );
    let data = Rc::clone(&console.data);

    let result = run_view_loop_with_config(
        console,
        single_cell_circuit(),
        Duration::from_millis(200),
        Some(10),
    );

    assert!(result.is_ok());
    let borrowed = data.borrow();
    let last_frame = borrowed.frames.last().expect("frame should exist");
    assert!(last_frame.contains("(1,1)-"));
}

/// ビューモードの出力は描画範囲のセルだけ（code-review-2026-12-12/07 案 3）。
/// スクロールして範囲に入ったセルも描画される（出力形式が範囲に追従する）。
#[test]
fn scrolling_shows_cells_outside_initial_viewport() {
    let cells = BTreeSet::from([Pos::new(0, 0), Pos::new(5, 0)]);
    let circuit = Circuit::from_parts(cells, vec![], Vec::new(), Vec::new(), Vec::new())
        .expect("circuit must be valid");
    // 3 列 x 2 行のグリッド。最初は (0,0)-(2,1) を描画する
    let mut events = vec![Some(KeyInput::Right); 5];
    events.push(Some(KeyInput::Char('q')));
    let console = StubConsole::new((3, 3), events);
    let data = Rc::clone(&console.data);

    let result = run_view_loop_with_config(console, circuit, Duration::from_secs(60), Some(10));

    assert!(result.is_ok());
    let borrowed = data.borrow();
    let first_frame = borrowed.frames.first().expect("frame should exist");
    assert!(first_frame.starts_with("_..\r\n..."), "{first_frame:?}");
    // (5,0)-(7,1) までスクロールすると、(5,0) のセルが描画される
    let last_frame = borrowed.frames.last().expect("frame should exist");
    assert!(last_frame.starts_with("_..\r\n..."), "{last_frame:?}");
    let scrolled_once = &borrowed.frames[1];
    assert!(scrolled_once.starts_with("...\r\n..."), "{scrolled_once:?}");
}

#[test]
fn status_bar_shows_completed_tick_count() {
    // 初期表示は tick:0、1 tick 完了後は tick:1（以前は両方 tick:0 だった）
    let console = StubConsole::new((60, 4), vec![None, Some(KeyInput::Char('q'))]);
    let data = Rc::clone(&console.data);

    let result =
        run_view_loop_with_config(console, single_cell_circuit(), Duration::ZERO, Some(10));

    assert!(result.is_ok());
    let borrowed = data.borrow();
    assert!(
        borrowed.frames[0].contains("tick:0 "),
        "initial frame: {}",
        borrowed.frames[0]
    );
    assert!(
        borrowed.frames[1].contains("tick:1 "),
        "frame after one tick: {}",
        borrowed.frames[1]
    );
}

#[test]
fn tick_count_does_not_advance_while_paused() {
    let console = StubConsole::new(
        (60, 4),
        vec![
            Some(KeyInput::Char(' ')),
            None,
            None,
            Some(KeyInput::Char('q')),
        ],
    );
    let data = Rc::clone(&console.data);

    let result =
        run_view_loop_with_config(console, single_cell_circuit(), Duration::ZERO, Some(10));

    assert!(result.is_ok());
    let borrowed = data.borrow();
    assert!(
        borrowed
            .frames
            .iter()
            .all(|frame| frame.contains("tick:0 "))
    );
}

#[test]
fn leave_is_called_even_if_write_fails() {
    let data = Rc::new(RefCell::new(StubData::default()));
    let console = BrokenWriteConsole {
        data: Rc::clone(&data),
        panic: false,
    };

    let result = run_view_loop_with_config(
        console,
        single_cell_circuit(),
        Duration::from_millis(200),
        Some(10),
    );

    assert!(result.is_err());
    assert_eq!(data.borrow().leave_count, 1);
}

/// 修正前はループ中に panic すると leave が呼ばれず、端末が raw モードのまま残った。
/// panic は呼び出し元に伝わり、unwind の途中で TerminalGuard の Drop が leave を 1 回呼ぶ。
/// 既定の panic hook が "write_frame panicked" をテストの標準エラーに出すのは意図どおり
/// （hook を差し替えるとグローバルな状態を変え、並列実行で不安定になるため差し替えない）。
#[test]
fn leave_is_called_once_even_if_loop_panics() {
    let data = Rc::new(RefCell::new(StubData::default()));
    let console = BrokenWriteConsole {
        data: Rc::clone(&data),
        panic: true,
    };

    // Rc<RefCell<_>> は UnwindSafe ではないので AssertUnwindSafe で包む
    let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
        run_view_loop_with_config(
            console,
            single_cell_circuit(),
            Duration::from_millis(200),
            Some(10),
        )
    }));

    assert!(result.is_err(), "panic must propagate to the caller");
    assert_eq!(data.borrow().leave_count, 1);
}

/// モジュールを含む回路を開ける。描画するのはルートのセル（モジュールのポートを含む）だけ。
#[test]
fn circuit_with_modules_renders_module_ports() {
    let json = r#"{
        "wires":[],
        "modules":[{ "def":"inverter", "in":[[2,0]], "out":[[3,0]] }],
        "defs":{
            "inverter":{
                "wires":[{"s":[0,0],"d":[1,0],"k":"n"}],
                "in":[[0,0]],
                "out":[[1,0]]
            }
        }
    }"#;
    let circuit = parse_circuit_json(json).expect("module circuit should parse");
    let console = StubConsole::new((20, 4), Vec::new());
    let data = Rc::clone(&console.data);

    // tick の間隔 0 で、描画のたびに 1 tick 進める
    let result = run_view_loop_with_config(console, circuit, Duration::ZERO, Some(2));

    assert!(result.is_ok(), "{result:?}");
    let borrowed = data.borrow();
    // 描画範囲の左上は (2, 0)。(2, 0) が入力ポート、(3, 0) が出力ポート
    let first = borrowed.frames.first().expect("initial frame");
    let last = borrowed.frames.last().expect("last frame");
    assert!(first.contains("__...."), "{first}");
    assert!(last.contains("_#...."), "{last}");
}
