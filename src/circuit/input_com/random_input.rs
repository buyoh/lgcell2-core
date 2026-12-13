use crate::circuit::Pos;

/// tick ごとにランダムな値を出力する入力コンポーネント（JSON の `rand_in`）。
///
/// 値はシミュレータが（シード, インスタンスパス, 座標, tick）から決める（`simulation::random::RandomInputs`）。
/// この構造体は対象セルだけを持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomInput {
    target: Pos,
}

impl RandomInput {
    pub fn new(target: Pos) -> Self {
        Self { target }
    }

    pub fn target(&self) -> Pos {
        self.target
    }
}
