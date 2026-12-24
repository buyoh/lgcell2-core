//! clock（経過時間に合わせて切り替わる入力）の実行時の表と、切り替えの規則。
//!
//! 経過時間はホストが `SimulatorSimple::advance_time` で進める。コアは時計を読まない
//! （wasm32 では `Instant` が使えず、CLI のバッチ実行・テストは決定的に動かしたい）。
//! 規則と、状態を持つ理由は docs-ai/done-task/clock-input/01-time-model.md。

use std::collections::BTreeMap;
use std::time::Duration;

use crate::base::SimulationError;
use crate::circuit::flat::{CellAddr, FlatCircuit, InstanceId};
use crate::circuit::{ClockInterval, Input};

/// clock の実行時の表。間隔ごとに、対象の展開セルと状態（`ClockPhase`）を持ち、tick の開始時に値を書き込む。
///
/// ルートの clock と、定義の中の clock をインスタンスごとに実体化したものを、同じ表で持つ。
/// 同じ間隔の clock はすべて同じ値になる（位相は経過時間 0 に揃う）。
#[derive(Debug, Clone)]
pub struct ClockInputs {
    /// 使われている間隔だけ（`ClockInterval` の順）。
    groups: Vec<ClockGroup>,
}

/// 同じ間隔の clock の集まり。
#[derive(Debug, Clone)]
struct ClockGroup {
    interval: ClockInterval,
    /// この間隔の clock の対象の展開セル。不変。
    cells: Vec<usize>,
    phase: ClockPhase,
}

/// clock 1 種類（間隔ごと）の状態。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ClockPhase {
    /// 今の値。初期値 false。
    value: bool,
    /// 反転に使った境界の数。常に `crossed(elapsed)` 以下。
    consumed: u64,
    /// 最後に反転した tick の経過時間（初期値 0）。同じ経過時間の tick で 2 回反転しないために使う。
    flipped_at: Duration,
}

impl ClockPhase {
    /// tick の開始時に 1 回呼ぶ。`crossed` は経過時間 `elapsed` までに過ぎた境界の数。
    ///
    /// 性質: 前の tick から間隔以上の時間が経っていれば必ず反転する（tick が遅い環境では毎 tick 反転する）。
    /// 同じ経過時間の tick の間では 1 回まで。反転の回数の合計は `crossed` 以下。
    fn advance(&mut self, crossed: u64, elapsed: Duration) {
        // 反転は、まだ使っていない境界があり、前の反転から経過時間が進んでいるときだけ
        if crossed > self.consumed && elapsed > self.flipped_at {
            self.value = !self.value;
            self.flipped_at = elapsed;
            // 使っていない境界が 2〜3 つなら 1 つを次の反転に持ち越す（tick の時刻のゆらぎで反転を落とさない）。
            // 1 つ、または 4 つ以上（時間が飛んだ）なら、すべて使ったことにする
            self.consumed = match crossed - self.consumed {
                2 | 3 => crossed - 1,
                _ => crossed,
            };
        }
    }
}

/// 経過時間 `elapsed` までに過ぎた、間隔 `interval` の境界の数（`floor(elapsed / interval)`）。
///
/// 1/30・1/60 秒はナノ秒で割り切れないので、有理数のまま比べる（誤差が積もらない）。
fn crossed(interval: ClockInterval, elapsed: Duration) -> u64 {
    let (num, den) = interval.seconds();
    // Duration::MAX でも as_nanos() は約 1.8e28 で、den（60 以下）を掛けても u128 に収まる
    let count = elapsed.as_nanos() * u128::from(den) / (u128::from(num) * 1_000_000_000);
    u64::try_from(count).unwrap_or(u64::MAX)
}

impl ClockInputs {
    /// ルートの clock（`inputs` のうち `Input::Clock`）と、`flat` の各インスタンスの定義の clock を実体化する。
    /// target の存在は回路の構築時に検証済みであること。
    pub fn new(inputs: &[Input], flat: &FlatCircuit) -> Self {
        let mut cells_by_interval: BTreeMap<ClockInterval, Vec<usize>> = BTreeMap::new();
        for input in inputs {
            match input {
                Input::Clock(clock) => {
                    let cell = flat
                        .root_index(clock.target())
                        .expect("clock target must be a root cell");
                    cells_by_interval
                        .entry(clock.interval())
                        .or_default()
                        .push(cell);
                }
                Input::Generator(_) | Input::Button(_) | Input::Random(_) => {}
            }
        }

        for (id, info) in flat.instances().iter().enumerate() {
            let Some(def) = &info.def else { continue };
            let instance = InstanceId::new(id as u32);
            for clock in def.clocks() {
                let cell = flat
                    .index_of(CellAddr::new(instance, clock.target()))
                    .expect("clock target must be a cell of the definition");
                cells_by_interval
                    .entry(clock.interval())
                    .or_default()
                    .push(cell);
            }
        }

        let groups = cells_by_interval
            .into_iter()
            .map(|(interval, cells)| ClockGroup {
                interval,
                cells,
                phase: ClockPhase::default(),
            })
            .collect();
        Self { groups }
    }

    /// 経過時間 `elapsed` で各間隔の状態を進め、値を対象セルに書き込む。tick の開始時に 1 回だけ呼ぶ。
    pub fn apply(&mut self, cell_values: &mut [bool], elapsed: Duration) {
        for group in &mut self.groups {
            group
                .phase
                .advance(crossed(group.interval, elapsed), elapsed);
            for &cell in &group.cells {
                cell_values[cell] = group.phase.value;
            }
        }
    }
}

/// ミリ秒（WASM の `advanceTime` の引数）を `Duration` に変換する。
///
/// 負・NaN・無限大・`Duration` に収まらない値は `InvalidTimeAdvance`。`-0` は 0。
/// エラーの JS 値は wasm32 以外で作れないので、変換をここに置いてネイティブでテストする。
// WASM の advanceTime だけが使う（wasm feature なしのビルドでは未使用）
#[cfg_attr(not(feature = "wasm"), allow(dead_code))]
pub fn duration_from_millis(ms: f64) -> Result<Duration, SimulationError> {
    Duration::try_from_secs_f64(ms / 1000.0).map_err(|_| SimulationError::InvalidTimeAdvance {
        ms: format_millis(ms),
    })
}

/// エラーメッセージ用のミリ秒の表示。JS の表記（`NaN`・`Infinity`）に合わせ、
/// 極端な値は指数表記にする（f64 の Display は指数表記を使わず、`1e300` が 301 文字になるため）。
fn format_millis(ms: f64) -> String {
    if ms.is_nan() {
        "NaN".to_string()
    } else if ms.is_infinite() {
        if ms > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
    } else if ms == 0.0 || (1e-6..1e15).contains(&ms.abs()) {
        ms.to_string()
    } else {
        format!("{ms:e}")
    }
}

#[cfg(test)]
#[path = "clock_tests.rs"]
mod clock_tests;
