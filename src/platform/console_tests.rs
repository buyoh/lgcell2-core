use std::cell::Cell;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::{KeyInput, key_input, run_enter_steps, run_restore_steps, wait_key_or_resize};

fn key(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> KeyEvent {
    KeyEvent::new_with_kind(code, modifiers, kind)
}

/// 修正前は Resize も読み飛ばし、次のキー入力まで戻らなかった。
#[test]
fn waiting_ends_on_resize_but_skips_unused_events() {
    let space = key(KeyCode::Char(' '), KeyModifiers::NONE, KeyEventKind::Press);
    let mut events = vec![
        Event::FocusGained,
        Event::Resize(40, 10),
        Event::FocusLost,
        Event::Key(space),
    ]
    .into_iter();
    let mut read = || Ok(events.next().expect("must not read past the last event"));

    assert_eq!(wait_key_or_resize(&mut read), Ok(None));
    assert_eq!(wait_key_or_resize(&mut read), Ok(Some(KeyInput::Char(' '))));
}

/// 修正前は Release も押したものとして扱った（Windows で 1 回の操作が 2 回になる）。
#[test]
fn key_release_is_ignored() {
    let space = |kind| key_input(key(KeyCode::Char(' '), KeyModifiers::NONE, kind));

    assert_eq!(space(KeyEventKind::Press), Some(KeyInput::Char(' ')));
    assert_eq!(space(KeyEventKind::Repeat), Some(KeyInput::Char(' ')));
    assert_eq!(space(KeyEventKind::Release), None);
}

/// 修正前は Ctrl+C が `Char('c')` になり、無視されていた。
#[test]
fn ctrl_c_is_interrupt() {
    let c = |modifiers| key_input(key(KeyCode::Char('c'), modifiers, KeyEventKind::Press));

    assert_eq!(c(KeyModifiers::CONTROL), Some(KeyInput::Interrupt));
    assert_eq!(c(KeyModifiers::NONE), Some(KeyInput::Char('c')));
}

/// 修正前は 1 つ目（画面復帰）が失敗すると 2 つ目（raw モード解除）が呼ばれなかった。
#[test]
fn run_restore_steps_runs_second_step_even_if_first_fails() {
    let second_called = Cell::new(false);

    let result = run_restore_steps(
        || Err("leave failed".to_string()),
        || {
            second_called.set(true);
            Ok(())
        },
    );

    assert!(second_called.get());
    assert_eq!(result, Err("leave failed".to_string()));
}

#[test]
fn run_restore_steps_joins_errors_when_all_steps_fail() {
    let result = run_restore_steps(
        || Err("leave failed".to_string()),
        || Err("raw failed".to_string()),
    );

    assert_eq!(result, Err("leave failed; raw failed".to_string()));
}

/// 修正前は画面の切り替えに失敗すると、raw モードを有効にしたまま Err を返していた。
#[test]
fn run_enter_steps_rolls_back_when_enter_screen_fails() {
    let rollback_called = Cell::new(false);

    let result = run_enter_steps(
        || Ok(()),
        || Err("enter failed".to_string()),
        || {
            rollback_called.set(true);
            Ok(())
        },
    );

    assert!(rollback_called.get());
    assert_eq!(result, Err("enter failed".to_string()));
}

#[test]
fn run_enter_steps_joins_errors_when_rollback_also_fails() {
    let result = run_enter_steps(
        || Ok(()),
        || Err("enter failed".to_string()),
        || Err("raw failed".to_string()),
    );

    assert_eq!(
        result,
        Err("enter failed; rollback failed: raw failed".to_string())
    );
}

#[test]
fn run_enter_steps_does_not_continue_when_enable_raw_fails() {
    let enter_called = Cell::new(false);
    let rollback_called = Cell::new(false);

    let result = run_enter_steps(
        || Err("raw failed".to_string()),
        || {
            enter_called.set(true);
            Ok(())
        },
        || {
            rollback_called.set(true);
            Ok(())
        },
    );

    assert!(!enter_called.get());
    assert!(!rollback_called.get());
    assert_eq!(result, Err("raw failed".to_string()));
}
