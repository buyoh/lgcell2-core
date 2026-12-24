"""論理式から回路 JSON を組み立てる、サンプル用の小さな配置ツール。

LGCELL の規則は 2 つだけ使う。
  - セルの値は「入力ワイヤの OR」。負ワイヤは反転して入る。→ 1 セル = リテラルの OR
  - dst < src（座標の辞書順）のワイヤは 1 tick 遅れる。→ 右端の列に置いたセル = レジスタ

配置の方針（Body の中の x 座標）:

    x = 0      1 .. n            n+1 (, n+2)          それより右
    入力ポート  組合せ回路          状態（レジスタ）       状態の「今 tick の値」を読む表示など
               （段数 = x）

組合せ回路が状態を読むワイヤは右から左なので 1 tick 遅れ、必ず前 tick の値になる。
この前提（即時 / 遅延）はワイヤごとに記録し、to_json() で実際の座標と照合する。
"""

import json


class Cell:
    """グリッドのセル。x は finish/commit_state まで未定のことがある。"""

    def __init__(self, x, y, state=False):
        self.x, self.y, self.state = x, y, state

    @property
    def pos(self):
        return (self.x, self.y)


class Lit:
    """リテラル（セルの値、またはその反転）。"""

    def __init__(self, cell, neg=False):
        self.cell, self.neg = cell, neg

    def __invert__(self):
        return Lit(self.cell, not self.neg)


class Body:
    """回路の本体。ルートと定義（Def）で共通。"""

    def __init__(self):
        self.wires = []  # (src Cell, dst Cell, neg, delayed)
        self.modules = []  # (名前, 定義, 入力 Cell 列, 出力 Cell 列)
        self.components = []  # (種類, Cell, 追加のフィールド)
        self.next_y = {}  # 列 x → 次に空いている y
        self.max_x = 0
        self.pending = []  # commit_state まで x が未定の状態 (Cell 列, 列の番号 0 / 1)
        self.gates = {}  # 同じ論理式のセルを共有する
        self.zero_cell = None

    # --- 配置 ---
    def column(self, x, height, y=None):
        """列 x に height 個のセルを縦に並べて返す。x が文字列なら、位置が未定の状態の列。"""
        if y is None:
            y = self.next_y.get(x, 0)
        self.next_y[x] = max(self.next_y.get(x, 0), y + height)
        if isinstance(x, str):
            return [Cell(None, y + i, state=True) for i in range(height)]
        self.max_x = max(self.max_x, x)
        return [Cell(x, y + i) for i in range(height)]

    def connect(self, dst, lits):
        for lit in lits:
            self.wires.append((lit.cell, dst, lit.neg, lit.cell.state))

    @staticmethod
    def level(lits):
        """lits を即時に読めるもっとも左の列。状態は前 tick の値を読むので段数に数えない。"""
        return 1 + max((l.cell.x for l in lits if not l.cell.state), default=0)

    # --- 論理式 ---
    def or_(self, *lits):
        key = frozenset((l.cell, l.neg) for l in lits)
        if key not in self.gates:
            uniq = [Lit(c, n) for c, n in sorted(key, key=lambda k: (k[0].y, k[0].x or 0, k[1]))]
            assert len({l.cell for l in uniq}) == len(uniq), "x | ~x は 1 セルで書けない"
            (cell,) = self.column(self.level(uniq), 1)
            self.connect(cell, uniq)
            self.gates[key] = Lit(cell)
        return self.gates[key]

    def and_(self, *lits):
        return ~self.or_(*(~l for l in lits))

    def xor(self, a, b):
        return self.and_(self.or_(a, b), self.or_(~a, ~b))

    def zero(self):
        """常に 0 のセル（入力ワイヤがなく、初期値を保持する）。~zero() は常に 1。"""
        if self.zero_cell is None:
            (self.zero_cell,) = self.column(1, 1)
        return Lit(self.zero_cell)

    # --- モジュール ---
    def use(self, d, inputs, name=None, at=None, out=None, state=False):
        """定義 d を置き、出力のリテラル列を返す。

        inputs の要素は None（未接続 = 0）/ Lit / Lit の列（OR）。at=(x, y) で入力列の位置を固定する。
        state=True なら出力を状態として扱い、commit_state() で右端に置く。
        out に Cell 列を渡すと、それを出力ポートにする（定義の出力ポートとの同一視に使う）。
        """
        rows = [[] if i is None else [i] if isinstance(i, Lit) else list(i) for i in inputs]
        assert len(rows) == len(d.inputs), (d.name, len(rows), len(d.inputs))
        if state:
            ins, outs = self.column("reg_in", len(rows)), self.column("reg_out", len(d.outputs))
            self.pending += [(ins, 0), (outs, 1)]
        else:
            x = at[0] if at else self.level([l for r in rows for l in r])
            y = at[1] if at else max(self.next_y.get(x, 0), self.next_y.get(x + 1, 0))
            ins = self.column(x, len(rows), y)
            outs = out or self.column(x + 1, len(d.outputs), y)
        for cell, lits in zip(ins, rows):
            self.connect(cell, lits)
        self.modules.append((name, d, ins, outs))
        return [Lit(c) for c in outs]

    # --- 状態 ---
    def state(self):
        """1 bit の状態。next_state() で次の値を与える。"""
        (cell,) = self.column("reg_out", 1)
        self.pending.append(([cell], 1))
        return Lit(cell)

    def next_state(self, q, *lits):
        self.connect(q.cell, lits)

    def commit_state(self):
        """状態の列の x を決める。以降に作るセルは状態の「今 tick の値」を即時に読む。"""
        base = self.max_x + 1
        for cells, offset in self.pending:
            for cell in cells:
                cell.x, cell.state = base + offset, False
        self.pending = []
        self.max_x = base + 1
        self.gates = {}  # 前 tick の値を読む式と混ざらないように捨てる

    def component(self, kind, lit, **extra):
        self.components.append((kind, lit.cell, extra))

    # --- 出力 ---
    def lines(self):
        """JSON の要素（1 行 1 要素で書くため dict のリストで返す）。"""
        wires = []
        for src, dst, neg, delayed in self.wires:
            assert (dst.pos < src.pos) == delayed, f"遅延の想定違い: {src.pos} -> {dst.pos}"
            kind = "negative" if neg else "positive"
            wires.append({"src": src.pos, "dst": dst.pos, "kind": kind})
        modules = [
            ({"name": n} if n else {})
            | {"def": d.name, "in": [c.pos for c in i], "out": [c.pos for c in o]}
            for n, d, i, o in self.modules
        ]
        components = [{"type": k, "target": c.pos} | extra for k, c, extra in self.components]
        return {"wires": wires, "components": components, "modules": modules}

    def all_defs(self, found=None):
        found = {} if found is None else found
        for _, d, _, _ in self.modules:
            if found.setdefault(d.name, d) is not d:
                raise ValueError(f"同名の別の定義: {d.name}")
            d.all_defs(found)
        return found


class Def(Body):
    """サブ回路の定義。入力ポートは x = 0、出力ポートは右端の列。"""

    def __init__(self, name, n_in, n_out):
        super().__init__()
        self.name = name
        self.inputs = self.column(0, n_in)
        # 出力ポートは状態として読める（順序回路の定義では、出力ポート自身がレジスタになる）
        self.outputs = [Cell(None, y, state=True) for y in range(n_out)]
        self.i = [Lit(c) for c in self.inputs]
        self.q = [Lit(c) for c in self.outputs]

    def finish(self):
        for cell in self.outputs:
            cell.x = self.max_x + 1
        return self

    def lines(self):
        ports = {"in": [c.pos for c in self.inputs], "out": [c.pos for c in self.outputs]}
        return ports | super().lines()


def _dump(value, indent):
    """1 要素 1 行の JSON（差分を読めるように）。"""
    pad = "  " * indent
    compact = lambda v: json.dumps(v, ensure_ascii=False)
    if isinstance(value, list) and value and isinstance(value[0], dict):
        rows = ",\n".join(f"{pad}  {compact(v)}" for v in value)
        return f"[\n{rows}\n{pad}]"
    if isinstance(value, dict):
        rows = ",\n".join(f"{pad}  {compact(k)}: {_dump(v, indent + 1)}" for k, v in value.items())
        return f"{{\n{rows}\n{pad}}}"
    return compact(value)


def to_json(root, consoles):
    """ルートの Body と consoles から回路 JSON の文字列を作る。"""
    circuit = root.lines()
    circuit["defs"] = {n: d.lines() for n, d in sorted(root.all_defs().items())}
    text = _dump(circuit, 0)
    items = ",\n".join("    " + _dump(c, 2) for c in consoles)
    return text[: text.rindex("\n}")] + f',\n  "consoles": [\n{items}\n  ]\n}}\n'


def full_adder():
    """全加算器。in: a, b, c / out: sum, carry。両サンプルで共有する。"""
    d = Def("fa", 3, 2)
    a, b, c = d.i
    odd = [d.or_(a, b, c), d.or_(a, ~b, ~c), d.or_(~a, b, ~c), d.or_(~a, ~b, c)]
    d.next_state(d.q[0], d.and_(*odd))
    d.next_state(d.q[1], d.and_(a, b), d.and_(b, c), d.and_(a, c))
    return d.finish()


FA = full_adder()
