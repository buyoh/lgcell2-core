"""ライフゲーム（16×16、上下左右がつながったトーラス）。1 tick = 1 世代。

ルートの配置:

    x = -2               x = 0..15                      x = 20..35
    y = 0..2 制御ボタン    y = 0..15  マスの編集ボタン       y = 0..15  盤面（生 = 1）
      run/clear/random    y = 16..50 隣の列・制御の入力

    column（1 列）× 16  →  life_cell（1 マス）× 16  →  fa（全加算器）× 4

盤面はモジュールの出力ポートで、入力ポートより右にある。隣のマスを読むワイヤはすべて
右から左なので 1 tick 遅れ、全マスが前の世代だけを見て同時に更新される。
"""

from random import Random

from builder import FA, Body, Def, Lit, to_json

SIZE = 16
BOARD_X = 20
CONTROL = {"run": (-2, 0), "clear": (-2, 1), "random": (-2, 2)}


def life_cell():
    """1 マス。in: set, run, clear, random, 隣 8 マス / out: 生死。

    優先順位: clear（死）> set（反転）> random（乱数）> run（規則で更新）> 保持
    """
    d = Def("life_cell", 12, 1)
    set_, run, clear, random, *near = d.i
    alive = d.q[0]
    # 隣の数 n を数える。one = n の 1 の位、twos = 重み 2 の桁上がり 4 本
    s0, c0 = d.use(FA, near[0:3], "a0")
    s1, c1 = d.use(FA, near[3:6], "a1")
    s2, c2 = d.use(FA, [*near[6:8], None], "a2")
    one, c3 = d.use(FA, [s0, s1, s2], "a3")
    twos = [c0, c1, c2, c3]
    pairs = [(a, b) for i, a in enumerate(twos) for b in twos[i + 1 :]]
    # n が 2 か 3 ⇔ twos のちょうど 1 本が 1
    two_or_three = d.and_(d.or_(*twos), *(d.or_(~a, ~b) for a, b in pairs))
    (dice_cell,) = d.column(1, 1)
    dice = Lit(dice_cell)
    d.next_state(
        alive,
        d.and_(~clear, set_, ~alive),
        d.and_(~clear, ~set_, random, dice),
        d.and_(~clear, ~set_, ~random, run, two_or_three, d.or_(one, alive)),
        d.and_(~clear, ~set_, ~random, ~run, alive),
    )
    d.component("rand_in", dice)
    d.component("cell_light", alive)
    return d.finish()


def column():
    """1 列。in: set[16], 左の列[16], 右の列[16], run, clear, random / out: 生死[16]。"""
    d = Def("column", SIZE * 3 + 3, SIZE)
    set_, left, right = (d.i[k * SIZE : (k + 1) * SIZE] for k in range(3))
    control = d.i[SIZE * 3 :]
    cell = life_cell()
    for y in range(SIZE):
        up, down = (y - 1) % SIZE, (y + 1) % SIZE
        near = [left[up], d.q[up], right[up], left[y], right[y], left[down], d.q[down], right[down]]
        d.use(cell, [set_[y], *control, *near], f"r{y}", out=[d.outputs[y]])
    return d.finish()


def circuit():
    b = Body()
    col = column()
    control = {}
    for (name, (x, y)), kind in zip(CONTROL.items(), ["toggle_btn", "pulse_btn", "pulse_btn"]):
        control[name] = Lit(*b.column(x, 1, y))
        b.component(kind, control[name])
    # 列どうしが互いに読むので、先に出力ポートのセルを作る
    board = [b.column(BOARD_X + x, SIZE, 0) for x in range(SIZE)]
    for x in range(SIZE):
        for cell in board[x]:
            cell.state = True
    for x in range(SIZE):
        left, right = ([Lit(c) for c in board[(x + dx) % SIZE]] for dx in (-1, 1))
        # 編集ボタンは入力ポートのセル (x, y) に直接置く
        b.use(col, [None] * SIZE + left + right + list(control.values()), f"c{x}", (x, 0), board[x])
        for cell in b.modules[-1][2][:SIZE]:
            b.component("pulse_btn", Lit(cell))
    return b


def consoles():
    top = SIZE + 0.5
    buttons = [
        {"type": "button", "pos": [1 + 5 * i, top], "size": [4, 2], "target": pos, "label": name}
        for i, (name, pos) in enumerate(CONTROL.items())
    ]
    region = {"min": [BOARD_X, 0], "max": [BOARD_X + SIZE - 1, SIZE - 1]}
    board = {"type": "window", "pos": [0, 0], "size": [SIZE, SIZE], "region": region}
    edit = [
        {"type": "button", "pos": [x, y], "size": [0.9, 0.9], "target": [x, y]}
        for y in range(SIZE)
        for x in range(SIZE)
    ]
    side = board | {"pos": [SIZE + 1, 0]}
    return [
        {"name": "board", "title": "盤面", "viewport": [SIZE, top + 2.5], "components": [board, *buttons]},
        {"name": "edit", "title": "編集", "viewport": [2 * SIZE + 1, SIZE], "components": [*edit, side]},
    ]


# --- 入出力ケース（回路とは独立した参照モデルで期待値を作る） ---

PATTERNS = {
    "blinker": (6, 7, ["###"]),
    "block": (3, 3, ["##", "##"]),
    "beacon": (5, 5, ["##..", "##..", "..##", "..##"]),
    "glider": (0, 0, [".#.", "..#", "###"]),
    "r_pentomino": (7, 7, [".##", "##.", ".#."]),
    "corner_block": (0, 0, None),  # 四隅の 4 マス = トーラス上の 1 つのブロック
}


def cells_of(name):
    x0, y0, rows = PATTERNS[name]
    if rows is None:
        return {(x, y) for x in (0, SIZE - 1) for y in (0, SIZE - 1)}
    return {(x0 + x, y0 + y) for y, r in enumerate(rows) for x, c in enumerate(r) if c == "#"}


def soup():
    """乱雑な盤面（全マスの約 1/3 が生）。全マスの隣どうしの配線を確かめる。"""
    r = Random(0)
    return {(x, y) for x in range(SIZE) for y in range(SIZE) if r.random() < 1 / 3}


def step(live):
    def count(x, y):
        around = [(dx, dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1) if dx or dy]
        return sum(((x + dx) % SIZE, (y + dy) % SIZE) in live for dx, dy in around)

    grid = [(x, y) for x in range(SIZE) for y in range(SIZE)]
    return {p for p in grid if count(*p) == 3 or (p in live and count(*p) == 2)}


def after(live, generations):
    for _ in range(generations):
        live = step(live)
    return live


def expected(live):
    return {f"{BOARD_X + x},{y}": (x, y) in live for y in range(SIZE) for x in range(SIZE)}


def press(target, *ticks):
    """target のボタンを各 tick に押す操作の列（シナリオの events と同じ形）。"""
    return [{"tick": t, "type": "press", "target": list(target)} for t in ticks]


def force_dice(values):
    """全マスの rand_in を固定する操作の列。values は 1 にするマス。"""
    return [
        {"tick": 0, "type": "force", "instance": f"c{x}/r{y}", "target": list(DICE), "value": (x, y) in values}
        for x in range(SIZE)
        for y in range(SIZE)
    ]


def case(name, comment, live, generations, final=None, extra=(), run=(0,)):
    """tick 0 で live を編集ボタンから置き、generations 世代進める。run は run ボタンを押す tick（押す度に切り替わる）。"""
    seeds = [event for p in sorted(live) for event in press(p, 0)]
    events = [*press(CONTROL["run"], *run), *seeds, *extra]
    final = after(live, generations) if final is None else final
    ticks = generations + 1
    return {"name": name, "comment": comment, "ticks": ticks, "events": events, "expected": expected(final)}


def cases():
    glider = cells_of("glider")
    out = [
        case(f"{name}_{n}", f"{name} を {n} 世代進める", cells_of(name), n)
        for name, n in [
            ("blinker", 1), ("blinker", 2), ("block", 10), ("beacon", 1), ("beacon", 2),
            ("corner_block", 5), ("glider", 1), ("glider", 4), ("glider", 30), ("r_pentomino", 40),
        ]
    ]  # fmt: skip
    out.append(case("soup_1", "乱雑な盤面を 1 世代進める", soup(), 1))
    out.append(case("soup_20", "乱雑な盤面を 20 世代進める", soup(), 20))
    # グライダーは 4 世代で (1, 1) 進むので、一辺 16 のトーラスでは 64 世代で元の位置に戻る
    out.append(case("glider_wraps_around", "64 世代で一周して元に戻る", glider, 64, final=glider))
    out.append(case("paused_board_holds", "run が 0 なら盤面を保持する", glider, 9, final=glider, run=()))
    out.append(case("run_can_pause", "3 世代進めてから止める", glider, 9, final=after(glider, 3), run=(1, 4)))
    toggled = glider ^ {(1, 0), (9, 9)}
    out.append(case(
        "edit_toggles_cell", "tick 2 で生きたマス (1,0) を消し、死んだマス (9,9) を置く", glider, 4, final=toggled,
        extra=[*press((1, 0), 2), *press((9, 9), 2)], run=(),
    ))  # fmt: skip
    out.append(case("clear_erases_board", "tick 5 で全消去", glider, 6, final=set(), extra=press(CONTROL["clear"], 5)))
    # random は各マスの rand_in の値を盤面に入れる。乱数の値は仕様で固定されていないので、rand_in を固定して確かめる。
    # 盤面が空だと、規則で更新・保持したマスがすべて死ぬので、優先順位の誤りに気づけない。先にグライダーを置く
    dice = force_dice(soup())
    random = press(CONTROL["random"], 1)
    out.append(case("random_takes_dice", "tick 1 の random で乱雑な盤面を入れる", glider, 1, final=soup(), extra=[*dice, *random], run=()))
    out.append(case("random_wins_over_run", "tick 1 で random と run", glider, 1, final=soup(), extra=[*dice, *random], run=(1,)))
    # 同時に押したときの優先順位（乱数の値によらない組み合わせ）
    everything = {(x, y) for x in range(SIZE) for y in range(SIZE)}
    clear, random = press(CONTROL["clear"], 0), press(CONTROL["random"], 0)
    out.append(case("edit_wins_over_random", "全マスの編集と random", everything, 0, extra=random, run=()))
    out.append(case("clear_wins_over_all", "全マスの編集と random と clear", everything, 0, final=set(), extra=[*random, *clear]))
    edited = step(step(glider)) ^ {(9, 9)}  # 編集した tick も、ほかのマスは 1 世代進む
    out.append(case("edit_while_running", "tick 2 でマス (9,9) を置く", glider, 2, final=edited, extra=press((9, 9), 2)))
    # initial（set_cell）で出力ポートに置いた盤面は「前の世代」になるので、tick 0 で 1 世代進む
    out.append({
        "name": "initial_state_on_module_outputs", "comment": "ボタンを使わず initial で盤面を与える", "ticks": 8,
        "initial": {k: True for k, v in expected(cells_of("r_pentomino")).items() if v},
        "events": press(CONTROL["run"], 0), "expected": expected(after(cells_of("r_pentomino"), 8)),
    })  # fmt: skip
    # 中間の世代も検証する: ブリンカーの端と中央を tester で毎 tick 見る。インスタンスの中のセルも同じ値になる
    blinker = case("blinker_every_tick", "ブリンカーの 4 マスを毎 tick 検証する", cells_of("blinker"), 9)
    blinker["components"] = []
    for x, y, pattern in [(6, 7, "10"), (7, 7, "1"), (7, 6, "01"), (9, 7, "0")]:
        blinker["components"] += [
            {"type": "tester", "target": [BOARD_X + x, y], "expected": pattern, "loop": True},
            {"type": "tester", "instance": f"c{x}/r{y}", "target": [ALIVE_X, 0], "expected": pattern, "loop": True},
        ]
    return [*out, blinker]


ALIVE_X = life_cell().outputs[0].x
DICE = next(cell.pos for kind, cell, *_ in life_cell().components if kind == "rand_in")


def render(cells):
    """1 tick 分の出力 {"x,y": 0/1} を文字にする。"""
    row = lambda y: "".join("#" if cells[f"{BOARD_X + x},{y}"] else "." for x in range(SIZE))
    return "\n".join(row(y) for y in range(SIZE))


def build():
    return to_json(circuit(), consoles())
