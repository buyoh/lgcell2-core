use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use serde::Serialize;

use crate::base::{FormatError, ParseError};
use crate::parser::schema::{CircuitJson, ComponentJson, DefJson, ModuleJson, WireJson, WireKindJson};
use crate::circuit::{
    Circuit, CircuitBuilder, ExpansionLimits, Generator, Input, ModuleInstance, Output, Pos,
    SubCircuitDef, Tester, Wire, WireKind,
};
use crate::simulation::{Simulator, SimulatorSimple};

/// シミュレーション出力 JSON のルート。
#[derive(Debug, Serialize)]
pub struct SimulationOutputJson {
    pub ticks: Vec<TickStateJson>,
}

/// 単一 tick のセル状態。
#[derive(Debug, Serialize)]
pub struct TickStateJson {
    pub tick: u64,
    pub cells: BTreeMap<String, u8>,
}

impl TryFrom<CircuitJson> for Circuit {
    type Error = ParseError;

    /// 展開サイズの上限は `ExpansionLimits::DEFAULT` を使う。
    fn try_from(value: CircuitJson) -> Result<Self, Self::Error> {
        circuit_from_json(value, &ExpansionLimits::DEFAULT)
    }
}

/// 回路 JSON モデルから回路を構築する。展開サイズは `limits`（と `ExpansionLimits::DEFAULT`）で判定する。
///
/// `limits` は `ExpansionLimits::lowered` で作った、DEFAULT 以下の上限を想定する。
/// 定義はそれぞれ構築直後に、ルートは構築後に判定する。
pub fn circuit_from_json(value: CircuitJson, limits: &ExpansionLimits) -> Result<Circuit, ParseError> {
    // 全モジュールの参照先を、トポロジカルソートより前に検証する
    validate_module_refs(&value.modules, &value.defs)?;

    // 定義をトポロジカルソート順に構築
    let defs = build_defs(&value.defs, limits)?;

    let mut builder = CircuitBuilder::new();

    for wire in &value.wires {
        let wire = Wire::from(wire);
        builder.add_wire(wire.src, wire.dst, wire.kind);
    }

    for component in value.components {
        match component {
            ComponentJson::Generator {
                target,
                pattern,
                is_loop,
            } => {
                let target = to_pos(target);
                let pattern = parse_pattern(&pattern)?;
                builder.add_input(Input::Generator(Generator::new(target, pattern, is_loop)?));
            }
            ComponentJson::Tester {
                target,
                expected,
                is_loop,
            } => {
                let target = to_pos(target);
                let expected = parse_expected_pattern(&expected)?;
                builder.add_output(Output::Tester(Tester::new(target, expected, is_loop)?));
            }
        }
    }

    for module_json in &value.modules {
        builder.add_module(build_module(module_json, &defs)?);
    }

    let circuit = builder.build()?;
    limits.check(circuit.body().expanded())?;
    Ok(circuit)
}

impl From<WireKindJson> for WireKind {
    fn from(kind: WireKindJson) -> Self {
        match kind {
            WireKindJson::Positive => WireKind::Positive,
            WireKindJson::Negative => WireKind::Negative,
        }
    }
}

/// ワイヤの JSON モデルを Wire に変換する（ルートと定義で共通）。
impl From<&WireJson> for Wire {
    fn from(wire: &WireJson) -> Self {
        Wire::new(to_pos(wire.src), to_pos(wire.dst), wire.kind.into())
    }
}

fn to_pos(p: [i32; 2]) -> Pos {
    Pos::new(p[0], p[1])
}

fn to_positions(ports: &[[i32; 2]]) -> Vec<Pos> {
    ports.iter().copied().map(to_pos).collect()
}

/// パターン文字列 (`"0"` / `"1"` の並び) を bool ベクタに変換する。
pub(crate) fn parse_pattern(pattern: &str) -> Result<Vec<bool>, FormatError> {
    pattern
        .chars()
        .map(|c| match c {
            '1' => Ok(true),
            '0' => Ok(false),
            _ => Err(FormatError::InvalidPatternChar(c)),
        })
        .collect()
}

/// 期待値パターン文字列 (`"0"` / `"1"` / `"x"`) を Option<bool> ベクタに変換する。
pub(crate) fn parse_expected_pattern(pattern: &str) -> Result<Vec<Option<bool>>, FormatError> {
    pattern
        .chars()
        .map(|c| match c {
            '1' => Ok(Some(true)),
            '0' => Ok(Some(false)),
            'x' => Ok(None),
            _ => Err(FormatError::InvalidExpectedPatternChar(c)),
        })
        .collect()
}

/// 全モジュール（root と全 `defs.<name>`）の参照先の定義が存在することを検証する。
/// トポロジカルソートの前に呼び、未定義の参照が循環エラーとして報告されるのを防ぐ。
/// 決定的なエラーにするため、root → defs（名前の昇順）→ 各 modules の配列順に走査する。
fn validate_module_refs(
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
fn check_module_ref(module: &ModuleJson, defs: &HashMap<String, DefJson>) -> Result<(), ParseError> {
    if !defs.contains_key(&module.def) {
        return Err(ParseError::SubCircuitNotFound(module.def.clone()));
    }
    Ok(())
}

/// 定義をトポロジカルソート順に構築し、名前→定義のマップを返す。
/// 最初に失敗した定義で止まるので、上限を超えた規模の定義は構築されない。
fn build_defs(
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
fn topological_sort(subs: &HashMap<String, DefJson>) -> Result<Vec<String>, ParseError> {
    // 依存グラフを構築: 各サブ回路がどのサブ回路に依存しているか（重複排除）
    let mut deps: HashMap<&str, Vec<&str>> = HashMap::new();
    for (name, sub_def) in subs {
        let mut sub_deps = Vec::new();
        for module in &sub_def.modules {
            if !sub_deps.contains(&module.def.as_str()) {
                sub_deps.push(module.def.as_str());
            }
        }
        deps.insert(name.as_str(), sub_deps);
    }

    // Kahn のアルゴリズム
    // in_degree: そのサブ回路がまだ未解決の依存先をいくつ持つか
    let mut in_degree: HashMap<&str, usize> = HashMap::new();
    for name in subs.keys() {
        in_degree.entry(name.as_str()).or_insert(0);
    }
    for (&name, dep_list) in &deps {
        // name は dep_list 内の各サブ回路に依存している
        // → name の in_degree を依存先の数だけ増やす
        *in_degree.entry(name).or_insert(0) += dep_list.len();
    }

    let mut queue: Vec<&str> = in_degree
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(&name, _)| name)
        .collect();
    // 名前の降順に並べて pop で最小を取り出す（エラー報告順を validate_module_refs の昇順と揃える）
    queue.sort_by(|a, b| b.cmp(a));
    let mut result = Vec::new();

    while let Some(node) = queue.pop() {
        result.push(node.to_string());
        // node が構築された → node に依存しているサブ回路の in_degree を減らす
        for (&name, dep_list) in &deps {
            if dep_list.contains(&node)
                && let Some(deg) = in_degree.get_mut(name)
            {
                *deg -= 1;
                if *deg == 0 {
                    queue.push(name);
                    queue.sort_by(|a, b| b.cmp(a));
                }
            }
        }
    }

    if result.len() != subs.len() {
        let remaining: BTreeSet<&str> = subs
            .keys()
            .map(String::as_str)
            .filter(|name| !result.iter().any(|r| r == name))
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
fn find_cycle<'a>(remaining: &BTreeSet<&'a str>, deps: &HashMap<&'a str, Vec<&'a str>>) -> Vec<&'a str> {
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

    for module_json in &def_json.modules {
        builder.add_module(build_module(module_json, defs)?);
    }

    let body = builder.build_body()?;
    let def = SubCircuitDef::new(name.to_string(), body, input, output)?;
    limits.check(&def.instantiated_size())?;
    Ok(def)
}

/// ModuleJson から ModuleInstance を構築する。
fn build_module(
    module_json: &ModuleJson,
    defs: &HashMap<String, Arc<SubCircuitDef>>,
) -> Result<ModuleInstance, ParseError> {
    // 参照の妥当性は validate_module_refs で検証済み。ここは防御的チェック。
    let def = defs
        .get(&module_json.def)
        .ok_or_else(|| ParseError::SubCircuitNotFound(module_json.def.clone()))?;

    Ok(ModuleInstance::new(
        Arc::clone(def),
        to_positions(&module_json.input),
        to_positions(&module_json.output),
    )?)
}

/// 文字列 JSON から回路を読み込む。展開サイズの上限は `ExpansionLimits::DEFAULT`。
pub fn parse_circuit_json(input: &str) -> Result<Circuit, ParseError> {
    parse_circuit_json_with_limits(input, &ExpansionLimits::DEFAULT)
}

/// 文字列 JSON から回路を読み込む。展開サイズは `limits` で判定する（[`circuit_from_json`]）。
pub fn parse_circuit_json_with_limits(
    input: &str,
    limits: &ExpansionLimits,
) -> Result<Circuit, ParseError> {
    let parsed = serde_json::from_str::<CircuitJson>(input)?;
    circuit_from_json(parsed, limits)
}

/// 回路を指定 tick だけ実行した結果を JSON モデルとして返す。
pub fn simulate_to_output_json(circuit: Circuit, ticks: u64) -> SimulationOutputJson {
    let mut simulator = SimulatorSimple::new(circuit);
    let snapshots = simulator.run_with_snapshots(ticks);
    let mut results = Vec::with_capacity(snapshots.len());

    for snapshot in snapshots {
        let mut cells = BTreeMap::new();
        for (&pos, &value) in &snapshot.cells {
            cells.insert(pos_to_json_key(pos), u8::from(value));
        }

        results.push(TickStateJson {
            // run_with_snapshots のスナップショットは tick 完了後のものなので必ず Some
            tick: snapshot
                .tick
                .expect("snapshot taken after tick completion must have a tick number"),
            cells,
        });
    }

    SimulationOutputJson { ticks: results }
}

/// Pos を JSON キー形式 (`"x,y"`) に変換する。
fn pos_to_json_key(pos: Pos) -> String {
    format!("{},{}", pos.x, pos.y)
}

/// シミュレーション結果 JSON を文字列に変換する。
pub fn output_json_to_string(output: &SimulationOutputJson) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(output)
}

#[cfg(test)]
#[path = "json_tests.rs"]
mod json_tests;
