//! サブ回路定義（`defs`）の解決: 参照の検証、依存順（トポロジカルソート）、循環の検出、構築。

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap};
use std::sync::Arc;

use crate::base::ParseError;
use crate::circuit::module::module_anchor;
use crate::circuit::{
    Button, ButtonKind, CellColor3Light, CellLight, CircuitBuilder, Clock, DefComponents,
    ExpansionLimits, ModuleInstance, RandomInput, SubCircuitDef, Wire,
};
use crate::parser::convert::{to_pos, to_positions};
use crate::parser::schema::{DefComponentJson, DefJson, ModuleJson};

/// 全モジュール（root と全 `defs.<name>`）の参照先の定義が存在することを検証する。
/// トポロジカルソートの前に呼び、未定義の参照が循環エラーとして報告されるのを防ぐ。
/// 決定的なエラーにするため、root → defs（名前の昇順）→ 各 modules の配列順に走査する。
pub(super) fn validate_module_refs(
    root_modules: &[ModuleJson],
    defs: &HashMap<String, DefJson>,
) -> Result<(), ParseError> {
    for module in root_modules {
        check_module_ref(module, defs)?;
    }

    let mut names: Vec<&String> = defs.keys().collect();
    names.sort();
    for name in names {
        for module in &defs[name].modules {
            check_module_ref(module, defs).map_err(|e| ParseError::in_sub_circuit(name, e))?;
        }
    }
    Ok(())
}

/// 単一モジュールの参照先の定義が存在することを検証する。
fn check_module_ref(
    module: &ModuleJson,
    defs: &HashMap<String, DefJson>,
) -> Result<(), ParseError> {
    if !defs.contains_key(&module.def) {
        return Err(ParseError::SubCircuitNotFound {
            name: module.def.clone(),
            pos: module_anchor(&to_positions(&module.input), &to_positions(&module.output)),
        });
    }
    Ok(())
}

/// 定義をトポロジカルソート順に構築し、名前→定義のマップを返す。
/// 最初に失敗した定義で止まるので、上限を超えた規模の定義は構築されない。
pub(super) fn build_defs(
    def_jsons: &HashMap<String, DefJson>,
    limits: &ExpansionLimits,
) -> Result<HashMap<String, Arc<SubCircuitDef>>, ParseError> {
    let order = topological_sort(def_jsons)?;
    let mut defs: HashMap<String, Arc<SubCircuitDef>> = HashMap::new();

    for name in &order {
        let def = build_def(name, &def_jsons[name], &defs, limits)
            .map_err(|e| ParseError::in_sub_circuit(name, e))?;
        defs.insert(name.clone(), Arc::new(def));
    }

    Ok(defs)
}

/// 定義の依存グラフをトポロジカルソートする。循環依存を検出する。
///
/// 依存されていない定義のうち名前が最小のものから順に取り出す（Kahn のアルゴリズム）。
/// エラー報告の順序を `validate_module_refs` の名前の昇順と揃えるため。
///
/// Bug fix (code-review-2026-12-12/13): 以前は定義を 1 つ取り出すたびに全定義の依存リストを
/// 走査し、キューも毎回ソートし直していたため O(V²·log V) だった（独立した定義を 64,000 個
/// 並べると 6.6 秒）。逆向きの隣接リスト（依存先 → 依存元）と最小ヒープを使い、
/// O((V + E) log V) にする。取り出す順序（名前が最小のもの）は以前と同じ。
fn topological_sort(subs: &HashMap<String, DefJson>) -> Result<Vec<String>, ParseError> {
    // 各サブ回路の依存先（重複排除）
    let mut deps: HashMap<&str, Vec<&str>> = HashMap::with_capacity(subs.len());
    // 逆向きの辺: 依存先 → それに依存しているサブ回路
    let mut dependents: HashMap<&str, Vec<&str>> = HashMap::with_capacity(subs.len());
    // 未解決の依存先の数
    let mut in_degree: HashMap<&str, usize> = HashMap::with_capacity(subs.len());
    for (name, sub_def) in subs {
        let name = name.as_str();
        let unique: BTreeSet<&str> = sub_def.modules.iter().map(|m| m.def.as_str()).collect();
        for &dep in &unique {
            dependents.entry(dep).or_default().push(name);
        }
        in_degree.insert(name, unique.len());
        deps.insert(name, unique.into_iter().collect());
    }

    let mut queue: BinaryHeap<Reverse<&str>> = in_degree
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(&name, _)| Reverse(name))
        .collect();
    let mut result = Vec::with_capacity(subs.len());

    while let Some(Reverse(node)) = queue.pop() {
        result.push(node.to_string());
        for &name in dependents.get(node).map(Vec::as_slice).unwrap_or_default() {
            let deg = in_degree
                .get_mut(name)
                .expect("dependent must be a defined sub-circuit");
            *deg -= 1;
            if *deg == 0 {
                queue.push(Reverse(name));
            }
        }
    }

    if result.len() != subs.len() {
        let remaining: BTreeSet<&str> = in_degree
            .iter()
            .filter(|(_, deg)| **deg > 0)
            .map(|(&name, _)| name)
            .collect();
        let cycle = find_cycle(&remaining, &deps);
        return Err(ParseError::CircularDependency(cycle.join(" -> ")));
    }

    Ok(result)
}

/// トポロジカルソートで処理されなかったノード集合から、循環を 1 つ取り出す。
///
/// 参照先の存在は `validate_module_refs` で保証済みなので、残ったノードはどれも
/// 残ったノードへの依存を 1 つ以上持つ。名前が最小のノードから、依存先のうち
/// 名前が最小のノードをたどり、再訪したところで循環を切り出す。
/// 戻り値は `[a, b, a]` のように始点を末尾に繰り返した経路。
fn find_cycle<'a>(
    remaining: &BTreeSet<&'a str>,
    deps: &HashMap<&'a str, Vec<&'a str>>,
) -> Vec<&'a str> {
    let mut current = *remaining
        .first()
        .expect("cycle detection requires unresolved definitions");
    let mut path: Vec<&str> = Vec::new();
    while !path.contains(&current) {
        path.push(current);
        current = deps[current]
            .iter()
            .copied()
            .filter(|d| remaining.contains(d))
            .min()
            .expect("unresolved definition must depend on another unresolved definition");
    }
    let begin = path
        .iter()
        .position(|&n| n == current)
        .expect("loop exits when current is on the path");
    let mut cycle = path[begin..].to_vec();
    cycle.push(current);
    cycle
}

/// サブ回路定義を構築する。検証は各型のコンストラクタが行う
/// （ネストしたモジュール → 本体 → 定義ポートの順）。
fn build_def(
    name: &str,
    def_json: &DefJson,
    defs: &HashMap<String, Arc<SubCircuitDef>>,
    limits: &ExpansionLimits,
) -> Result<SubCircuitDef, ParseError> {
    let mut builder = CircuitBuilder::new();

    for wire in &def_json.wires {
        let wire = Wire::try_from(wire)?;
        builder.add_wire(wire.src, wire.dst, wire.kind);
    }

    let input = to_positions(&def_json.input);
    let output = to_positions(&def_json.output);
    for &pos in input.iter().chain(&output) {
        builder.add_cell(pos);
    }

    // UI コンポーネントの target（cell_color3_light は 3 端子。右下は除く）は、ルートと同じく本体のセルに加える
    let mut components = DefComponents::default();
    for component in &def_json.components {
        match component {
            DefComponentJson::ToggleBtn { target, .. } => {
                components
                    .buttons
                    .push(Button::new(ButtonKind::Toggle, to_pos(*target)));
            }
            DefComponentJson::PulseBtn { target, .. } => {
                components
                    .buttons
                    .push(Button::new(ButtonKind::Pulse, to_pos(*target)));
            }
            DefComponentJson::PushBtn { target, .. } => {
                components
                    .buttons
                    .push(Button::new(ButtonKind::Push, to_pos(*target)));
            }
            DefComponentJson::RandIn { target, .. } => {
                components
                    .random_inputs
                    .push(RandomInput::new(to_pos(*target)));
            }
            DefComponentJson::Clock {
                target, interval, ..
            } => {
                components
                    .clocks
                    .push(Clock::new(to_pos(*target), (*interval).into()));
            }
            DefComponentJson::CellLight { target, .. } => {
                components.lights.push(CellLight::new(to_pos(*target)));
            }
            DefComponentJson::CellColor3Light { target, .. } => {
                components
                    .color_lights
                    .push(CellColor3Light::new(to_pos(*target))?);
            }
        }
    }
    for cell in components.cells() {
        builder.add_cell(cell);
    }

    for module_json in &def_json.modules {
        builder.add_module(build_module(module_json, defs)?);
    }

    let body = builder.build_body()?;
    let def =
        SubCircuitDef::new(name.to_string(), body, input, output)?.with_components(components)?;
    limits.check(&def.instantiated_size())?;
    Ok(def)
}

/// ModuleJson から ModuleInstance を構築する。
pub(super) fn build_module(
    module_json: &ModuleJson,
    defs: &HashMap<String, Arc<SubCircuitDef>>,
) -> Result<ModuleInstance, ParseError> {
    let def = defs
        .get(&module_json.def)
        .expect("module refs are validated and defs are built in dependency order");

    let module = ModuleInstance::new(
        Arc::clone(def),
        to_positions(&module_json.input),
        to_positions(&module_json.output),
    )?;
    match &module_json.name {
        Some(name) => Ok(module.with_name(name.clone())?),
        None => Ok(module),
    }
}
