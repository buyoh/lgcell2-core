use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use crate::circuit::flat::{
    CellAddr, FlatCellKind, FlatCircuit, FlatWire, InstanceId, InstanceInfo,
};
use crate::circuit::{Circuit, CircuitBody, InputComponent, PortColumn, Pos, WireKind};

/// 回路を展開し、`FlatCircuit` を構築する。
///
/// 処理順・セルの同一視・遅延の決め方は docs/spec/sub-circuit.md の「シミュレーション動作」
/// （設計は docs-ai/task/sub-circuit-flatten/03・04）に従う。
///
/// 1. パス 1: インスタンス木を深さ優先でたどり、展開セルを処理順に並べる
/// 2. パス 2: もう一度同じ順でたどり、ワイヤを展開セルの添字で表して CSR に詰める
/// 3. パス 3: 展開セルの種類と、ルートのセルとの対応を作る
pub fn flatten(circuit: &Circuit) -> FlatCircuit {
    let mut triggers = TriggerCache::default();

    // パス 1: 処理順と同一視
    let mut order = OrderBuilder {
        addrs: Vec::new(),
        instances: vec![InstanceInfo {
            parent: None,
            module_index: 0,
            def: None,
        }],
        triggers: &mut triggers,
    };
    order.visit(InstanceId::ROOT, circuit.body(), &PortAlias::root());
    let OrderBuilder {
        addrs, instances, ..
    } = order;

    // 構築時だけ使う逆引き（FlatCircuit には残さない）
    let index: HashMap<CellAddr, u32> = addrs
        .iter()
        .enumerate()
        .map(|(i, &addr)| (addr, to_u32(i)))
        .collect();

    // パス 2: ワイヤ。1 回目で dst ごとの件数を数え、2 回目で CSR に詰める
    let cell_count = addrs.len();
    let mut counts = vec![0u32; cell_count];
    WireWalker {
        index: &index,
        triggers: &mut triggers,
        next_instance: 1,
    }
    .walk(
        InstanceId::ROOT,
        circuit.body(),
        &PortAlias::root(),
        &mut |dst, _| {
            counts[dst as usize] += 1;
        },
    );

    let mut incoming_start = Vec::with_capacity(cell_count + 1);
    let mut total = 0u32;
    incoming_start.push(0);
    for &count in &counts {
        total += count;
        incoming_start.push(total);
    }

    let placeholder = FlatWire {
        src: 0,
        negative: false,
        delayed: false,
    };
    let mut incoming = vec![placeholder; total as usize];
    let mut cursor: Vec<u32> = incoming_start[..cell_count].to_vec();
    WireWalker {
        index: &index,
        triggers: &mut triggers,
        next_instance: 1,
    }
    .walk(
        InstanceId::ROOT,
        circuit.body(),
        &PortAlias::root(),
        &mut |dst, wire| {
            let slot = &mut cursor[dst as usize];
            incoming[*slot as usize] = wire;
            *slot += 1;
        },
    );

    // パス 3: 種類とルートの対応
    let mut kinds: Vec<FlatCellKind> = counts
        .iter()
        .map(|&count| {
            if count > 0 {
                FlatCellKind::Computed
            } else {
                FlatCellKind::Held
            }
        })
        .collect();
    for input in circuit.inputs() {
        let i = index[&CellAddr::new(InstanceId::ROOT, input.target())];
        kinds[i as usize] = FlatCellKind::External;
    }

    let root_cells: Vec<u32> = circuit
        .sorted_cells()
        .iter()
        .map(|&p| index[&CellAddr::new(InstanceId::ROOT, p)])
        .collect();
    let root_index: HashMap<Pos, u32> = circuit
        .sorted_cells()
        .iter()
        .copied()
        .zip(root_cells.iter().copied())
        .collect();

    let flat = FlatCircuit {
        addrs,
        kinds,
        incoming_start,
        incoming,
        instances,
        root_cells,
        root_index,
    };
    debug_assert_invariants(&flat);
    debug_assert_eq!(
        flat.len() as u64,
        circuit.body().expanded().cells,
        "expanded cell count must match ExpandedSize"
    );
    flat
}

/// 展開の不変条件を debug ビルドで確認する。
///
/// 即時ワイヤの src が dst より先に処理されることは、帯制約・ポート列制約・
/// `module-port-empty` から導かれる（docs-ai/task/sub-circuit-flatten/03 の整合性の表）。
fn debug_assert_invariants(flat: &FlatCircuit) {
    if !cfg!(debug_assertions) {
        return;
    }
    for dst in 0..flat.len() {
        for wire in flat.incoming(dst) {
            debug_assert!(
                wire.delayed || (wire.src as usize) < dst,
                "immediate wire must go forward in processing order: {:?} -> {:?}",
                flat.addr(wire.src as usize),
                flat.addr(dst)
            );
        }
        if flat.kind(dst) == FlatCellKind::External {
            debug_assert!(
                flat.incoming(dst).is_empty(),
                "external cell must not have incoming wires: {:?}",
                flat.addr(dst)
            );
        }
    }
}

fn to_u32(value: usize) -> u32 {
    u32::try_from(value).expect("expanded circuit size exceeds u32 range")
}

/// 本体ごとの「最初の出力ポート → モジュールの添字」を、最初の出力ポートの辞書順に並べたもの。
/// 本体の `sorted_cells()` と同時に先頭からたどり、モジュールを差し込む位置を決める。
type Triggers = Rc<[(Pos, usize)]>;

/// 本体のアドレスをキーに `Triggers` をメモ化する。本体は定義ごとに 1 つなので、表も定義ごとに 1 つになる。
#[derive(Default)]
struct TriggerCache {
    map: HashMap<*const CircuitBody, Triggers>,
}

impl TriggerCache {
    fn get(&mut self, body: &CircuitBody) -> Triggers {
        self.map
            .entry(body as *const CircuitBody)
            .or_insert_with(|| {
                // 出力ポートが空のモジュールは ModuleInstance::new が拒否するので、必ず位置が決まる
                let mut list: Vec<(Pos, usize)> = body
                    .modules()
                    .iter()
                    .enumerate()
                    .filter_map(|(i, m)| m.output().first().map(|p| (p, i)))
                    .collect();
                list.sort();
                list.into()
            })
            .clone()
    }
}

/// 定義ポートの座標 → 親側の値（パス 1 では正規アドレス、パス 2 では展開セルの添字）。
/// ポートは列なので、座標から添字を算術で O(1) に求める（`PortColumn::index_of`）。
/// 再帰の各段のスタック上にだけ持ち、記録しない。
struct PortAlias<'a, T> {
    input: Option<&'a PortColumn>,
    input_values: Vec<T>,
    output: Option<&'a PortColumn>,
    output_values: Vec<T>,
}

impl<'a, T: Copy> PortAlias<'a, T> {
    /// ルート回路用（ポートなし）。
    fn root() -> Self {
        Self {
            input: None,
            input_values: Vec::new(),
            output: None,
            output_values: Vec::new(),
        }
    }

    fn lookup(&self, p: Pos) -> Option<T> {
        let find = |ports: Option<&PortColumn>, values: &[T]| {
            ports.and_then(|c| c.index_of(p)).map(|i| values[i])
        };
        find(self.input, &self.input_values).or_else(|| find(self.output, &self.output_values))
    }
}

/// パス 1: 展開セルを処理順に並べ、インスタンス表を作る。
struct OrderBuilder<'t> {
    addrs: Vec<CellAddr>,
    instances: Vec<InstanceInfo>,
    triggers: &'t mut TriggerCache,
}

impl OrderBuilder<'_> {
    fn visit(&mut self, inst: InstanceId, body: &CircuitBody, alias: &PortAlias<CellAddr>) {
        let triggers = self.triggers.get(body);
        let mut next = 0;
        for &p in body.sorted_cells() {
            // p がモジュールの最初の出力ポートなら、そのモジュールの内部セルを直前に差し込む
            while next < triggers.len() && triggers[next].0 == p {
                let module_index = triggers[next].1;
                let module = &body.modules()[module_index];
                let child = InstanceId::new(to_u32(self.instances.len()));
                let def = module.def();
                self.instances.push(InstanceInfo {
                    parent: Some(inst),
                    module_index: to_u32(module_index),
                    def: Some(Arc::clone(def)),
                });
                let canon = |q: &Pos| alias.lookup(*q).unwrap_or(CellAddr::new(inst, *q));
                let child_alias = PortAlias {
                    input: Some(def.input()),
                    input_values: module.input().as_slice().iter().map(canon).collect(),
                    output: Some(def.output()),
                    output_values: module.output().as_slice().iter().map(canon).collect(),
                };
                self.visit(child, def.body(), &child_alias);
                next += 1;
            }
            // 定義ポートは親側のセルと同一視され、親の処理順の位置で処理される
            if alias.lookup(p).is_none() {
                self.addrs.push(CellAddr::new(inst, p));
            }
        }
    }
}

/// パス 2: パス 1 と同じ順でインスタンス木をたどり、ワイヤを展開セルの添字で表す。
struct WireWalker<'a, 't> {
    index: &'a HashMap<CellAddr, u32>,
    triggers: &'t mut TriggerCache,
    /// 次に訪れる子インスタンスの ID（パス 1 と同じ行きがけ順）。
    next_instance: u32,
}

impl WireWalker<'_, '_> {
    fn walk(
        &mut self,
        inst: InstanceId,
        body: &CircuitBody,
        alias: &PortAlias<u32>,
        emit: &mut impl FnMut(u32, FlatWire),
    ) {
        let index = self.index;
        let idx = |p: Pos| {
            alias
                .lookup(p)
                .unwrap_or_else(|| index[&CellAddr::new(inst, p)])
        };
        for wire in body.wires() {
            emit(
                idx(wire.dst),
                FlatWire {
                    src: idx(wire.src),
                    negative: wire.kind == WireKind::Negative,
                    // 遅延はワイヤを含む本体のローカル座標で決める
                    delayed: wire.dst < wire.src,
                },
            );
        }
        let triggers = self.triggers.get(body);
        for &(_, module_index) in triggers.iter() {
            let module = &body.modules()[module_index];
            let child = InstanceId::new(self.next_instance);
            self.next_instance += 1;
            let def = module.def();
            let child_alias = PortAlias {
                input: Some(def.input()),
                input_values: module.input().as_slice().iter().map(|&q| idx(q)).collect(),
                output: Some(def.output()),
                output_values: module.output().as_slice().iter().map(|&q| idx(q)).collect(),
            };
            self.walk(child, def.body(), &child_alias, emit);
        }
    }
}

#[cfg(test)]
#[path = "flatten_tests.rs"]
mod flatten_tests;
