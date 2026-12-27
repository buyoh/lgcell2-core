//! 回路 JSON のコンソールの配列を `ConsoleLayout` の配列に変換する。

use crate::base::{CircuitError, Rect};
use crate::circuit::console::check_console_names;
use crate::circuit::{
    ConsoleCellRef, ConsoleComponent, ConsoleComponentKind, ConsoleLayout, ConsoleName,
    ConsoleRect, ConsoleSize,
};
use crate::parser::convert::to_pos;
use crate::parser::schema::{ConsoleComponentJson, ConsoleJson};

/// 回路 JSON のコンソールの配列を変換する。全コンソールの名前（空でない）→ 名前の一意性 →
/// 各コンソールの幾何の順に検証する（参照は検証しない）。
///
/// 名前を幾何より先にまとめて検証するのは、幾何・参照のエラーに入れるコンソール名が必ず一意になるようにするため
/// （コンソールごとに名前 → 幾何の順だと、`["a", "a"]` の 2 つ目の幾何のエラーがどちらの `"a"` か分からない）。
pub(super) fn consoles_from_json(
    json: Vec<ConsoleJson>,
) -> Result<Vec<ConsoleLayout>, CircuitError> {
    let names = json
        .iter()
        .map(|console| ConsoleName::new(console.name.clone()))
        .collect::<Result<Vec<_>, _>>()?;
    check_console_names(&names)?;
    json.into_iter()
        .zip(names)
        .map(|(console, name)| console_from_json(name, console))
        .collect()
}

/// コンソール 1 つを変換する（幾何を検証する）。name は検証済みの名前。
fn console_from_json(name: ConsoleName, json: ConsoleJson) -> Result<ConsoleLayout, CircuitError> {
    let components = json.components.into_iter().map(component).collect();
    ConsoleLayout::new(name, json.title, size(json.viewport), components)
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
            light,
        } => (
            pos,
            size,
            label,
            ConsoleComponentKind::Button {
                button: cell_ref(instance, target),
                light: light.map(|light| cell_ref(light.instance, light.target)),
            },
        ),
        ConsoleComponentJson::Light {
            pos,
            size,
            label,
            target,
            instance,
            shape,
        } => (
            pos,
            size,
            label,
            ConsoleComponentKind::Light {
                light: cell_ref(instance, target),
                shape: shape.map(Into::into).unwrap_or_default(),
            },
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
