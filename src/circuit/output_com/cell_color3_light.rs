use crate::base::CircuitError;
use crate::circuit::Pos;

/// 3 bit カラーライト（出力コンポーネント。JSON の `cell_color3_light`）。2×2 のマスを占め、
/// 左上・右上・左下の 3 セル（R, G, B）の値を色として表示する。右下は端子のないマス。
///
/// ```text
///          x      x+1
///   y    [ R ]  [ G ]
///   y+1  [ B ]  [   ]
/// ```
///
/// GUI が描画方法を決めるための指定で、シミュレーションの動作には影響しない（テスター検証でも無視する）。
/// 右・下のマスの座標が i32 に収まることを型の不変条件にする。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellColor3Light {
    origin: Pos,
}

impl CellColor3Light {
    /// origin の x または y が `i32::MAX` なら `ColorLightOutOfRange(origin)`（右・下のマスの座標が作れない）。
    pub fn new(origin: Pos) -> Result<Self, CircuitError> {
        if origin.x == i32::MAX || origin.y == i32::MAX {
            return Err(CircuitError::ColorLightOutOfRange(origin));
        }
        Ok(Self { origin })
    }

    /// 左上（R 端子）。
    pub fn origin(&self) -> Pos {
        self.origin
    }

    /// 端子（R, G, B の順）。
    pub fn terminals(&self) -> [Pos; 3] {
        let Pos { x, y } = self.origin;
        [Pos::new(x, y), Pos::new(x + 1, y), Pos::new(x, y + 1)]
    }

    /// 端子のないマス（右下）。
    pub fn blank(&self) -> Pos {
        Pos::new(self.origin.x + 1, self.origin.y + 1)
    }

    /// 占有する 4 マス（R, G, B, 右下）。
    pub fn footprint(&self) -> [Pos; 4] {
        let [r, g, b] = self.terminals();
        [r, g, b, self.blank()]
    }
}
