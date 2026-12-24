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
    run_view_loop_with_config(CrosstermConsole::new(), circuit, TICK_INTERVAL, None)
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
    // clock の経過時間の基準。tick_started_at は tick() の後に戻すので、これを使うと tick() の計算時間が
    // 経過時間に入らず、tick が重い回路ほど clock が遅れる。tick の周期とは別に持つ
    let mut time_base = Instant::now();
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
                KeyInput::Char(' ') => {
                    paused = !paused;
                    let now = Instant::now();
                    if paused {
                        // 前の tick から一時停止までの実時間を経過時間に入れる（tick は進めないので表示は変わらない）。
                        // 入れないと、一時停止を繰り返すたびに clock が最大 1 tick 周期ぶん遅れる
                        simulator.advance_time(now - time_base);
                    }
                    // 一時停止中の時間は経過時間に入れない。tick の周期（tick_started_at）は変えない
                    time_base = now;
                }
                KeyInput::Up => renderer.scroll(0, -1),
                KeyInput::Down => renderer.scroll(0, 1),
                KeyInput::Left => renderer.scroll(-1, 0),
                KeyInput::Right => renderer.scroll(1, 0),
                KeyInput::Char(_) => {}
            }
        }

        if !paused && tick_started_at.elapsed() >= tick_interval {
            // 前の tick の開始から今までの実時間（tick() の計算時間を含む）を経過時間にする
            let now = Instant::now();
            simulator.advance_time(now - time_base);
            time_base = now;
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
    let cells = circuit.cells();
    let min_x = cells.iter().map(|pos| pos.x).min().unwrap_or(0);
    let min_y = cells.iter().map(|pos| pos.y).min().unwrap_or(0);
    (min_x, min_y)
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod view_tests;
