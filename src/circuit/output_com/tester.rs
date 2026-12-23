use crate::base::CircuitError;
use crate::circuit::{OutputComponent, Pos};

/// tick ごとの期待パターンでセル値を検証するテスター。期待パターンは空でないことを保証する。
///
/// 観測対象は、インスタンスパス（空ならルート回路）と、そのインスタンスの定義のローカル座標で表す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tester {
    /// インスタンスパス（モジュール名を `/` でつないだもの）。空ならルート回路。
    instance: String,
    target: Pos,
    expected: Vec<Option<bool>>,
    is_loop: bool,
}

impl Tester {
    /// ルート回路のセルを観測するテスターを作成する。expected が空なら `EmptyTesterPattern` を返す。
    pub fn new(
        target: Pos,
        expected: Vec<Option<bool>>,
        is_loop: bool,
    ) -> Result<Self, CircuitError> {
        Self::in_instance(String::new(), target, expected, is_loop)
    }

    /// インスタンス（パス。空ならルート）の、定義のローカル座標 target を観測するテスターを作成する。
    /// expected が空なら `EmptyTesterPattern` を返す。パスの検証は回路の構築時（`Circuit::from_parts`）に行う。
    ///
    /// Bug fix (code-review 06): 以前は空パターンを検証せず、Rust API から空パターンの
    /// loop テスターを作ると `expected_at` が `% 0` で panic していた。
    /// 空でないことを型の不変条件にする。
    ///
    /// Bug fix (error-source-identification): 以前は `new` がパスを知らずにパターンを検証し
    /// （パスは後から `with_instance` で付けていた）、インスタンスの定義のローカル座標を
    /// `EmptyTesterPattern` の pos に入れていた。そのため pos がルートの座標として誤って解釈された。
    /// パスを受け取ってから検証し、エラーにパスを持たせる（パスがあれば `pos()` は None）。
    pub fn in_instance(
        instance: String,
        target: Pos,
        expected: Vec<Option<bool>>,
        is_loop: bool,
    ) -> Result<Self, CircuitError> {
        if expected.is_empty() {
            return Err(CircuitError::EmptyTesterPattern {
                pos: target,
                instance,
            });
        }
        Ok(Self {
            instance,
            target,
            expected,
            is_loop,
        })
    }

    /// 観測対象のインスタンスパスを返す。空ならルート回路。
    pub fn instance(&self) -> &str {
        &self.instance
    }

    /// 観測対象セル（インスタンスの定義のローカル座標）を返す。
    pub fn target(&self) -> Pos {
        self.target
    }

    /// 期待パターンを返す。
    pub fn expected(&self) -> &[Option<bool>] {
        &self.expected
    }

    /// ループモードかどうかを返す。
    pub fn is_loop(&self) -> bool {
        self.is_loop
    }

    /// 指定 tick における期待値を返す。
    /// None は「検証しない」を表す。
    pub fn expected_at(&self, tick: u64) -> Option<bool> {
        let len = self.expected.len() as u64;
        if self.is_loop {
            self.expected[(tick % len) as usize]
        } else if tick < len {
            self.expected[tick as usize]
        } else {
            None
        }
    }
}

impl OutputComponent for Tester {
    fn instance(&self) -> &str {
        self.instance()
    }

    fn target(&self) -> Pos {
        self.target()
    }
}

#[cfg(test)]
#[path = "tester_tests.rs"]
mod tester_tests;
