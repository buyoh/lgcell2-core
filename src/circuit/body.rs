use std::collections::{BTreeSet, HashMap, HashSet};

use crate::base::CircuitError;
use crate::circuit::{ExpandedSize, ModuleInstance, PATH_SEPARATOR, Pos, SubCircuitDef, Wire};

/// セル・ワイヤ・モジュールからなる回路の構造。ルート回路と定義が共通で持つ。構築後は不変。
///
/// 構築時に、ワイヤ（self-loop・端点の存在・重複）とモジュールのポートセル
/// （出力への入力ワイヤ・出力の重複）の制約を検証し、展開サイズを計算する。
/// 展開サイズの上限の判定はしない（`SubCircuitDef` とルートの `Circuit` が行う）。
#[derive(Debug, Clone)]
pub struct CircuitBody {
    /// 全セルの座標。(x, y) の辞書順（処理順）でソート済みで、重複はない。モジュールのポートセルを含む。
    cells: Vec<Pos>,
    wires: Vec<Wire>,
    modules: Vec<ModuleInstance>,
    /// dst でグループ化したワイヤインデックス（事前計算）。
    incoming: HashMap<Pos, Vec<usize>>,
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

        let mut names: HashSet<&str> = HashSet::new();
        for module in &modules {
            let Some(name) = module.name() else { continue };
            if !names.insert(name) {
                return Err(CircuitError::DuplicateModuleName {
                    name: name.to_string(),
                    def: module.def().name().to_string(),
                    pos: module.anchor(),
                });
            }
        }

        // UI コンポーネントは（インスタンスパス, ローカル座標）で指すので、それを（中に）持つ定義の
        // モジュールには名前が必須。has_ui_components は中のモジュールの定義から伝わるので、
        // 祖先のモジュールにも名前が必須になる
        for module in &modules {
            if module.name().is_none() && module.def().has_ui_components() {
                return Err(CircuitError::UnnamedInstanceWithUiComponent {
                    def: module.def().name().to_string(),
                    pos: module.anchor(),
                });
            }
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
        let cells = cells.into_iter().collect();

        Ok(Self {
            cells,
            wires,
            modules,
            incoming,
            expanded,
        })
    }

    /// 全セルの座標を、処理順（座標の辞書順）で返す。
    pub fn cells(&self) -> &[Pos] {
        &self.cells
    }

    /// 指定座標のセルがあるかを返す（二分探索）。
    pub fn contains_cell(&self, pos: Pos) -> bool {
        self.cells.binary_search(&pos).is_ok()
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

    /// 名前でモジュールを探す。
    pub fn module_by_name(&self, name: &str) -> Option<&ModuleInstance> {
        self.modules.iter().find(|m| m.name() == Some(name))
    }

    /// インスタンスパス（モジュール名を `/` でつないだもの。空ならこの本体）が指す本体を返す。
    /// 名前のないモジュールはパスで指せない。
    pub fn resolve_path(&self, path: &str) -> Option<&CircuitBody> {
        if path.is_empty() {
            return Some(self);
        }
        let mut body = self;
        for name in path.split(PATH_SEPARATOR) {
            body = body.module_by_name(name)?.def().body();
        }
        Some(body)
    }

    /// 空でないインスタンスパスが指すインスタンスの定義を返す。空のパス・名前のないモジュールは `None`。
    /// パスの解釈は `resolve_path` と同じ（区切りで分けた各要素を順にたどる。空の要素はどのモジュールも指さない）。
    ///
    /// `rsplit_once` で最後の要素だけを分けて `resolve_path` に渡す書き方にしない。`"/a"` が `("", "a")` になり、
    /// `resolve_path("")` がルートを返すため、`resolve_path` やシミュレータが拒否するパスを受け付けてしまう。
    pub fn resolve_def(&self, path: &str) -> Option<&SubCircuitDef> {
        if path.is_empty() {
            return None;
        }
        let mut body = self;
        let mut def = None;
        for name in path.split(PATH_SEPARATOR) {
            let d = body.module_by_name(name)?.def();
            body = d.body();
            def = Some(d.as_ref());
        }
        def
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
