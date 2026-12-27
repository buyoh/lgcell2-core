use crate::base::{CircuitError, Pos, Rect};
use crate::circuit::console::ConsoleName;

/// コンソールのビューポート・部品の大きさ（幅・高さ）。単位は抽象的な長さ（画面のピクセルではない）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConsoleSize {
    pub width: f64,
    pub height: f64,
}

/// コンソール上の矩形（左上の位置と大きさ）。単位はビューポートと同じ。原点は左上で、x は右、y は下。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConsoleRect {
    pub x: f64,
    pub y: f64,
    pub size: ConsoleSize,
}

/// 回路のセル（インスタンスパスとローカル座標）への参照。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleCellRef {
    /// インスタンスパス。空ならルート回路。
    pub instance: String,
    /// インスタンスの定義のローカル座標（ルートならルートの座標）。
    pub target: Pos,
}

/// コンソールライトの形。描画だけに使い、検証・シミュレーションに影響しない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleLightShape {
    /// 部品の矩形に内接する円（中心は矩形の中心、直径は min(幅, 高さ)）。
    #[default]
    Circle,
    /// 部品の矩形そのもの。
    Rect,
}

/// コンソール部品の種類と、種類ごとの参照先。
#[derive(Debug, Clone, PartialEq)]
pub enum ConsoleComponentKind {
    /// 回路のボタン（toggle / pulse / push）を操作する。
    Button {
        /// 操作するボタン。
        button: ConsoleCellRef,
        /// 表示に使うライト（cell_light・cell_color3_light）。None なら `button` のセルの値で表示する。
        light: Option<ConsoleCellRef>,
    },
    /// 回路のライト（cell_light・cell_color3_light）を（大きく）表示する。
    Light {
        /// 表示するライト。
        light: ConsoleCellRef,
        /// 描画の形。
        shape: ConsoleLightShape,
    },
    /// ルート回路の矩形領域（含む-含む）を映す。
    Window(Rect),
}

/// コンソール部品 1 つ。値を持つだけで、検証は `ConsoleLayout::new` が部品の添字付きでまとめて行う。
#[derive(Debug, Clone, PartialEq)]
pub struct ConsoleComponent {
    pub rect: ConsoleRect,
    pub label: Option<String>,
    pub kind: ConsoleComponentKind,
}

/// コンソール（GUI 向けの操作画面の配置）1 つ。名前・タイトルと、ビューポート・部品を持つ。
/// シミュレーションには影響しない。
///
/// 構築時に幾何（実数の有限性・正の大きさ・ビューポートへの収まり・ウィンドウの領域）を検証する。
/// 名前の一意性と回路への参照は検証しない（`Circuit::with_consoles` が `check_console_names` と
/// `check_console_refs` で検証する）。構築後は不変。
#[derive(Debug, Clone, PartialEq)]
pub struct ConsoleLayout {
    name: ConsoleName,
    /// 表示用の名前（省略可。値は検証しない）。
    title: Option<String>,
    viewport: ConsoleSize,
    components: Vec<ConsoleComponent>,
}

/// ビューポートの端の判定の許容誤差（ビューポートのその軸の長さに対する比）。
/// 実数の和の丸め誤差（例: 0.1 + 0.2 > 0.3）で、ちょうど端に置いた部品をエラーにしないため。
const EDGE_TOLERANCE: f64 = 1e-9;

impl ConsoleLayout {
    /// 幾何を次の順に検証し、最初に見つかった違反を返す。
    ///
    /// 1. ビューポートの幅・高さが有限かつ正（`InvalidConsoleViewport`）
    /// 2. 部品ごとに（配列の順に）:
    ///    1. pos が有限かつ 0 以上、size が有限かつ正（`InvalidConsoleComponentRect`）
    ///    2. ビューポートに収まる（許容誤差つき。`ConsoleComponentOutOfViewport`）
    ///    3. ウィンドウの領域が min ≤ max（`InvalidConsoleWindowRegion`）
    ///
    /// エラーにはコンソール名を入れる。
    pub fn new(
        name: ConsoleName,
        title: Option<String>,
        viewport: ConsoleSize,
        components: Vec<ConsoleComponent>,
    ) -> Result<Self, CircuitError> {
        let console = || name.as_str().to_string();
        if !is_positive(viewport.width) || !is_positive(viewport.height) {
            return Err(CircuitError::InvalidConsoleViewport { console: console() });
        }
        for (index, component) in components.iter().enumerate() {
            let ConsoleRect { x, y, size } = component.rect;
            // -0.0 >= 0.0 は真なので、-0.0 は受け付ける
            let pos_ok = x.is_finite() && y.is_finite() && x >= 0.0 && y >= 0.0;
            if !pos_ok || !is_positive(size.width) || !is_positive(size.height) {
                return Err(CircuitError::InvalidConsoleComponentRect {
                    console: console(),
                    index,
                });
            }
            // はみ出した量を許容誤差と比べる。和が f64 の範囲を超えると ∞ になり、収まらない扱いになる。
            // `x + 幅 <= ビューポートの幅 + ε` と書くと、ビューポートが f64::MAX に近いとき右辺も ∞ になり、
            // ∞ <= ∞ で ∞ にあふれた部品を受け付けてしまう（layout_tests の overflowing_sum_is_out_of_viewport）。
            // 許容誤差は軸ごと。和の丸め誤差はその軸の大きさに比例する。両軸で max(幅, 高さ) を使うと、
            // 極端な縦横比（例: [1e10, 1]）で短い軸の大きなはみ出しを受け付けてしまう
            let fits = x + size.width - viewport.width <= EDGE_TOLERANCE * viewport.width
                && y + size.height - viewport.height <= EDGE_TOLERANCE * viewport.height;
            if !fits {
                return Err(CircuitError::ConsoleComponentOutOfViewport {
                    console: console(),
                    index,
                });
            }
            if let ConsoleComponentKind::Window(region) = &component.kind
                && (region.min.x > region.max.x || region.min.y > region.max.y)
            {
                return Err(CircuitError::InvalidConsoleWindowRegion {
                    console: console(),
                    index,
                });
            }
        }
        Ok(Self {
            name,
            title,
            viewport,
            components,
        })
    }

    /// コンソール名（回路の中で一意）。
    pub fn name(&self) -> &ConsoleName {
        &self.name
    }

    /// 表示用の名前（省略されていれば None）。
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// ビューポート（基準サイズ）。
    pub fn viewport(&self) -> ConsoleSize {
        self.viewport
    }

    /// コンソール部品（描画順。後ろが上）。
    pub fn components(&self) -> &[ConsoleComponent] {
        &self.components
    }
}

/// 有限かつ正（NaN は false）。
fn is_positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod layout_tests;
