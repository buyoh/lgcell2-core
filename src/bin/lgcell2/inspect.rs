//! `--inspect`: 回路の診断（遅延ワイヤと未知のフィールドの一覧）。

use std::collections::BTreeMap;

use lgcell2_core::base::ParseError;
use lgcell2_core::circuit::{Circuit, ModuleInstance, Wire, WireKind};
use lgcell2_core::parser::schema::{CircuitJson, WireJson};
use lgcell2_core::parser::unknown_fields::UnknownField;
use serde::Serialize;

/// 診断の出力 JSON のルート。
#[derive(Debug, Serialize)]
pub struct Inspection<'a> {
    delayed_wires: Vec<DelayedWire<'a>>,
    /// 調べられなければ None。
    unknown_fields: Option<Vec<UnknownFieldJson<'a>>>,
}

/// 遅延ワイヤ 1 つ。
#[derive(Debug, Serialize)]
struct DelayedWire<'a> {
    /// ワイヤのある定義の名前。None ならルート。
    def: Option<&'a str>,
    src: [i32; 2],
    dst: [i32; 2],
    kind: &'static str,
    /// 回路 JSON の `expect_delayed`。書かれていなければ None。
    declared: Option<bool>,
}

/// 未知のフィールド 1 つ。
#[derive(Debug, Serialize)]
struct UnknownFieldJson<'a> {
    path: &'a str,
}

/// 回路 JSON を解析して、`inspect` に渡す DTO と回路を返す。`parse_circuit_json` と同じ検証を行う。
pub fn parse(input: &str) -> Result<(CircuitJson, Circuit), ParseError> {
    let json: CircuitJson = serde_json::from_str(input)?;
    let circuit = Circuit::try_from(json.clone())?;
    Ok((json, circuit))
}

/// 回路を診断する。`json` は `circuit` を作った回路 JSON。`unknown_fields` は調べられなければ None。
pub fn inspect<'a>(
    json: &'a CircuitJson,
    circuit: &'a Circuit,
    unknown_fields: Option<&'a [UnknownField]>,
) -> Inspection<'a> {
    Inspection {
        delayed_wires: collect_delayed_wires(circuit, json),
        unknown_fields: unknown_fields.map(|fields| {
            fields
                .iter()
                .map(|field| UnknownFieldJson { path: &field.path })
                .collect()
        }),
    }
}

/// 遅延ワイヤを、ルート → 使われている定義（名前の順に 1 回ずつ）の順に集める。各本体の中は `wires` の順。
fn collect_delayed_wires<'a>(circuit: &'a Circuit, json: &'a CircuitJson) -> Vec<DelayedWire<'a>> {
    let mut defs = BTreeMap::new();
    collect_used_defs(circuit.modules(), &mut defs);

    let root = delayed_in_body(None, circuit.wires(), &json.wires);
    let in_defs = defs
        .into_iter()
        .flat_map(|(name, wires)| delayed_in_body(Some(name), wires, &json.defs[name].wires));
    root.chain(in_defs).collect()
}

/// モジュールから（ネストを含めて）参照される定義の、名前とワイヤを集める。
fn collect_used_defs<'a>(modules: &'a [ModuleInstance], defs: &mut BTreeMap<&'a str, &'a [Wire]>) {
    for module in modules {
        let def = module.def();
        // 同じ定義の中は 1 回だけたどる
        if defs.insert(def.name(), def.body().wires()).is_none() {
            collect_used_defs(def.body().modules(), defs);
        }
    }
}

/// 1 つの本体の遅延ワイヤ。ドメインの `Wire` は `expect_delayed` を持たないので、JSON の同じ添字のワイヤから引く
/// （本体は `wires` の順を保つ）。
fn delayed_in_body<'a>(
    def: Option<&'a str>,
    wires: &'a [Wire],
    json: &'a [WireJson],
) -> impl Iterator<Item = DelayedWire<'a>> {
    wires
        .iter()
        .zip(json)
        .filter(|(wire, _)| wire.is_delayed())
        .map(move |(wire, json)| DelayedWire {
            def,
            src: [wire.src.x, wire.src.y],
            dst: [wire.dst.x, wire.dst.y],
            kind: match wire.kind {
                WireKind::Positive => "positive",
                WireKind::Negative => "negative",
            },
            declared: json.expect_delayed,
        })
}
