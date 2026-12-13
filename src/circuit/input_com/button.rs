use crate::circuit::Pos;

/// ボタンの種類。JSON の `type`（`toggle_btn` / `pulse_btn` / `push_btn`）に対応する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonKind {
    /// 押す度に値が切り替わる（反転は GUI 側で行い、コアは値を受け取るだけ）。
    Toggle,
    /// 押したあと 1 tick だけ true を出力する。シミュレータが適用後に false に戻す。
    Pulse,
    /// 押している間だけ true を出力する。
    Push,
}

/// ボタンの既定の出力値（GUI から操作されていない状態。CLI では常にこの値）。
pub const DEFAULT_BUTTON_VALUE: bool = false;

/// GUI から操作するボタン（インタラクティブ入力コンポーネント）。
///
/// 値はシミュレータが保持し（`simulation::button::ButtonInputs`）、tick の開始時に対象セルへ書き込む。
/// この構造体は種類と対象セルだけを持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    kind: ButtonKind,
    target: Pos,
}

impl Button {
    pub fn new(kind: ButtonKind, target: Pos) -> Self {
        Self { kind, target }
    }

    pub fn kind(&self) -> ButtonKind {
        self.kind
    }

    pub fn target(&self) -> Pos {
        self.target
    }
}
