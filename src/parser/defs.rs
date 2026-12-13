//! サブ回路定義（`defs`）の解決: 参照の検証、依存順（トポロジカルソート）、循環の検出、構築。

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap};
use std::sync::Arc;

use crate::base::ParseError;
use crate::circuit::{
    Button, ButtonKind, CellLight, CircuitBuilder, ExpansionLimits, ModuleInstance, SubCircuitDef,
    Wire,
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
        return Err(ParseError::SubCircuitNotFound(module.def.clone()));
    }
    Ok(())
}

/// 定義をトポロジカルソート順に構築し、名前→定義のマップを返す。
/// 最初に失敗した定義で止まるので、上限を超えた規模の定義は構築されない。
pub(super) fn build_defs(
    def_jsons: &HashMap<String, DefJson>,
    limits: &ExpansionLimits,
) -> Result<HashMap<String, Arc<SubCircuitDef>>, ParseError> {
    if def_jsons.is_empty() {
        return Ok(HashMap::new());
    }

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
    // 依存グラフを構築: 各サブ回路がどのサブ回路に依存しているか（重複排除）
    let mut deps: HashMap<&str, Vec<&str>> = HashMap::with_capacity(subs.len());
    // 逆向きの辺: 依存先 → それに依存しているサブ回路
    let mut dependents: HashMap<&str, Vec<&str>> = HashMap::with_capacity(subs.len());
    // そのサブ回路がまだ未解決の依存先をいくつ持つか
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
        // node が構築された → node に依存しているサブ回路の in_degree を減らす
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
        // 処理されなかったノード = in_degree が 0 にならなかったノード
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
    let Some(&start) = remaining.iter().next() else {
        return Vec::new();
    };
    let mut path: Vec<&str> = Vec::new();
    let mut current = start;
    while !path.contains(&current) {
        path.push(current);
        let next = deps
            .get(current)
            .and_then(|list| list.iter().copied().filter(|d| remaining.contains(d)).min());
        match next {
            Some(n) => current = n,
            // 前提が崩れた場合（到達しないはず）は、たどれた経路をそのまま返す
            None => return path,
        }
    }
    let begin = path.iter().position(|&n| n == current).unwrap_or(0);
    let mut cycle = path[begin..].to_vec();
    cycle.push(current);
    cycle
}

/// サブ回路定義を構築する。検証は各型のコンストラクタが行う
/// （ネストしたモジュール → 本体 → 定義ポートの順。docs-ai/task/sub-circuit-flatten/02）。
fn build_def(
    name: &str,
    def_json: &DefJson,
    defs: &HashMap<String, Arc<SubCircuitDef>>,
    limits: &ExpansionLimits,
) -> Result<SubCircuitDef, ParseError> {
    let mut builder = CircuitBuilder::new();

    for wire in &def_json.wires {
        let wire = Wire::from(wire);
        builder.add_wire(wire.src, wire.dst, wire.kind);
    }

    let input = to_positions(&def_json.input);
    let output = to_positions(&def_json.output);
    for &pos in input.iter().chain(&output) {
        builder.add_cell(pos);
    }

    // UI コンポーネントの target は、ルートと同じく本体のセルに加える
    let mut buttons = Vec::new();
    let mut lights = Vec::new();
    for component in &def_json.components {
        let (kind, target) = match component {
            DefComponentJson::ToggleBtn { target, .. } => (Some(ButtonKind::Toggle), target),
            DefComponentJson::PulseBtn { target, .. } => (Some(ButtonKind::Pulse), target),
            DefComponentJson::PushBtn { target, .. } => (Some(ButtonKind::Push), target),
            DefComponentJson::CellLight { target, .. } => (None, target),
        };
        let target = to_pos(*target);
        builder.add_cell(target);
        match kind {
            Some(kind) => buttons.push(Button::new(kind, target)),
            None => lights.push(CellLight::new(target)),
        }
    }

    for module_json in &def_json.modules {
        builder.add_module(build_module(module_json, defs)?);
    }

    let body = builder.build_body()?;
    let def = SubCircuitDef::new(name.to_string(), body, input, output)?
        .with_components(buttons, lights)?;
    limits.check(&def.instantiated_size())?;
    Ok(def)
}

/// ModuleJson から ModuleInstance を構築する。
pub(super) fn build_module(
    module_json: &ModuleJson,
    defs: &HashMap<String, Arc<SubCircuitDef>>,
) -> Result<ModuleInstance, ParseError> {
    // 参照の妥当性は validate_module_refs で検証済み。ここは防御的チェック。
    let def = defs
        .get(&module_json.def)
        .ok_or_else(|| ParseError::SubCircuitNotFound(module_json.def.clone()))?;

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
