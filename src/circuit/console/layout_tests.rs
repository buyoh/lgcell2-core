//! JSON では NaN・Infinity を書けないので、`ConsoleLayout::new` に直接渡して確かめる
//! （WASM の型付き入力では JS の値として渡せる）。

use crate::base::{CircuitError, Pos, Rect};
use crate::circuit::console::{
    ConsoleComponent, ConsoleComponentKind, ConsoleLayout, ConsoleName, ConsoleRect, ConsoleSize,
};

/// 名前・タイトルを固定して `ConsoleLayout::new` を呼ぶ（幾何の検証だけを確かめる）。
fn layout(
    viewport: ConsoleSize,
    components: Vec<ConsoleComponent>,
) -> Result<ConsoleLayout, CircuitError> {
    ConsoleLayout::new(
        ConsoleName::new("c".into()).unwrap(),
        None,
        viewport,
        components,
    )
}

fn size(width: f64, height: f64) -> ConsoleSize {
    ConsoleSize { width, height }
}

fn window(x: f64, y: f64, width: f64, height: f64) -> ConsoleComponent {
    ConsoleComponent {
        rect: ConsoleRect {
            x,
            y,
            size: size(width, height),
        },
        label: None,
        kind: ConsoleComponentKind::Window(Rect::new(Pos::new(0, 0), Pos::new(0, 0))),
    }
}

const NON_FINITE: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

#[test]
fn viewport_must_be_finite() {
    for value in NON_FINITE {
        for viewport in [size(value, 1.0), size(1.0, value)] {
            let err = layout(viewport, Vec::new()).expect_err("must reject");
            assert!(
                matches!(err, CircuitError::InvalidConsoleViewport { .. }),
                "{err:?}"
            );
        }
    }
}

#[test]
fn component_rect_must_be_finite() {
    for value in NON_FINITE {
        let components = [
            window(value, 0.0, 1.0, 1.0),
            window(0.0, value, 1.0, 1.0),
            window(0.0, 0.0, value, 1.0),
            window(0.0, 0.0, 1.0, value),
        ];
        for component in components {
            // 2 番目の部品で失敗し、添字が 1 になる
            let err = layout(size(16.0, 9.0), vec![window(0.0, 0.0, 1.0, 1.0), component])
                .expect_err("must reject");
            assert!(
                matches!(
                    err,
                    CircuitError::InvalidConsoleComponentRect { index: 1, .. }
                ),
                "{value}: {err:?}"
            );
        }
    }
}

/// x + 幅 が f64 の範囲を超えて ∞ になる部品は、ビューポートに収まらない。
#[test]
fn overflowing_sum_is_out_of_viewport() {
    let err = layout(
        size(f64::MAX, f64::MAX),
        vec![window(f64::MAX, 0.0, f64::MAX, 1.0)],
    )
    .expect_err("must reject");
    assert!(
        matches!(
            err,
            CircuitError::ConsoleComponentOutOfViewport { index: 0, .. }
        ),
        "{err:?}"
    );
}

/// -0.0 は「0 以上」を満たす。
#[test]
fn negative_zero_pos_is_accepted() {
    assert!(layout(size(1.0, 1.0), vec![window(-0.0, -0.0, 1.0, 1.0)]).is_ok());
}

/// 許容誤差は軸ごと。横長のビューポートでも、高さ方向に大きくはみ出す部品は受け付けない。
#[test]
fn tolerance_is_per_axis() {
    let err = layout(size(1e10, 1.0), vec![window(0.0, 0.0, 1.0, 2.0)]).expect_err("must reject");
    assert!(
        matches!(
            err,
            CircuitError::ConsoleComponentOutOfViewport { index: 0, .. }
        ),
        "{err:?}"
    );
}
