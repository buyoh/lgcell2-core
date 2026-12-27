use crate::circuit::{
    Button, CellColor3Light, CellLight, Clock, Generator, Pos, RandomInput, Tester,
};

/// 回路外から値を注入する Input コンポーネントの共通インターフェース。
/// 各 tick の開始時に、シミュレータが対象セルへ値を書き込む。
///
/// 値はコンポーネントの種類ごとに決め方が違う（generator は `Generator::value_at`、
/// ボタンはシミュレータが保持する値、rand_in はシミュレータのシード、clock はシミュレータの経過時間）ので、
/// ここでは対象セルだけを返す。
pub trait InputComponent {
    /// 対象セルを返す。
    fn target(&self) -> Pos;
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
    /// tick ごとにランダムな値を出力する（rand_in）。
    Random(RandomInput),
    /// 経過時間に合わせて切り替わる（clock）。
    Clock(Clock),
}

impl InputComponent for Input {
    fn target(&self) -> Pos {
        match self {
            Input::Generator(generator) => generator.target(),
            Input::Button(button) => button.target(),
            Input::Random(random) => random.target(),
            Input::Clock(clock) => clock.target(),
        }
    }
}

/// Output コンポーネント定義。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Tester(Tester),
    /// 表示用のライト。シミュレーションとテスター検証には影響しない。
    CellLight(CellLight),
    /// 3 bit カラーライト。シミュレーションとテスター検証には影響しない。
    CellColor3Light(CellColor3Light),
}

impl Output {
    /// 出力の種類。重複の判定（種類ごと）に使う。
    pub fn kind(&self) -> OutputKind {
        match self {
            Output::Tester(_) => OutputKind::Tester,
            Output::CellLight(_) => OutputKind::CellLight,
            Output::CellColor3Light(_) => OutputKind::CellColor3Light,
        }
    }

    /// この出力がルート回路のセルとして必要とする座標（`Circuit::from_parts` が加える）。
    /// tester・cell_light は target、cell_color3_light は 3 端子（R, G, B の順）。
    /// インスタンスの中を観測する tester は、target がその定義のセルなので返さない。
    pub fn cells(&self) -> impl Iterator<Item = Pos> {
        // match の腕ごとにイテレータの型が変わらないよう、固定長の配列と長さにそろえる
        let (cells, len) = match self {
            Output::Tester(tester) if !tester.instance().is_empty() => ([tester.target(); 3], 0),
            Output::Tester(tester) => ([tester.target(); 3], 1),
            Output::CellLight(light) => ([light.target(); 3], 1),
            Output::CellColor3Light(light) => (light.terminals(), 3),
        };
        cells.into_iter().take(len)
    }
}

/// Output コンポーネントの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutputKind {
    Tester,
    CellLight,
    CellColor3Light,
}

impl OutputComponent for Output {
    fn instance(&self) -> &str {
        match self {
            Output::Tester(tester) => tester.instance(),
            Output::CellLight(_) | Output::CellColor3Light(_) => "",
        }
    }

    fn target(&self) -> Pos {
        match self {
            Output::Tester(tester) => tester.target(),
            Output::CellLight(light) => light.target(),
            // 左上（R 端子）をコンポーネントの位置とする
            Output::CellColor3Light(light) => light.origin(),
        }
    }
}
