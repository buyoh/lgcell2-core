use crate::circuit::{Button, CellLight, DEFAULT_BUTTON_VALUE, Generator, Pos, Tester};

/// 回路外から値を注入する Input コンポーネントの共通インターフェース。
/// 各 tick の開始時に、対象セルへ値を書き込む。
pub trait InputComponent {
    /// 対象セルを返す。
    fn target(&self) -> Pos;

    /// 指定 tick の値を返す。ボタンは tick によらない値をシミュレータが保持するので、
    /// ここでは操作されていない状態の値（既定値）を返す。エンジンはボタンのセルにこの値を使わず、
    /// 保持している値（`simulation::ButtonInputs`）を書き込むこと。
    fn value_at(&self, tick: u64) -> bool;
}

/// 回路状態を観測する Output コンポーネントの共通インターフェース。
pub trait OutputComponent {
    /// 対象のインスタンスパスを返す。空ならルート回路。
    fn instance(&self) -> &str;

    /// 対象セル（`instance()` のインスタンスの定義のローカル座標）を返す。
    fn target(&self) -> Pos;
}

/// Input コンポーネント定義。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Generator(Generator),
    /// GUI から操作するボタン（toggle / pulse / push）。
    Button(Button),
}

impl InputComponent for Input {
    fn target(&self) -> Pos {
        match self {
            Input::Generator(generator) => generator.target(),
            Input::Button(button) => button.target(),
        }
    }

    fn value_at(&self, tick: u64) -> bool {
        match self {
            Input::Generator(generator) => generator.value_at(tick),
            // ボタンの値は tick によらず、シミュレータが保持する（ButtonInputs）
            Input::Button(_) => DEFAULT_BUTTON_VALUE,
        }
    }
}

/// Output コンポーネント定義。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Tester(Tester),
    /// 表示用のライト。シミュレーションとテスター検証には影響しない。
    CellLight(CellLight),
}

impl Output {
    /// 出力の種類。重複の判定（種類ごと）に使う。
    pub fn kind(&self) -> OutputKind {
        match self {
            Output::Tester(_) => OutputKind::Tester,
            Output::CellLight(_) => OutputKind::CellLight,
        }
    }
}

/// Output コンポーネントの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutputKind {
    Tester,
    CellLight,
}

impl OutputComponent for Output {
    fn instance(&self) -> &str {
        match self {
            Output::Tester(tester) => tester.instance(),
            Output::CellLight(_) => "",
        }
    }

    fn target(&self) -> Pos {
        match self {
            Output::Tester(tester) => tester.target(),
            Output::CellLight(light) => light.target(),
        }
    }
}
