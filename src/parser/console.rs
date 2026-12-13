//! 回路 JSON のコンソールを `ConsoleLayout` に変換する。

use crate::base::{CircuitError, Rect};
use crate::circuit::{
    ConsoleCellRef, ConsoleComponent, ConsoleComponentKind, ConsoleLayout, ConsoleRect, ConsoleSize,
};
use crate::parser::convert::to_pos;
use crate::parser::schema::{ConsoleComponentJson, ConsoleJson};

/// 回路 JSON のコンソールを `ConsoleLayout` に変換する（幾何を検証する。回路への参照は検証しない）。
pub(super) fn console_from_json(json: ConsoleJson) -> Result<ConsoleLayout, CircuitError> {
    let components = json.components.into_iter().map(component).collect();
    ConsoleLayout::new(size(json.viewport), components)
}

fn size([width, height]: [f64; 2]) -> ConsoleSize {
    ConsoleSize { width, height }
}

fn rect([x, y]: [f64; 2], wh: [f64; 2]) -> ConsoleRect {
    ConsoleRect {
        x,
        y,
        size: size(wh),
    }
}

fn cell_ref(instance: Option<String>, target: [i32; 2]) -> ConsoleCellRef {
    ConsoleCellRef {
        instance: instance.unwrap_or_default(),
        target: to_pos(target),
    }
}

fn component(json: ConsoleComponentJson) -> ConsoleComponent {
    let (pos, wh, label, kind) = match json {
        ConsoleComponentJson::Button {
            pos,
            size,
            label,
            target,
            instance,
        } => (
            pos,
            size,
            label,
            ConsoleComponentKind::Button(cell_ref(instance, target)),
        ),
        ConsoleComponentJson::Light {
            pos,
            size,
            label,
            target,
            instance,
        } => (
            pos,
            size,
            label,
            ConsoleComponentKind::Light(cell_ref(instance, target)),
        ),
        ConsoleComponentJson::Window {
            pos,
            size,
            label,
            region,
            ..
        } => (
            pos,
            size,
            label,
            ConsoleComponentKind::Window(Rect::new(to_pos(region.min), to_pos(region.max))),
        ),
    };
    ConsoleComponent {
        rect: rect(pos, wh),
        label,
        kind,
    }
}
