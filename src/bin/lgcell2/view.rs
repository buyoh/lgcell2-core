use std::time::{Duration, Instant};

use lgcell2_core::base::Rect;
use lgcell2_core::circuit::Circuit;
use lgcell2_core::platform::console::{
    Console, CrosstermConsole, KeyInput, install_restore_panic_hook,
};
use lgcell2_core::platform::terminal_guard::TerminalGuard;
use lgcell2_core::simulation::{OutputFormat, Simulator, SimulatorSimple};
use lgcell2_core::view::ViewRenderer;

const TICK_INTERVAL: Duration = Duration::from_millis(200);

/// ビューモードのエントリポイント。
pub fn run_view_mode(circuit: Circuit) -> Result<(), String> {
    if !circuit.modules().is_empty() {
        return Err("view mode does not support circuits with sub-circuit modules".to_string());
    }
    // 実端末を使う唯一の入口。panic 時にも端末を復元し、panic メッセージを通常の画面に出す。
    install_restore_panic_hook();
    let console = CrosstermConsole::new();
    run_view_loop(console, circuit)
}

fn run_view_loop<C: Console>(console: C, circuit: Circuit) -> Result<(), String> {
    run_view_loop_with_config(console, circuit, TICK_INTERVAL, None)
}

fn run_view_loop_with_config<C: Console>(
    console: C,
    circuit: Circuit,
    tick_interval: Duration,
    max_iterations: Option<usize>,
) -> Result<(), String> {
    // Bug fix: 以前はループの Err のときだけ leave_alternate_screen() を呼んでおり、
    // ループ中に panic すると端末が raw モード・代替画面のまま残った。
    // TerminalGuard が unwind 中の Drop でも復元する。
    let mut guard = TerminalGuard::enter(console)?;
    let run_result = run_loop(guard.console_mut(), circuit, tick_interval, max_iterations);
    let leave_result = guard.leave();

    match (run_result, leave_result) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(err), Ok(())) => Err(err),
        (Ok(()), Err(leave_err)) => Err(leave_err),
        (Err(run_err), Err(leave_err)) => Err(format!(
            "view loop failed: {run_err}; and terminal restore failed: {leave_err}"
        )),
    }
}

/// 描画とキー入力・tick の進行を繰り返す。端末の移行と復元は呼び出し側が行う。
fn run_loop<C: Console>(
    console: &mut C,
    circuit: Circuit,
    tick_interval: Duration,
    max_iterations: Option<usize>,
) -> Result<(), String> {
    let (x, y) = initial_viewport(&circuit);
    // 出力は端末に描画する範囲のセルだけにする（code-review-2026-12-12/07 案 3）。
    // 範囲は描画のたびに sync_output_viewport で合わせる。最初は空
    let mut simulator =
        SimulatorSimple::with_output_format(circuit, OutputFormat::ViewPort(vec![]));
    let mut output_rect: Option<Rect> = None;
    let mut renderer = ViewRenderer::new(x, y);
    let mut paused = false;
    let mut tick_started_at = Instant::now();
    let mut iterations = 0usize;

    sync_output_viewport(console, &renderer, &mut simulator, &mut output_rect)?;
    render_once(console, &renderer, &simulator, paused)?;

    loop {
        if max_iterations.is_some_and(|limit| iterations >= limit) {
            break;
        }
        iterations += 1;

        let timeout = if paused {
            None
        } else {
            Some(tick_interval.saturating_sub(tick_started_at.elapsed()))
        };

        if let Some(key) = console.poll_event(timeout)? {
            match key {
                KeyInput::Char('q') => break,
                KeyInput::Char(' ') => paused = !paused,
                KeyInput::Up => renderer.scroll(0, -1),
                KeyInput::Down => renderer.scroll(0, 1),
                KeyInput::Left => renderer.scroll(-1, 0),
                KeyInput::Right => renderer.scroll(1, 0),
                KeyInput::Char(_) => {}
            }
        }

        if !paused && tick_started_at.elapsed() >= tick_interval {
            simulator.tick();
            tick_started_at = Instant::now();
        }

        sync_output_viewport(console, &renderer, &mut simulator, &mut output_rect)?;
        render_once(console, &renderer, &simulator, paused)?;
    }

    Ok(())
}

fn render_once<C: Console>(
    console: &mut C,
    renderer: &ViewRenderer,
    simulator: &SimulatorSimple,
    paused: bool,
) -> Result<(), String> {
    let output = simulator.last_output();
    let (cols, rows) = console.size()?;
    // ステータスバーには完了した tick 数を表示する（初期 0、1 tick 後 1）
    let frame = renderer.render_frame(&output.cells, simulator.current_tick(), paused, cols, rows);
    console.write_frame(&frame)
}

/// シミュレータの出力形式を、いまの端末の大きさでグリッドに描画する範囲に合わせる。
/// 範囲が変わったとき（スクロール・端末の大きさの変更）だけ、出力形式を変えて出力を作り直す。
/// `output_rect` は、いまのシミュレータの出力形式（ViewPort）の範囲。
fn sync_output_viewport<C: Console>(
    console: &C,
    renderer: &ViewRenderer,
    simulator: &mut SimulatorSimple,
    output_rect: &mut Option<Rect>,
) -> Result<(), String> {
    let (cols, rows) = console.size()?;
    let rect = renderer.grid_rect(cols, rows);
    if *output_rect == rect {
        return Ok(());
    }
    simulator.set_output_format(OutputFormat::ViewPort(rect.iter().cloned().collect()));
    // ビューモードは tick() 単位でしか進めないので、ここでは更新中でない
    simulator.replay_tick();
    *output_rect = rect;
    Ok(())
}

fn initial_viewport(circuit: &Circuit) -> (i32, i32) {
    let mut cells = circuit.cells().iter();
    let Some(first) = cells.next() else {
        return (0, 0);
    };

    let mut min_x = first.x;
    let mut min_y = first.y;

    for pos in cells {
        if pos.x < min_x {
            min_x = pos.x;
        }
        if pos.y < min_y {
            min_y = pos.y;
        }
    }

    (min_x, min_y)
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod view_tests;
