use std::cell::Cell;

use super::run_restore_steps;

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
