use std::cell::Cell;

use super::{run_enter_steps, run_restore_steps};

#[test]
fn run_restore_steps_returns_ok_when_all_steps_succeed() {
    let result = run_restore_steps(|| Ok(()), || Ok(()));

    assert_eq!(result, Ok(()));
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
fn run_restore_steps_returns_second_error_when_only_second_fails() {
    let result = run_restore_steps(|| Ok(()), || Err("raw failed".to_string()));

    assert_eq!(result, Err("raw failed".to_string()));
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
