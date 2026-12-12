use std::collections::{BTreeSet, HashMap};

use crate::circuit::{Circuit, Pos};
use crate::simulation::{Simulator, SimulatorSimple};
use crate::view::renderer::ViewRenderer;

fn make_state(cells: &[(i32, i32)], on_cells: &[(i32, i32)]) -> HashMap<Pos, bool> {
    let mut set = BTreeSet::new();
    for (x, y) in cells {
        set.insert(Pos::new(*x, *y));
    }

    let circuit = Circuit::from_parts(set, vec![], Vec::new(), Vec::new(), Vec::new())
        .expect("circuit must be valid");
    let mut sim = SimulatorSimple::new(circuit);

    for (x, y) in on_cells {
        sim.set_cell(Pos::new(*x, *y), true)
            .expect("cell should exist in state");
    }

    sim.replay_tick();
    sim.last_output().cells.clone()
}

#[test]
fn render_grid_maps_symbols() {
    let state = make_state(&[(0, 0), (1, 0), (0, 1)], &[(0, 0), (0, 1)]);
    let renderer = ViewRenderer::new(0, 0);

    let grid = renderer.render_grid(&state, 2, 2);

    assert_eq!(grid, "#_\r\n#.");
}

#[test]
fn render_grid_respects_viewport_offset() {
    let state = make_state(&[(5, 5), (6, 5)], &[(6, 5)]);
    let renderer = ViewRenderer::new(5, 5);

    let grid = renderer.render_grid(&state, 2, 1);

    assert_eq!(grid, "_#");
}

#[test]
fn render_status_bar_pads_to_terminal_width() {
    let renderer = ViewRenderer::new(0, 0);

    let status = renderer.render_status_bar(42, false, 10, 4, 60);

    assert_eq!(status.chars().count(), 60);
    assert!(status.contains("tick:42 | running"));
    assert!(status.contains("(q:quit space:pause arrows:scroll)"));
}

#[test]
fn scroll_updates_viewport() {
    let mut renderer = ViewRenderer::new(1, 2);

    renderer.scroll(-3, 4);

    assert_eq!(renderer.viewport(), (-2, 6));
}

/// 修正前は `viewport + dx` がオーバーフローし、debug では panic、release ではラップしていた。
#[test]
fn scroll_saturates_at_i32_bounds() {
    let mut renderer = ViewRenderer::new(i32::MAX - 1, i32::MIN + 1);

    renderer.scroll(5, -5);

    assert_eq!(renderer.viewport(), (i32::MAX, i32::MIN));
}

/// 修正前は `viewport_x + col` がオーバーフローしていた。i32 の範囲外は空白で描画する。
#[test]
fn render_grid_draws_blank_outside_i32_range() {
    let state = make_state(&[(i32::MAX, 0)], &[(i32::MAX, 0)]);
    let renderer = ViewRenderer::new(i32::MAX - 1, 0);

    let grid = renderer.render_grid(&state, 3, 1);

    assert_eq!(grid, ".# ");
}

/// 修正前は右下の座標の計算がオーバーフローしていた。右下は i32 の端で止まる。
#[test]
fn render_status_bar_saturates_bottom_right_at_i32_bounds() {
    let renderer = ViewRenderer::new(i32::MAX - 1, i32::MAX - 1);

    let status = renderer.render_status_bar(0, false, 10, 4, 120);

    assert!(
        status.contains("-(2147483647,2147483647)"),
        "status: {status}"
    );
}
