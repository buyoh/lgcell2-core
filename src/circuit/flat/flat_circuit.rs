use crate::circuit::flat::{CellAddr, InstanceId, InstanceInfo};
use crate::circuit::{PATH_SEPARATOR, Pos};

/// 展開済みの回路。展開セルを処理順に並べ、入力ワイヤを CSR で持つ。構築後は不変。
///
/// 展開セルは、サブ回路のモジュールを名前空間付きで親に埋め込んだあとのセルである。
/// 定義ポートのセルは親側のポートセルと同一視され、最も外側のアドレス（正規アドレス）で表す。
/// 意味の定義は docs/spec/sub-circuit.md の「シミュレーション動作」を参照。
#[derive(Debug, Clone)]
pub struct FlatCircuit {
    /// 展開セル（処理順）→ 正規アドレス。
    pub(super) addrs: Vec<CellAddr>,
    /// 展開セルの種類。
    pub(super) kinds: Vec<FlatCellKind>,
    /// CSR: 展開セル i の入力ワイヤは incoming[incoming_start[i]..incoming_start[i + 1]]。
    pub(super) incoming_start: Vec<u32>,
    pub(super) incoming: Vec<FlatWire>,
    /// インスタンス表（InstanceId の値が添字）。
    pub(super) instances: Vec<InstanceInfo>,
    /// インスタンスのローカル座標 → 展開セル。インスタンスごとのブロックを連結したもので、
    /// ブロックはその本体の `cells()` の順。定義ポートのセルは、同一視した親側の展開セル。
    /// 外部 API（set_cell・tester・generator・インスタンスのセルの読み取り）用で、ホットパスでは使わない。
    pub(super) local_index: Vec<u32>,
    /// インスタンス（`InstanceId::index()`）→ `local_index` のブロックの先頭。
    pub(super) local_base: Vec<u32>,
    /// ルートのセルの座標（`Circuit::cells()` の順）。ルートのブロックの二分探索に使う。
    pub(super) root_positions: Vec<Pos>,
    /// インスタンス → (モジュール名, 子インスタンス) の名前順の列。名前のあるモジュールだけ。
    pub(super) children: Vec<Vec<(Box<str>, InstanceId)>>,
}

/// 展開後のワイヤ（dst は CSR の位置で表す）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlatWire {
    /// 入力元の展開セル。
    pub src: u32,
    /// 反転して伝搬するなら true。
    pub negative: bool,
    /// ワイヤを含む定義のローカル座標で dst < src なら true（前 tick の値を読む）。
    pub delayed: bool,
}

impl FlatWire {
    /// ワイヤ極性を適用した伝搬値を返す。
    pub fn propagate(&self, src_value: bool) -> bool {
        src_value != self.negative
    }
}

/// 展開セルの値の決め方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlatCellKind {
    /// 入力ワイヤがあり、`Alias` でない。OR 合成で計算する。
    Computed,
    /// 外部駆動セル（入力コンポーネント（generator・ボタン）の target）。tick の開始時に書き込まれた値のまま。
    External,
    /// 入力ワイヤがなく、外部駆動でもない。前 tick の値を保持する。
    Held,
    /// 入力ワイヤがすべて即時の正ワイヤで、入力元がすべて同じ等価グループに属する。
    /// OR 合成の結果は入力元の値そのものなので、最初の入力ワイヤの入力元の値を写す。
    /// 等価グループは `merge::merge_equivalent_cells` を参照。
    Alias,
}

impl FlatCircuit {
    /// 展開セル数。
    pub fn len(&self) -> usize {
        self.addrs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.addrs.is_empty()
    }

    /// 展開セル（処理順の添字）の正規アドレス。
    pub fn addr(&self, index: usize) -> CellAddr {
        self.addrs[index]
    }

    /// 全展開セルの正規アドレス（処理順）。
    pub fn addrs(&self) -> &[CellAddr] {
        &self.addrs
    }

    /// 展開セルの種類。
    pub fn kind(&self, index: usize) -> FlatCellKind {
        self.kinds[index]
    }

    /// 展開セルへの入力ワイヤ。
    pub fn incoming(&self, index: usize) -> &[FlatWire] {
        let start = self.incoming_start[index] as usize;
        let end = self.incoming_start[index + 1] as usize;
        &self.incoming[start..end]
    }

    /// 展開後のワイヤ数。
    pub fn wire_count(&self) -> usize {
        self.incoming.len()
    }

    /// インスタンス表（`InstanceId::index()` が添字。先頭は ROOT）。
    pub fn instances(&self) -> &[InstanceInfo] {
        &self.instances
    }

    /// ルートのセル（`Circuit::cells()` の順）に対応する展開セル。
    pub fn root_cells(&self) -> &[u32] {
        let base = self.local_base[InstanceId::ROOT.index()] as usize;
        &self.local_index[base..base + self.root_positions.len()]
    }

    /// ルートのセルの座標から展開セルを引く。
    pub fn root_index(&self, pos: Pos) -> Option<usize> {
        self.index_of(CellAddr::new(InstanceId::ROOT, pos))
    }

    /// アドレス（インスタンスと、その定義のローカル座標）から展開セルを引く。
    /// 定義ポートのセルは、正規アドレスでない子のローカル座標でも引ける。
    /// 本体のセルの列（ソート済み）の二分探索と、配列の参照 1 回で引く。
    pub fn index_of(&self, addr: CellAddr) -> Option<usize> {
        let info = self.instances.get(addr.instance.index())?;
        let cells = match &info.def {
            Some(def) => def.body().cells(),
            None => &self.root_positions,
        };
        let i = cells.binary_search(&addr.pos).ok()?;
        let base = self.local_base[addr.instance.index()] as usize;
        Some(self.local_index[base + i] as usize)
    }

    /// インスタンスのパス（モジュール名を `/` でつないだもの。ROOT は空文字列）を返す。
    /// 自身か祖先に名前のないモジュールがあれば（パスで指せないので）None。
    pub fn path_of(&self, instance: InstanceId) -> Option<String> {
        let mut names: Vec<&str> = Vec::new();
        let mut current = &self.instances[instance.index()];
        while let Some(parent) = current.parent {
            names.push(current.name.as_deref()?);
            current = &self.instances[parent.index()];
        }
        names.reverse();
        Some(names.join(PATH_SEPARATOR.encode_utf8(&mut [0; 4])))
    }

    /// インスタンスパス（モジュール名を `/` でつないだもの。空ならルート）からインスタンスを引く。
    /// 名前のないモジュールはパスで指せない。
    pub fn instance_by_path(&self, path: &str) -> Option<InstanceId> {
        let mut current = InstanceId::ROOT;
        if path.is_empty() {
            return Some(current);
        }
        for name in path.split(PATH_SEPARATOR) {
            let list = &self.children[current.index()];
            let i = list.binary_search_by(|(n, _)| n.as_ref().cmp(name)).ok()?;
            current = list[i].1;
        }
        Some(current)
    }
}
