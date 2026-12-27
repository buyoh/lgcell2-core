//! コンソールの参照（ボタン・ライト・インスタンス）の検証と、参照先の種類の解決。

use std::collections::HashMap;

use crate::base::{CircuitError, InstanceReferrer};
use crate::circuit::console::{ConsoleCellRef, ConsoleComponentKind, ConsoleLayout, ConsoleName};
use crate::circuit::{ButtonKind, Circuit, Input, Output, OutputKind, Pos, SubCircuitDef};

/// 各コンソールの参照を、コンソールの配列の順・部品の配列の順に検証する。
///
/// - button: （instance, target）が回路のボタン（toggle / pulse / push）を指す。`light` があれば、
///   light と同じく回路のライトを指す
/// - light: （instance, target）が回路の cell_light か cell_color3_light（左上）を指す（tester は数えない）
/// - window: 検証しない（領域にセルがなくてよい）
///
/// instance が空でなければインスタンスを指すこと（`InstanceNotFound`）。
pub fn check_console_refs(
    circuit: &Circuit,
    consoles: &[ConsoleLayout],
) -> Result<(), CircuitError> {
    // インスタンスの表はコンソールの間で使い回す
    let mut lookup = UiComponentLookup::new(circuit);
    for console in consoles {
        for (index, component) in console.components().iter().enumerate() {
            match &component.kind {
                ConsoleComponentKind::Button { button, light } => {
                    lookup.button_kind(console.name(), index, button)?;
                    if let Some(light) = light {
                        lookup.light_kind(console.name(), index, LightReferrer::Button, light)?;
                    }
                }
                ConsoleComponentKind::Light { light, .. } => {
                    lookup.light_kind(console.name(), index, LightReferrer::Light, light)?;
                }
                ConsoleComponentKind::Window(_) => {}
            }
        }
    }
    Ok(())
}

/// 回路の UI コンポーネント（ボタン・ライト）を（インスタンスパス, 座標）で引く。
/// 参照の検証（`check_console_refs`）と WASM の `getConsoles`（種類の解決）で共有し、パスの解釈をそろえる。
///
/// コンソール部品・UI コンポーネントの数はどちらも信頼できない JSON から来るので、
/// 線形探索の積にならないよう、本体ごとの表を作って引く。
pub struct UiComponentLookup<'a> {
    circuit: &'a Circuit,
    /// ルートの UI コンポーネント。構築時に作る。
    root: UiTargets,
    /// インスタンスパスごとの、定義の UI コンポーネント。初めて引いたときに作る（パスは `resolve_def` で解決）。
    /// キーを所有するのは、参照（コンソール）の借用を回路の借用と結びつけないため。
    instances: HashMap<String, UiTargets>,
}

/// ライトを参照するコンソール部品の種類。参照先は同じ規則で決まり、エラーの種類だけが違う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightReferrer {
    /// light 部品。
    Light,
    /// button 部品の `light`。
    Button,
}

/// 1 つの本体（ルートまたは定義）の UI コンポーネントの target → 種類。
struct UiTargets {
    buttons: HashMap<Pos, ButtonKind>,
    /// cell_light は target、cell_color3_light は左上（R 端子）。占有マスが重ならないので座標は一意。
    lights: HashMap<Pos, OutputKind>,
}

impl UiTargets {
    fn of_root(circuit: &Circuit) -> Self {
        let buttons = circuit
            .inputs()
            .iter()
            .filter_map(|input| match input {
                Input::Button(button) => Some((button.target(), button.kind())),
                Input::Generator(_) | Input::Random(_) | Input::Clock(_) => None,
            })
            .collect();
        let lights = circuit
            .outputs()
            .iter()
            .filter_map(|output| match output {
                Output::CellLight(light) => Some((light.target(), OutputKind::CellLight)),
                Output::CellColor3Light(light) => {
                    Some((light.origin(), OutputKind::CellColor3Light))
                }
                Output::Tester(_) => None,
            })
            .collect();
        Self { buttons, lights }
    }

    fn of_def(def: &SubCircuitDef) -> Self {
        let buttons = def
            .buttons()
            .iter()
            .map(|button| (button.target(), button.kind()))
            .collect();
        let lights = def
            .lights()
            .iter()
            .map(|light| (light.target(), OutputKind::CellLight))
            .chain(
                def.color_lights()
                    .iter()
                    .map(|light| (light.origin(), OutputKind::CellColor3Light)),
            )
            .collect();
        Self { buttons, lights }
    }
}

impl<'a> UiComponentLookup<'a> {
    pub fn new(circuit: &'a Circuit) -> Self {
        Self {
            circuit,
            root: UiTargets::of_root(circuit),
            instances: HashMap::new(),
        }
    }

    /// 指すボタンの種類。パスが解決できなければ `InstanceNotFound`、ボタンでなければ `ConsoleTargetNotButton`
    /// （console はコンソール名、index はそのコンソールの部品の添字。エラーに入れる）。
    pub fn button_kind(
        &mut self,
        console: &ConsoleName,
        index: usize,
        target: &ConsoleCellRef,
    ) -> Result<ButtonKind, CircuitError> {
        let referrer = || InstanceReferrer::ConsoleButton {
            console: console.as_str().to_string(),
            index,
        };
        self.targets(&target.instance, referrer)?
            .buttons
            .get(&target.target)
            .copied()
            .ok_or_else(|| CircuitError::ConsoleTargetNotButton {
                console: console.as_str().to_string(),
                index,
                instance: target.instance.clone(),
                pos: target.target,
            })
    }

    /// 指すライトの種類（`CellLight` / `CellColor3Light`）。パスが解決できなければ `InstanceNotFound`、
    /// ライトでなければ `ConsoleTargetNotLight`（button の `light` なら `ConsoleButtonLightNotLight`）。
    pub fn light_kind(
        &mut self,
        console: &ConsoleName,
        index: usize,
        from: LightReferrer,
        target: &ConsoleCellRef,
    ) -> Result<OutputKind, CircuitError> {
        let referrer = || {
            let console = console.as_str().to_string();
            match from {
                LightReferrer::Light => InstanceReferrer::ConsoleLight { console, index },
                LightReferrer::Button => InstanceReferrer::ConsoleButtonLight { console, index },
            }
        };
        self.targets(&target.instance, referrer)?
            .lights
            .get(&target.target)
            .copied()
            .ok_or_else(|| {
                let console = console.as_str().to_string();
                let instance = target.instance.clone();
                let pos = target.target;
                match from {
                    LightReferrer::Light => CircuitError::ConsoleTargetNotLight {
                        console,
                        index,
                        instance,
                        pos,
                    },
                    LightReferrer::Button => CircuitError::ConsoleButtonLightNotLight {
                        console,
                        index,
                        instance,
                        pos,
                    },
                }
            })
    }

    /// インスタンスパスの本体の表。空ならルート。referrer はパスを参照した部品（`InstanceNotFound` に入れる。
    /// 成功する呼び出しのたびにコンソール名を複製しないよう、エラーのときだけ作る）。
    fn targets(
        &mut self,
        instance: &str,
        referrer: impl FnOnce() -> InstanceReferrer,
    ) -> Result<&UiTargets, CircuitError> {
        if instance.is_empty() {
            return Ok(&self.root);
        }
        if !self.instances.contains_key(instance) {
            let def = self.circuit.body().resolve_def(instance).ok_or_else(|| {
                CircuitError::InstanceNotFound {
                    instance: instance.to_string(),
                    referrer: referrer(),
                }
            })?;
            self.instances
                .insert(instance.to_string(), UiTargets::of_def(def));
        }
        Ok(&self.instances[instance])
    }
}
