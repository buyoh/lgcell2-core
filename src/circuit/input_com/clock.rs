use crate::circuit::Pos;

/// clock の切り替わりの間隔（8 種類）。
///
/// 回路 JSON の表記（`"1/60"` など）は parser の `ClockIntervalJson` が持ち、この型は知らない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ClockInterval {
    /// 10 秒。
    Sec10,
    /// 5 秒。
    Sec5,
    /// 2 秒。
    Sec2,
    /// 1 秒。
    Sec1,
    /// 1/2 秒。
    Div2,
    /// 1/10 秒。
    Div10,
    /// 1/30 秒。
    Div30,
    /// 1/60 秒。
    Div60,
}

impl ClockInterval {
    /// すべての間隔（長い順）。
    pub const ALL: [ClockInterval; 8] = [
        ClockInterval::Sec10,
        ClockInterval::Sec5,
        ClockInterval::Sec2,
        ClockInterval::Sec1,
        ClockInterval::Div2,
        ClockInterval::Div10,
        ClockInterval::Div30,
        ClockInterval::Div60,
    ];

    /// 間隔を秒の分数 (分子, 分母) で返す。例: `Sec10` → (10, 1)、`Div60` → (1, 60)。
    pub fn seconds(self) -> (u32, u32) {
        match self {
            ClockInterval::Sec10 => (10, 1),
            ClockInterval::Sec5 => (5, 1),
            ClockInterval::Sec2 => (2, 1),
            ClockInterval::Sec1 => (1, 1),
            ClockInterval::Div2 => (1, 2),
            ClockInterval::Div10 => (1, 10),
            ClockInterval::Div30 => (1, 30),
            ClockInterval::Div60 => (1, 60),
        }
    }
}

/// 経過時間に合わせて値が切り替わる入力コンポーネント（JSON の `clock`）。
///
/// 値はシミュレータが経過時間から決める（`simulation::clock::ClockInputs`）。
/// この構造体は対象セルと間隔だけを持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clock {
    target: Pos,
    interval: ClockInterval,
}

impl Clock {
    pub fn new(target: Pos, interval: ClockInterval) -> Self {
        Self { target, interval }
    }

    pub fn target(&self) -> Pos {
        self.target
    }

    pub fn interval(&self) -> ClockInterval {
        self.interval
    }
}
