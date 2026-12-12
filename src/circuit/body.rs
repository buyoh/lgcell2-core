use std::collections::{BTreeSet, HashMap, HashSet};

use crate::base::CircuitError;
use crate::circuit::{ExpandedSize, ModuleInstance, Pos, Wire};

/// セル・ワイヤ・モジュールからなる回路の構造。ルート回路と定義が共通で持つ。構築後は不変。
///
/// 構築時に、ワイヤ（self-loop・端点の存在・重複）とモジュールのポートセル
/// （出力への入力ワイヤ・出力の重複）の制約を検証し、展開サイズを計算する。
/// 展開サイズの上限の判定はしない（`SubCircuitDef` とルートの `Circuit` が行う）。
#[derive(Debug, Clone)]
pub struct CircuitBody {
    /// 全セルの座標。BTreeSet により (x, y) 順でソート済み。モジュールのポートセルを含む。
    cells: BTreeSet<Pos>,
    /// ソート済みセル座標リスト（事前計算）。
    sorted_cells: Vec<Pos>,
    /// 全ワイヤ。
    wires: Vec<Wire>,
    /// 全モジュール。
    modules: Vec<ModuleInstance>,
    /// dst でグループ化したワイヤインデックス（事前計算）。
    incoming: HashMap<Pos, Vec<usize>>,
    /// 展開後の規模。
    expanded: ExpandedSize,
}

impl CircuitBody {
    /// 本体を構築する。モジュールのポートセルは `cells` に加えてからワイヤを検証する
    /// （ワイヤの端点として参照される可能性があるため）。
    pub fn new(
        mut cells: BTreeSet<Pos>,
        wires: Vec<Wire>,
        modules: Vec<ModuleInstance>,
    ) -> Result<Self, CircuitError> {
        for module in &modules {
            cells.extend(module.input().as_slice());
            cells.extend(module.output().as_slice());
        }

        let mut seen_pairs: HashSet<(Pos, Pos)> = HashSet::new();
        for wire in &wires {
            if wire.src == wire.dst {
                return Err(CircuitError::SelfLoop {
                    src: wire.src,
                    dst: wire.dst,
                });
            }
            if !cells.contains(&wire.src) {
                return Err(CircuitError::WireSrcNotFound(wire.src));
            }
            if !cells.contains(&wire.dst) {
                return Err(CircuitError::WireDstNotFound(wire.dst));
            }
            if !seen_pairs.insert((wire.src, wire.dst)) {
                return Err(CircuitError::DuplicateWire {
                    src: wire.src,
                    dst: wire.dst,
                });
            }
        }

        let mut incoming: HashMap<Pos, Vec<usize>> = HashMap::new();
        for (idx, wire) in wires.iter().enumerate() {
            incoming.entry(wire.dst).or_default().push(idx);
        }

        let mut all_module_outputs: HashSet<Pos> = HashSet::new();
        for module in &modules {
            for &pos in module.output().as_slice() {
                if incoming.contains_key(&pos) {
                    return Err(CircuitError::ModuleOutputHasIncomingWires(pos));
                }
                if !all_module_outputs.insert(pos) {
                    return Err(CircuitError::DuplicateModuleOutput(pos));
                }
            }
        }

        let expanded = expanded_size(cells.len(), wires.len(), &modules);
        let sorted_cells = cells.iter().copied().collect();

        Ok(Self {
            cells,
            sorted_cells,
            wires,
            modules,
            incoming,
            expanded,
        })
    }

    /// 全セルの座標一覧を返す。
    pub fn cells(&self) -> &BTreeSet<Pos> {
        &self.cells
    }

    /// 伝搬順にソート済みのセル一覧を返す。
    pub fn sorted_cells(&self) -> &[Pos] {
        &self.sorted_cells
    }

    /// 全ワイヤを返す。
    pub fn wires(&self) -> &[Wire] {
        &self.wires
    }

    /// 全モジュールを返す。
    pub fn modules(&self) -> &[ModuleInstance] {
        &self.modules
    }

    /// 指定セルに入るワイヤインデックス一覧を返す。
    pub fn incoming_indices(&self, dst: Pos) -> &[usize] {
        self.incoming.get(&dst).map(Vec::as_slice).unwrap_or(&[])
    }

    /// 展開後の規模を返す。
    pub fn expanded(&self) -> &ExpandedSize {
        &self.expanded
    }
}

/// 本体の展開サイズを、各モジュールの定義の構築済みの値から計算する（DAG 上のメモ化 DP）。
fn expanded_size(cell_count: usize, wire_count: usize, modules: &[ModuleInstance]) -> ExpandedSize {
    let mut size = ExpandedSize {
        cells: cell_count as u64,
        wires: wire_count as u64,
        instances: 0,
        depth: 0,
    };
    for module in modules {
        let def = module.def();
        let child = def.body().expanded();
        // 定義ポートは親のモジュールポートと同一視され、展開セルを増やさない
        size.cells = size.cells.saturating_add(def.inner_cells());
        size.wires = size.wires.saturating_add(child.wires);
        size.instances = size
            .instances
            .saturating_add(1)
            .saturating_add(child.instances);
        size.depth = size.depth.max(child.depth.saturating_add(1));
    }
    size
}
