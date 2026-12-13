use crate::circuit::Pos;

/// セルライト（出力コンポーネント）。対象セルの値が true のとき点灯する。
///
/// GUI が描画方法を決めるための指定で、シミュレーションの動作には影響しない
/// （テスター検証でも無視する）。点灯状態は GUI が対象セルの値（`getCell` / `getInstanceCell`）から決める。
/// ルートに置いたライトは常にルートのセルを指す（インスタンスの中のライトは定義の中に置く）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellLight {
    target: Pos,
}

impl CellLight {
    pub fn new(target: Pos) -> Self {
        Self { target }
    }

    pub fn target(&self) -> Pos {
        self.target
    }
}
