use std::collections::HashMap;

use crate::base::{Rect, SimulationError};
use crate::circuit::flat::CellAddr;
use crate::circuit::{Circuit, Pos};

/// `Simulator::step()` の戻り値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepResult {
    /// 1 セル処理完了。現在の tick にまだ未処理セルがある。
    Continue,
    /// 現在の tick の全セル処理完了。
    TickComplete,
}

/// テスター検証の不一致結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TesterResult {
    /// テスターの対象のインスタンスパス。空ならルート回路。
    pub instance: String,
    /// テスターの対象セル（`instance` のインスタンスの定義のローカル座標）。
    pub target: Pos,
    pub tick: u64,
    pub expected: bool,
    pub actual: bool,
}

/// tick 完了時の出力形式。
#[derive(Debug, Clone)]
pub enum OutputFormat {
    /// すべてのセルの状態を収集する。
    AllCell,
    /// 指定された矩形領域内のセルのみ収集する。
    ViewPort(Vec<Rect>),
}

/// 出力キャッシュのスナップショット（初期状態、または直近に完了した tick の状態）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickOutput {
    /// 直近に完了した tick の番号（0 始まり）。
    /// tick を 1 つも完了していない初期状態では `None`。
    /// 完了した tick 数が必要な場合は `Simulator::current_tick()` を使う。
    pub tick: Option<u64>,
    pub cells: HashMap<Pos, bool>,
}

/// シミュレーションエンジンの公開インターフェース。
pub trait Simulator {
    /// 1 セル分だけ進める。中断ポイント。
    /// セル数 0 の回路では、1 回の呼び出しで何も変化しない tick を完了し `TickComplete` を返す。
    fn step(&mut self) -> StepResult;

    /// 直近で完了した tick のテスター検証を行い、不一致を返す。
    fn verify_testers(&self) -> Vec<TesterResult>;

    /// 回路定義を取得する。
    fn circuit(&self) -> &Circuit;

    /// 指定セルの値を更新する。更新完了状態（`is_updating() == false`）でだけ呼べる。
    ///
    /// 現在の値と前 tick の値の両方を設定し、出力キャッシュにもすぐ反映する。
    /// ワイヤやモジュールで駆動されるセルの値は、次の tick でそのセルを計算したときに
    /// 上書きされる。ただし前 tick の値も設定するので、そのセルを入力元とする遅延ワイヤは
    /// 設定した値を読む（順序回路の初期状態を与えるのに使える）。
    ///
    /// 存在しないセルなら `UnknownCell`、tick の途中なら `SetCellWhileUpdating` を返す。
    fn set_cell(&mut self, pos: Pos, value: bool) -> Result<(), SimulationError>;

    /// 現在の出力キャッシュを返す。
    fn last_output(&self) -> &TickOutput;

    /// 現在の状態から出力キャッシュのセルを再構築する。
    /// `TickOutput::tick`（直近に完了した tick の番号）は変えない。
    fn replay_tick(&mut self);

    /// 完了した tick 数を返す。
    fn current_tick(&self) -> u64;

    /// 現在 tick 内で次に処理される展開セルを返す。
    /// サブ回路の内部セルはルートの座標で表せないため、`CellAddr`（インスタンスとローカル座標）で返す。
    fn current_cell(&self) -> Option<CellAddr>;

    /// 出力形式を変更する。
    fn set_output_format(&mut self, output_format: OutputFormat);

    /// tick 内の更新処理中かどうかを返す。
    fn is_updating(&self) -> bool;

    /// 1 tick 完了まで進める。呼び出し後は更新完了状態になる。
    /// 更新中に呼ぶと、現在の tick の残りのセルを処理して完了させる（それを 1 tick と数える）。
    fn tick(&mut self) {
        while self.step() != StepResult::TickComplete {}
    }

    /// 指定 tick 数だけ進める。`ticks > 0` なら呼び出し後は更新完了状態になる。
    /// 更新中に呼ぶと、最初の 1 tick は現在の tick の残りだけを処理する（`tick()` と同じ）。
    fn run(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.tick();
        }
    }

    /// 指定 tick 数だけ進め、各 tick の状態を収集して返す。更新中の扱いは `run()` と同じ。
    ///
    /// 全 tick の状態をメモリに溜める（O(ticks × cells)）ので、テスト・デバッグ用。
    /// 出力の用途では、tick ごとに書き出す `simulation::report::write_simulation_output` を使う。
    fn run_with_snapshots(&mut self, ticks: u64) -> Vec<TickOutput> {
        // Bug fix: 以前は `Vec::with_capacity(ticks as usize)` で外部入力の tick 数のまま
        // 事前確保しており、巨大な値で capacity overflow の panic や確保失敗の abort が起きた
        // （wasm32 では `as usize` で上位ビットも切り捨てられた）。
        // 事前確保をやめ、push に応じて伸長させる。
        // 出力の用途（CLI・WASM の simulate）は tick ごとに書き出す simulation::report を使い、
        // tick 数の上限は WASM の simulate だけに設ける（code-review-2026-12-12/04）。
        let mut snapshots = Vec::new();
        for _ in 0..ticks {
            self.tick();
            snapshots.push(self.last_output().clone());
        }
        snapshots
    }

    /// 指定 tick 数だけ進め、各 tick のテスター検証結果を収集して返す。更新中の扱いは `run()` と同じ。
    fn run_with_verification(&mut self, ticks: u64) -> Vec<TesterResult> {
        let mut mismatches = Vec::new();
        for _ in 0..ticks {
            self.tick();
            mismatches.extend(self.verify_testers());
        }
        mismatches
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod engine_tests;
