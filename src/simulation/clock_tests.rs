use std::time::Duration;

use super::*;

const NS_PER_MS: u64 = 1_000_000;

/// 状態と反転の回数を持つテスト用のドライバ。`tick(elapsed)` で tick の開始時の `advance` を呼ぶ。
struct Driver {
    interval: ClockInterval,
    phase: ClockPhase,
    flips: u64,
    prev: Option<Duration>,
}

impl Driver {
    fn new(interval: ClockInterval) -> Self {
        Self {
            interval,
            phase: ClockPhase::default(),
            flips: 0,
            prev: None,
        }
    }

    /// tick の開始時の経過時間 `elapsed` で状態を進め、反転したかを返す。
    /// 各 tick の後に、規則の性質（最速の保証・間隔より速くならない）を確かめる。
    fn tick(&mut self, elapsed: Duration) -> bool {
        let before = self.phase.value;
        let crossed = crossed(self.interval, elapsed);
        self.phase.advance(crossed, elapsed);
        let flipped = self.phase.value != before;
        if flipped {
            self.flips += 1;
        }
        assert!(
            self.flips <= crossed,
            "flips {} must not exceed crossed {crossed} at {elapsed:?}",
            self.flips
        );
        if let Some(prev) = self.prev
            && elapsed - prev >= interval_duration(self.interval)
        {
            assert!(
                flipped,
                "must flip when at least one interval has passed since the previous tick ({prev:?} -> {elapsed:?})"
            );
        }
        self.prev = Some(elapsed);
        flipped
    }
}

/// 間隔以上かの判定に使う、間隔の長さ（切り上げたナノ秒）。
fn interval_duration(interval: ClockInterval) -> Duration {
    let (num, den) = interval.seconds();
    let ns = (u64::from(num) * 1_000_000_000).div_ceil(u64::from(den));
    Duration::from_nanos(ns)
}

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

#[test]
fn crossed_counts_boundaries_exactly() {
    let div60 = ClockInterval::Div60;
    assert_eq!(crossed(div60, Duration::from_nanos(16_666_666)), 0);
    assert_eq!(crossed(div60, Duration::from_nanos(16_666_667)), 1);
    assert_eq!(crossed(div60, Duration::from_secs(1)), 60);
    assert_eq!(crossed(ClockInterval::Div30, Duration::from_secs(1)), 30);
    assert_eq!(crossed(ClockInterval::Sec10, ms(9_999)), 0);
    assert_eq!(crossed(ClockInterval::Sec10, ms(10_000)), 1);
    assert_eq!(crossed(ClockInterval::Sec1, Duration::ZERO), 0);
    // 飽和して panic しない
    assert!(crossed(div60, Duration::MAX) > 0);
}

/// 要件: tick が約 1/40 秒の環境に 1/60 を置くと、毎 tick 反転する（設計の例の表と同じ値）。
#[test]
fn fastest_when_ticks_are_slower_than_interval() {
    let mut d = Driver::new(ClockInterval::Div60);
    let mut values = Vec::new();
    let mut consumed = Vec::new();
    for k in 0..=40u64 {
        let flipped = d.tick(ms(25 * k));
        assert_eq!(flipped, k >= 1, "tick {k}");
        values.push(d.phase.value);
        consumed.push(d.phase.consumed);
    }
    assert_eq!(d.flips, 40);
    assert_eq!(&consumed[..7], &[0, 1, 2, 3, 5, 6, 8]);
    assert_eq!(
        &values[..7],
        &[false, true, false, true, false, true, false]
    );
}

/// tick の間隔が間隔の 2 倍以上でも（境界を捨てても）毎 tick 反転する。
#[test]
fn fastest_when_boundaries_are_dropped() {
    let mut d = Driver::new(ClockInterval::Div60);
    for k in 0..=30u64 {
        d.tick(Duration::from_micros(33_400 * k));
    }
    assert_eq!(d.flips, 30);
}

/// tick が十分速ければ、境界を過ぎた後の最初の tick で反転し、間隔どおりになる。
#[test]
fn follows_interval_when_ticks_are_fast() {
    let mut d = Driver::new(ClockInterval::Div60);
    for k in 0..=1_000u64 {
        let elapsed = ms(k);
        let before = crossed(ClockInterval::Div60, elapsed.saturating_sub(ms(1)));
        let now = crossed(ClockInterval::Div60, elapsed);
        let flipped = d.tick(elapsed);
        assert_eq!(flipped, k > 0 && now > before, "tick {k}");
    }
    assert_eq!(d.flips, 60);
}

/// tick の時刻の小さなゆらぎで反転を落とさない。
#[test]
fn does_not_drop_flips_on_small_jitter() {
    let mut d = Driver::new(ClockInterval::Div60);
    let mut elapsed = 0u64;
    let mut step = 0;
    d.tick(ms(0));
    while elapsed < 1_000 {
        elapsed += if step % 2 == 0 { 18 } else { 15 };
        step += 1;
        d.tick(ms(elapsed));
        let crossed = crossed(ClockInterval::Div60, ms(elapsed));
        assert!(d.flips + 1 >= crossed, "dropped a flip at {elapsed}ms");
    }
    assert_eq!(elapsed, 1_008);
    assert_eq!(d.flips, 60);
}

/// 1 回時間を進めた後に多数の tick を進めても、反転は 1 回で、同じ経過時間の中で値が戻らない。
#[test]
fn flips_at_most_once_per_elapsed_time() {
    let mut d = Driver::new(ClockInterval::Div60);
    for frame in 0..=30u32 {
        let elapsed = Duration::from_secs(u64::from(frame)) / 30;
        let mut frame_flips = 0;
        for _ in 0..100 {
            if d.tick(elapsed) {
                frame_flips += 1;
            }
        }
        assert_eq!(frame_flips, u32::from(frame > 0), "frame {frame}");
    }
    assert_eq!(d.flips, 30);
}

/// 時間が飛んだら反転は 1 回だけで、捨てた境界を後で使わない。
#[test]
fn flips_once_after_time_jump() {
    let mut fast = Driver::new(ClockInterval::Div60);
    let mut slow = Driver::new(ClockInterval::Sec1);
    fast.tick(ms(0));
    slow.tick(ms(0));
    for i in 0..5 {
        assert_eq!(fast.tick(ms(10_000)), i == 0);
        assert_eq!(slow.tick(ms(10_000)), i == 0);
    }
    assert!(!slow.tick(ms(10_016)));
    assert!(!slow.tick(ms(10_033)));
}

/// 持ち越しが残った状態で境界が 2 つ過ぎても、1 つを持ち越す（使っていない境界が 3 つ）。
#[test]
fn carries_one_boundary_when_three_are_pending() {
    let mut d = Driver::new(ClockInterval::Div60);
    d.tick(ms(0));
    assert!(d.tick(ms(34)));
    assert_eq!(d.phase.consumed, 1);
    assert!(d.tick(ms(67)));
    assert_eq!(d.phase.consumed, 3);
    assert!(d.tick(ms(68)));
    assert_eq!(d.phase.consumed, 4);
}

/// 決まった数列の差分（0ms を含む）で、8 種類の間隔それぞれの性質（Driver が確かめる）を保つ。
#[test]
fn keeps_properties_for_irregular_steps() {
    const STEPS_MS: [u64; 9] = [0, 1, 3, 5, 16, 17, 25, 40, 1000];
    for interval in ClockInterval::ALL {
        let mut d = Driver::new(interval);
        let mut elapsed = Duration::ZERO;
        for i in 0..10_000usize {
            // 周期 9 の数列が単調にならないよう、添字をずらして混ぜる
            elapsed += ms(STEPS_MS[(i * 7 + i / 9) % STEPS_MS.len()]);
            d.tick(elapsed);
        }
        assert!(d.flips > 0, "{interval:?}");
    }
}

#[test]
fn duration_from_millis_converts_and_rejects_invalid_values() {
    assert_eq!(
        duration_from_millis(16.5).unwrap(),
        Duration::from_micros(16_500)
    );
    assert_eq!(duration_from_millis(0.0).unwrap(), Duration::ZERO);
    assert_eq!(duration_from_millis(-0.0).unwrap(), Duration::ZERO);
    assert_eq!(
        duration_from_millis(1000.0).unwrap().as_nanos(),
        u128::from(1_000 * NS_PER_MS)
    );
    for (value, shown) in [
        (-1.0, "-1"),
        (f64::NAN, "NaN"),
        (f64::INFINITY, "Infinity"),
        (1e300, "1e300"),
        (-1e-300, "-1e-300"),
    ] {
        let err = duration_from_millis(value).unwrap_err();
        assert_eq!(err.code(), "invalid-time-advance", "{value}");
        assert_eq!(
            err.to_string(),
            format!("invalid time advance: {shown} ms (must be a finite non-negative number)")
        );
    }
}
