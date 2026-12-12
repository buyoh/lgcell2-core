use std::collections::HashMap;

use crate::base::Rect;
use crate::circuit::Pos;

const HELP_TEXT: &str = "(q:quit space:pause arrows:scroll)";

/// ビューモードのフレーム文字列を生成するレンダラー。
#[derive(Debug, Clone)]
pub struct ViewRenderer {
    viewport_x: i32,
    viewport_y: i32,
}

impl ViewRenderer {
    pub fn new(viewport_x: i32, viewport_y: i32) -> Self {
        Self {
            viewport_x,
            viewport_y,
        }
    }

    /// cols x rows のグリッド領域を生成する。
    ///
    /// 座標の範囲（i32）の外は空白で描画する（`.` はセルのない座標）。
    pub fn render_grid(&self, state: &HashMap<Pos, bool>, cols: u16, rows: u16) -> String {
        let mut output = String::with_capacity((cols as usize + 1) * rows as usize);

        for row in 0..rows {
            let y = self.viewport_y.checked_add(i32::from(row));
            for col in 0..cols {
                // Bug fix: 以前は `viewport_x + col as i32` で座標を計算しており、
                // i32 の端の近くでは debug で overflow の panic（raw モードのまま端末が壊れる）、
                // release ではラップして反対側の端のセルを描画していた。
                // checked_add で計算し、範囲外は空白にする。
                let x = self.viewport_x.checked_add(i32::from(col));
                let ch = match x.zip(y) {
                    None => ' ',
                    Some((x, y)) => match state.get(&Pos::new(x, y)) {
                        Some(true) => '#',
                        Some(false) => '_',
                        None => '.',
                    },
                };
                output.push(ch);
            }
            if row + 1 < rows {
                // raw モードでは OPOST が無効なため、\n だけでは
                // カーソルが列 0 に戻らない。\r\n を使用する。
                output.push_str("\r\n");
            }
        }

        output
    }

    /// ステータスバー文字列を生成する。
    ///
    /// `tick` には完了した tick 数（`Simulator::current_tick()`）を渡す。初期状態は 0。
    pub fn render_status_bar(
        &self,
        tick: u64,
        paused: bool,
        grid_cols: u16,
        grid_rows: u16,
        total_width: u16,
    ) -> String {
        let state = if paused { "paused" } else { "running" };

        let x1 = self.viewport_x;
        let y1 = self.viewport_y;
        // 右下の座標は i32 の端で止める（以前は加算がオーバーフローしていた）
        let x2 = x1.saturating_add(i32::from(grid_cols.saturating_sub(1)));
        let y2 = y1.saturating_add(i32::from(grid_rows.saturating_sub(1)));

        let left = format!("tick:{tick} | {state} | ({x1},{y1})-({x2},{y2})");
        fit_status_line(&left, HELP_TEXT, total_width as usize)
    }

    /// グリッド + ステータスバーを結合したフレーム文字列を生成する。
    ///
    /// `tick` には完了した tick 数（`Simulator::current_tick()`）を渡す。初期状態は 0。
    pub fn render_frame(
        &self,
        state: &HashMap<Pos, bool>,
        tick: u64,
        paused: bool,
        cols: u16,
        rows: u16,
    ) -> String {
        if rows == 0 {
            return String::new();
        }

        let grid_rows = rows.saturating_sub(1);
        let grid = self.render_grid(state, cols, grid_rows);
        let status = self.render_status_bar(tick, paused, cols, grid_rows, cols);

        if grid_rows == 0 {
            status
        } else {
            format!("{grid}\r\n{status}")
        }
    }

    /// 端末の大きさ cols x rows（ステータスバーの 1 行を含む）のとき、グリッドに描画する座標の範囲。
    /// グリッドが空（列か行が 0）なら `None`。範囲の右下は i32 の端で止める。
    pub fn grid_rect(&self, cols: u16, rows: u16) -> Option<Rect> {
        let grid_rows = rows.saturating_sub(1);
        if cols == 0 || grid_rows == 0 {
            return None;
        }
        let min = Pos::new(self.viewport_x, self.viewport_y);
        let max = Pos::new(
            self.viewport_x.saturating_add(i32::from(cols - 1)),
            self.viewport_y.saturating_add(i32::from(grid_rows - 1)),
        );
        Some(Rect::new(min, max))
    }

    /// ビューポートを移動する。座標の範囲（i32）の端で止まる。
    pub fn scroll(&mut self, dx: i32, dy: i32) {
        // Bug fix: 以前は `+=` で加算しており、i32 の端でスクロールすると
        // debug では overflow の panic、release ではラップして反対側の端に飛んでいた。
        // saturating_add で端に留める。
        self.viewport_x = self.viewport_x.saturating_add(dx);
        self.viewport_y = self.viewport_y.saturating_add(dy);
    }

    pub fn viewport(&self) -> (i32, i32) {
        (self.viewport_x, self.viewport_y)
    }
}

fn fit_status_line(left: &str, right: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }

    let left_count = left.chars().count();
    let right_count = right.chars().count();

    if left_count + 1 + right_count <= width {
        let spaces = width - left_count - right_count;
        return format!("{left}{}{}", " ".repeat(spaces), right);
    }

    if right_count >= width {
        return right.chars().take(width).collect();
    }

    let max_left = width - right_count - 1;
    let truncated_left: String = left.chars().take(max_left).collect();
    let spaces = width - truncated_left.chars().count() - right_count;
    format!("{truncated_left}{}{}", " ".repeat(spaces), right)
}

#[cfg(test)]
#[path = "renderer_tests.rs"]
mod renderer_tests;
