use std::io::{Write, stdout};
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crossterm::cursor;
use crossterm::event::{self, Event, KeyCode};
use crossterm::execute;
use crossterm::terminal::{self, ClearType, EnterAlternateScreen, LeaveAlternateScreen};

/// 端末入出力を抽象化するトレイト。
pub trait Console {
    /// 端末サイズ (cols, rows) を返す。
    fn size(&self) -> Result<(u16, u16), String>;
    /// alternate screen + raw モードに入る。
    fn enter_alternate_screen(&mut self) -> Result<(), String>;
    /// alternate screen + raw モードから抜ける。
    /// 入っていないとき（未移行、または panic hook ですでに復元済み）は何もせず `Ok` を返してよい。
    fn leave_alternate_screen(&mut self) -> Result<(), String>;
    /// 画面バッファを書き込む。
    fn write_frame(&mut self, content: &str) -> Result<(), String>;
    /// キーイベントを待つ。timeout=None で無期限待機。
    fn poll_event(&self, timeout: Option<Duration>) -> Result<Option<KeyInput>, String>;
}

/// キー入力の抽象表現。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyInput {
    Char(char),
    Up,
    Down,
    Left,
    Right,
}

/// alternate screen + raw モードに入っているか。
/// 端末の状態はプロセス全体で 1 つなので、グローバルに持つ。
/// panic hook と `leave_alternate_screen` が二重に復元しないようにする。
static TERMINAL_ACTIVE: AtomicBool = AtomicBool::new(false);

/// panic hook の登録を 1 回に限る。
static INSTALL_PANIC_HOOK: Once = Once::new();

/// panic 時に端末を復元してから、元の panic hook を呼ぶ hook を登録する。
///
/// 既定の hook は panic メッセージを代替画面・raw モードのまま書くため、
/// 代替画面から戻ると消えて利用者に見えない。先に復元することで、通常の画面に表示させる。
/// View モード外（`TERMINAL_ACTIVE` が false）の panic では何もしない。
/// 何度呼んでも登録は 1 回だけ。
pub fn install_restore_panic_hook() {
    INSTALL_PANIC_HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            // hook 自身は panic してはならない（panic 中の panic は abort になる）。
            // エラーはすべて無視する。
            if TERMINAL_ACTIVE.swap(false, Ordering::SeqCst) {
                let _ = restore_terminal();
            }
            previous(info);
        }));
    });
}

/// crossterm を使った Console 実装。
#[derive(Debug, Default)]
pub struct CrosstermConsole;

impl CrosstermConsole {
    pub fn new() -> Self {
        Self
    }
}

impl Console for CrosstermConsole {
    fn size(&self) -> Result<(u16, u16), String> {
        terminal::size().map_err(|err| format!("failed to get terminal size: {err}"))
    }

    fn enter_alternate_screen(&mut self) -> Result<(), String> {
        // Bug fix: 以前は enable_raw_mode() のあと execute! が失敗すると、そのまま Err を返し、
        // 端末が raw モードのまま残った（例: 標準出力が /dev/full）。
        // 画面の切り替えに失敗したら、画面復帰と raw モード解除で巻き戻す。
        run_enter_steps(
            || {
                terminal::enable_raw_mode()
                    .map_err(|err| format!("failed to enable raw mode: {err}"))
            },
            || {
                execute!(stdout(), EnterAlternateScreen, cursor::Hide)
                    .map_err(|err| format!("failed to enter alternate screen: {err}"))
            },
            restore_terminal,
        )?;
        // enter の途中では panic しないので、成功してから立てれば足りる
        TERMINAL_ACTIVE.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn leave_alternate_screen(&mut self) -> Result<(), String> {
        // panic hook がすでに復元していれば何もしない
        if !TERMINAL_ACTIVE.swap(false, Ordering::SeqCst) {
            return Ok(());
        }
        restore_terminal()
    }

    fn write_frame(&mut self, content: &str) -> Result<(), String> {
        let mut out = stdout();
        execute!(
            out,
            cursor::MoveTo(0, 0),
            terminal::Clear(ClearType::All),
            crossterm::style::Print(content)
        )
        .map_err(|err| format!("failed to write frame: {err}"))?;

        out.flush()
            .map_err(|err| format!("failed to flush frame: {err}"))
    }

    fn poll_event(&self, timeout: Option<Duration>) -> Result<Option<KeyInput>, String> {
        if let Some(timeout) = timeout {
            let has_event = event::poll(timeout).map_err(|err| format!("poll failed: {err}"))?;
            if !has_event {
                return Ok(None);
            }
            return read_key_event();
        }

        loop {
            if let Some(key) = read_key_event()? {
                return Ok(Some(key));
            }
        }
    }
}

/// 端末を通常の画面・モードに戻す。`leave_alternate_screen`、enter の巻き戻し、panic hook で使う。
fn restore_terminal() -> Result<(), String> {
    // Bug fix: 以前は画面復帰の execute! が失敗すると `?` で抜け、
    // disable_raw_mode() が呼ばれず端末が raw モードのまま残った。
    // 全ステップを実行してから、エラーをまとめて返す。
    run_restore_steps(
        || {
            execute!(stdout(), cursor::Show, LeaveAlternateScreen)
                .map_err(|err| format!("failed to leave alternate screen: {err}"))
        },
        || {
            terminal::disable_raw_mode().map_err(|err| format!("failed to disable raw mode: {err}"))
        },
    )
}

/// alternate screen + raw モードへの移行を、途中で失敗したら巻き戻す。
///
/// `enable_raw` が失敗したときは何も変わっていないので、そのまま返す。
/// `enter_screen` が失敗したときは `rollback`（画面復帰と raw モード解除）を実行し、
/// 両方のエラーを連結して返す。
fn run_enter_steps(
    enable_raw: impl FnOnce() -> Result<(), String>,
    enter_screen: impl FnOnce() -> Result<(), String>,
    rollback: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    enable_raw()?;
    let Err(enter_err) = enter_screen() else {
        return Ok(());
    };
    match rollback() {
        Ok(()) => Err(enter_err),
        Err(rollback_err) => Err(format!("{enter_err}; rollback failed: {rollback_err}")),
    }
}

/// 端末復帰の各手順を、途中で失敗しても最後まで実行する。
/// 失敗したものがあれば、そのメッセージを `; ` で連結して返す。
fn run_restore_steps(
    leave_screen: impl FnOnce() -> Result<(), String>,
    disable_raw: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let errors: Vec<String> = [leave_screen(), disable_raw()]
        .into_iter()
        .filter_map(Result::err)
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn read_key_event() -> Result<Option<KeyInput>, String> {
    let event = event::read().map_err(|err| format!("read event failed: {err}"))?;
    let Event::Key(key_event) = event else {
        return Ok(None);
    };

    let mapped = match key_event.code {
        KeyCode::Char(c) => Some(KeyInput::Char(c)),
        KeyCode::Up => Some(KeyInput::Up),
        KeyCode::Down => Some(KeyInput::Down),
        KeyCode::Left => Some(KeyInput::Left),
        KeyCode::Right => Some(KeyInput::Right),
        _ => None,
    };

    Ok(mapped)
}

#[cfg(test)]
#[path = "console_tests.rs"]
mod console_tests;
