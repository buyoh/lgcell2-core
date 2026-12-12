use crate::base::CircuitError;
use crate::circuit::Pos;

/// ポート列。全要素が同一 x 座標で、配列順に y が 1 ずつ増加することを保証する。空も許す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortColumn(Vec<Pos>);

impl PortColumn {
    /// ポート列を作る。違反した場合は、最初に規則を破ったポートを `InvalidPortColumn` で返す。
    pub fn new(ports: Vec<Pos>) -> Result<Self, CircuitError> {
        if let Some(first) = ports.first() {
            // Bug fix: 以前は `ports[0].y + i as i32` で期待値を計算しており、
            // i32 の境界付近の座標で debug では overflow の panic、release ではラップして
            // 連続していないポート列を受理していた。隣接要素の差を i64 で比較する。
            for pair in ports.windows(2) {
                if pair[1].x != first.x || i64::from(pair[1].y) - i64::from(pair[0].y) != 1 {
                    return Err(CircuitError::InvalidPortColumn(pair[1]));
                }
            }
        }
        Ok(Self(ports))
    }

    pub fn as_slice(&self) -> &[Pos] {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// 列の x 座標。空なら None。
    pub fn x(&self) -> Option<i32> {
        self.0.first().map(|p| p.x)
    }

    /// 辞書順で最小のポート（列の先頭）。
    pub fn first(&self) -> Option<Pos> {
        self.0.first().copied()
    }

    /// 辞書順で最大のポート（列の末尾）。
    pub fn last(&self) -> Option<Pos> {
        self.0.last().copied()
    }

    /// p が列に含まれていれば、その添字を返す。列なので座標から算術で O(1) に求める。
    pub fn index_of(&self, p: Pos) -> Option<usize> {
        let first = self.0.first()?;
        if p.x != first.x {
            return None;
        }
        let offset = usize::try_from(i64::from(p.y) - i64::from(first.y)).ok()?;
        (offset < self.0.len()).then_some(offset)
    }

    pub fn contains(&self, p: Pos) -> bool {
        self.index_of(p).is_some()
    }
}
