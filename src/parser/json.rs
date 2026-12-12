use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::base::{CircuitError, FormatError, ParseError};
use crate::circuit::{
    Circuit, CircuitBuilder, Generator, Input, Output, Pos, ResolvedModule, Tester, WireKind,
};
use crate::simulation::{Simulator, SimulatorSimple};

/// 回路 JSON 全体を表す入力モデル。
#[derive(Debug, Deserialize)]
pub struct CircuitJson {
    pub wires: Vec<WireJson>,
    #[serde(default)]
    pub input: Vec<InputJson>,
    #[serde(default)]
    pub output: Vec<OutputJson>,
    #[serde(default)]
    pub modules: Vec<ModuleJson>,
    #[serde(default)]
    pub subs: HashMap<String, SubCircuitJson>,
}

/// モジュールインスタンスの JSON モデル。
#[derive(Debug, Deserialize)]
pub struct ModuleJson {
    #[serde(rename = "type")]
    pub module_type: String,
    pub sub_circuit: Option<String>,
    pub input: Vec<[i32; 2]>,
    pub output: Vec<[i32; 2]>,
}

/// サブ回路定義の JSON モデル。
#[derive(Debug, Deserialize)]
pub struct SubCircuitJson {
    pub wires: Vec<WireJson>,
    pub sub_input: Vec<[i32; 2]>,
    pub sub_output: Vec<[i32; 2]>,
    #[serde(default)]
    pub modules: Vec<ModuleJson>,
}

/// ワイヤ入力を表す JSON モデル。
#[derive(Debug, Deserialize)]
pub struct WireJson {
    pub src: [i32; 2],
    pub dst: [i32; 2],
    pub kind: String,
}

/// Input コンポーネント入力を表す JSON モデル。
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InputJson {
    Generator {
        target: [i32; 2],
        pattern: String,
        #[serde(default, rename = "loop")]
        is_loop: bool,
    },
}

/// Output コンポーネント入力を表す JSON モデル。
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OutputJson {
    Tester {
        target: [i32; 2],
        expected: String,
        #[serde(default, rename = "loop")]
        is_loop: bool,
    },
}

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

    fn try_from(value: CircuitJson) -> Result<Self, Self::Error> {
        // 全モジュールの参照先を、トポロジカルソートより前に検証する
        validate_module_refs(&value.modules, &value.subs)?;

        // サブ回路をトポロジカルソート順に解決
        let resolved_subs = resolve_sub_circuits(&value.subs)?;

        let mut builder = CircuitBuilder::new();

        for wire in value.wires {
            let src = Pos::new(wire.src[0], wire.src[1]);
            let dst = Pos::new(wire.dst[0], wire.dst[1]);
            let kind = parse_wire_kind(&wire.kind)?;
            builder.add_wire(src, dst, kind);
        }

        for input in value.input {
            match input {
                InputJson::Generator {
                    target,
                    pattern,
                    is_loop,
                } => {
                    let target = Pos::new(target[0], target[1]);
                    let pattern = parse_pattern(&pattern)?;
                    builder.add_input(Input::Generator(Generator::new(target, pattern, is_loop)));
                }
            }
        }

        for output in value.output {
            match output {
                OutputJson::Tester {
                    target,
                    expected,
                    is_loop,
                } => {
                    let target = Pos::new(target[0], target[1]);
                    let expected = parse_expected_pattern(&expected)?;
                    builder.add_output(Output::Tester(Tester::new(target, expected, is_loop)));
                }
            }
        }

        // モジュールの解決
        for module_json in &value.modules {
            let resolved = resolve_module(module_json, &resolved_subs)?;
            builder.add_module(resolved);
        }

        builder.build().map_err(ParseError::from)
    }
}

/// ワイヤ種別文字列を WireKind に変換する。
pub fn parse_wire_kind(kind: &str) -> Result<WireKind, FormatError> {
    match kind {
        "positive" => Ok(WireKind::Positive),
        "negative" => Ok(WireKind::Negative),
        _ => Err(FormatError::InvalidWireKind(kind.to_string())),
    }
}

/// パターン文字列 (`"0"` / `"1"` の並び) を bool ベクタに変換する。
pub fn parse_pattern(pattern: &str) -> Result<Vec<bool>, FormatError> {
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
pub fn parse_expected_pattern(pattern: &str) -> Result<Vec<Option<bool>>, FormatError> {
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

/// 全モジュール（root と全 `subs.<name>`）の type / sub_circuit を検証する。
/// トポロジカルソートの前に呼び、未定義の参照が循環エラーとして報告されるのを防ぐ。
/// 決定的なエラーにするため、root → subs（名前の昇順）→ 各 modules の配列順に走査する。
fn validate_module_refs(
    root_modules: &[ModuleJson],
    subs: &HashMap<String, SubCircuitJson>,
) -> Result<(), ParseError> {
    for module in root_modules {
        check_module_ref(module, subs)?;
    }

    let mut names: Vec<&String> = subs.keys().collect();
    names.sort();
    for name in names {
        for module in &subs[name].modules {
            check_module_ref(module, subs).map_err(|e| ParseError::in_sub_circuit(name, e))?;
        }
    }
    Ok(())
}

/// 単一モジュールの type / sub_circuit を検証する。
fn check_module_ref(
    module: &ModuleJson,
    subs: &HashMap<String, SubCircuitJson>,
) -> Result<(), ParseError> {
    if module.module_type != "sub" {
        return Err(ParseError::UnknownModuleType(module.module_type.clone()));
    }
    let name = module
        .sub_circuit
        .as_deref()
        .ok_or(ParseError::MissingSubCircuitField)?;
    if !subs.contains_key(name) {
        return Err(ParseError::SubCircuitNotFound(name.to_string()));
    }
    Ok(())
}

/// 解決済みサブ回路の情報。
struct ResolvedSubCircuit {
    circuit: Circuit,
    sub_input: Vec<Pos>,
    sub_output: Vec<Pos>,
}

/// サブ回路定義をトポロジカルソート順に解決し、名前→ResolvedSubCircuit のマップを返す。
fn resolve_sub_circuits(
    subs: &HashMap<String, SubCircuitJson>,
) -> Result<HashMap<String, ResolvedSubCircuit>, ParseError> {
    if subs.is_empty() {
        return Ok(HashMap::new());
    }

    let order = topological_sort(subs)?;
    let mut resolved: HashMap<String, ResolvedSubCircuit> = HashMap::new();

    for name in &order {
        let sub_def = &subs[name];
        let sub_input: Vec<Pos> = sub_def
            .sub_input
            .iter()
            .map(|p| Pos::new(p[0], p[1]))
            .collect();
        let sub_output: Vec<Pos> = sub_def
            .sub_output
            .iter()
            .map(|p| Pos::new(p[0], p[1]))
            .collect();
        let circuit = build_sub_circuit(sub_def, &sub_input, &sub_output, &resolved)
            .map_err(|e| ParseError::in_sub_circuit(name, e))?;
        resolved.insert(
            name.clone(),
            ResolvedSubCircuit {
                circuit,
                sub_input,
                sub_output,
            },
        );
    }

    Ok(resolved)
}

/// サブ回路の依存グラフをトポロジカルソートする。循環依存を検出する。
fn topological_sort(subs: &HashMap<String, SubCircuitJson>) -> Result<Vec<String>, ParseError> {
    // 依存グラフを構築: 各サブ回路がどのサブ回路に依存しているか（重複排除）
    let mut deps: HashMap<&str, Vec<&str>> = HashMap::new();
    for (name, sub_def) in subs {
        let mut sub_deps = Vec::new();
        for module in &sub_def.modules {
            if module.module_type == "sub"
                && let Some(ref sub_name) = module.sub_circuit
                && !sub_deps.contains(&sub_name.as_str())
            {
                sub_deps.push(sub_name.as_str());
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

/// サブ回路定義から Circuit を構築する。
fn build_sub_circuit(
    sub_def: &SubCircuitJson,
    sub_input: &[Pos],
    sub_output: &[Pos],
    resolved_subs: &HashMap<String, ResolvedSubCircuit>,
) -> Result<Circuit, ParseError> {
    let mut cells = BTreeSet::new();
    let mut wires = Vec::new();

    for wire_json in &sub_def.wires {
        let src = Pos::new(wire_json.src[0], wire_json.src[1]);
        let dst = Pos::new(wire_json.dst[0], wire_json.dst[1]);
        let kind = parse_wire_kind(&wire_json.kind)?;
        cells.insert(src);
        cells.insert(dst);
        wires.push(crate::circuit::Wire::new(src, dst, kind));
    }

    // sub_input / sub_output のセルを追加
    for &pos in sub_input {
        cells.insert(pos);
    }
    for &pos in sub_output {
        cells.insert(pos);
    }

    // sub_input に入力ワイヤがないか検証
    let incoming_map: HashMap<Pos, Vec<usize>> = {
        let mut map: HashMap<Pos, Vec<usize>> = HashMap::new();
        for (idx, wire) in wires.iter().enumerate() {
            map.entry(wire.dst).or_default().push(idx);
        }
        map
    };
    for &pos in sub_input {
        if incoming_map.get(&pos).map(|v| !v.is_empty()).unwrap_or(false) {
            return Err(ParseError::Circuit(
                crate::base::CircuitError::SubInputHasIncomingWires(pos),
            ));
        }
    }

    // ポート列制約検証
    Circuit::validate_port_column(sub_input).map_err(ParseError::Circuit)?;
    Circuit::validate_port_column(sub_output).map_err(ParseError::Circuit)?;

    // sub_output の x > sub_input の x
    if !sub_input.is_empty() && !sub_output.is_empty() && sub_output[0].x <= sub_input[0].x {
        return Err(ParseError::Circuit(
            crate::base::CircuitError::SubOutputBeforeSubInput {
                in_x: sub_input[0].x,
                out_x: sub_output[0].x,
            },
        ));
    }

    // ネストされたモジュールの解決
    let mut modules = Vec::new();
    for module_json in &sub_def.modules {
        let resolved = resolve_module(module_json, resolved_subs)?;
        modules.push(resolved);
    }

    let circuit = Circuit::with_modules(cells, wires, Vec::new(), Vec::new(), modules)?;
    check_band(circuit.sorted_cells(), sub_input, sub_output)?;
    Ok(circuit)
}

/// 帯制約: 定義自身のポート以外のすべてのセル c が、辞書順で
/// 「すべての sub_input < c < すべての sub_output」を満たすことを検証する。
/// 違反したセルのうち辞書順で最小のものを返す。
///
/// Bug fix (spec-review 01): 階層エンジンの `evaluate_module` は親の入力値をサブ回路の
/// `cell_values` と `prev_cell_values` の両方に書く。そのため、sub_input から辞書順で
/// 手前のセルへ向かう逆方向（遅延）ワイヤが前 tick ではなく今 tick の値を読み、
/// インライン展開した回路と結果が変わっていた。
/// 帯制約で sub_input より手前（および sub_output より後ろ）にセルを置くこと自体を禁止し、
/// 定義のローカル座標での遅延判定と、展開後の処理順を一致させる。
/// 対象には、定義の中に置いたモジュールのポートセルも含む（含めないと、ネストした
/// モジュールの出力を sub_output より後ろに置けて、同じ食い違いが起こる）。
fn check_band(sorted_cells: &[Pos], sub_input: &[Pos], sub_output: &[Pos]) -> Result<(), ParseError> {
    // ポート列は y 昇順の列なので、最後の入力ポートが最大、最初の出力ポートが最小
    let lower = sub_input.last().copied();
    let upper = sub_output.first().copied();
    let ports: HashSet<Pos> = sub_input.iter().chain(sub_output).copied().collect();
    for &cell in sorted_cells {
        if ports.contains(&cell) {
            continue;
        }
        let before_input = lower.is_some_and(|lo| cell <= lo);
        let after_output = upper.is_some_and(|hi| cell >= hi);
        if before_input || after_output {
            return Err(ParseError::Circuit(CircuitError::SubCellOutsideBand(cell)));
        }
    }
    Ok(())
}

/// ModuleJson から ResolvedModule を構築する。
fn resolve_module(
    module_json: &ModuleJson,
    resolved_subs: &HashMap<String, ResolvedSubCircuit>,
) -> Result<ResolvedModule, ParseError> {
    // 参照の妥当性は validate_module_refs で検証済み。ここは防御的チェック。
    if module_json.module_type != "sub" {
        return Err(ParseError::UnknownModuleType(module_json.module_type.clone()));
    }

    let sub_name = module_json
        .sub_circuit
        .as_ref()
        .ok_or(ParseError::MissingSubCircuitField)?;

    let resolved_sub = resolved_subs
        .get(sub_name)
        .ok_or_else(|| ParseError::SubCircuitNotFound(sub_name.clone()))?;

    let input: Vec<Pos> = module_json
        .input
        .iter()
        .map(|p| Pos::new(p[0], p[1]))
        .collect();
    let output: Vec<Pos> = module_json
        .output
        .iter()
        .map(|p| Pos::new(p[0], p[1]))
        .collect();

    // カウント検証
    if input.len() != resolved_sub.sub_input.len() {
        return Err(ParseError::Circuit(
            crate::base::CircuitError::SubInputCountMismatch {
                expected: resolved_sub.sub_input.len(),
                actual: input.len(),
            },
        ));
    }
    if output.len() != resolved_sub.sub_output.len() {
        return Err(ParseError::Circuit(
            crate::base::CircuitError::SubOutputCountMismatch {
                expected: resolved_sub.sub_output.len(),
                actual: output.len(),
            },
        ));
    }

    // Bug fix: 以前はポート配列が空の定義もインスタンス化でき、出力が空のモジュールは
    // 評価のトリガー（最初の出力セル）がないため、黙って一度も評価されなかった。
    // フラット展開では、内部セルを差し込む位置（最初の出力セルの直前）が決まらない。
    // また入力が空だと、定義の入力ポートとネストしたモジュールの出力の重なりを
    // 帯制約で防げない（docs-ai/task/sub-circuit-flatten/03「セルの同一視」）。
    // ポート配列が空のモジュールのインスタンス化をエラーにする（spec-review 07 の決定）。
    if input.is_empty() || output.is_empty() {
        return Err(ParseError::Circuit(CircuitError::ModulePortEmpty));
    }

    Ok(ResolvedModule::new(
        resolved_sub.circuit.clone(),
        input,
        output,
        resolved_sub.sub_input.clone(),
        resolved_sub.sub_output.clone(),
    ))
}

/// 文字列 JSON から回路を読み込む。
pub fn parse_circuit_json(input: &str) -> Result<Circuit, ParseError> {
    let parsed = serde_json::from_str::<CircuitJson>(input)?;
    Circuit::try_from(parsed)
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
