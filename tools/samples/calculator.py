"""8 桁の整数電卓（キー入力・10 進表示・+ − × ÷・負の数・エラー）。

ルートの配置:

    x = 0       1 .. n          n+1, n+2          n+3 ..       x = 100 ..
    キー 16 個    制御と演算       レジスタ           表示の選択     7 セグメント 8 桁とランプ
                （前 tick の     E（入力中の数）      ・桁の消灯
                  レジスタを読む） A（結果）P（作業用）

数はすべて BCD（1 桁 4 bit、下の桁から）。1 tick = 1 クロック。+ − は 1 tick、× ÷ は筆算を
1 tick に 1 手ずつ進める（その間は BUSY で、C 以外のキーを無視する）。

    ×: E の最上位桁が 0 になるまで P += A。桁を送って（P, E を 1 桁左へ）繰り返す
    ÷: P >= E の間 P -= E と商 += 1。桁を送って（A の最上位桁を P へ）繰り返す。商は A の空いた桁に入る

使い方の決まり: 左から順に計算する（優先順位なし）。小数はない（÷ は 0 の方向に切り捨て）。
9 桁以上になる結果と 0 での割り算は ERR で、C を押すまで止まる。9 桁目の数字は無視する。
同じ tick に押せるキーは 1 つ（C と同時なら C が優先）。
"""

from functools import cache

from builder import FA, Body, Def, Lit, to_json

DIGITS = 8
KEYS = "0123456789+-*/=C"
PANEL_X = 100
FLAG_X = PANEL_X + 3 * DIGITS
FLAGS = {"neg": (FLAG_X, 0), "err": (FLAG_X, 1), "busy": (FLAG_X, 2)}
SEGMENTS = {  # a:上 b:右上 c:右下 d:下 e:左下 f:左上 g:中央
    0: "abcdef", 1: "bc", 2: "abdeg", 3: "abcdg", 4: "bcfg",
    5: "acdfg", 6: "acdefg", 7: "abc", 8: "abcdefg", 9: "abcdfg",
}  # fmt: skip


def groups(lits, size=4):
    return [lits[i : i + size] for i in range(0, len(lits), size)]


# --- 部品（定義） ---


@cache
def mux4():
    """in: sel, a[4], b[4] / out: sel ? a : b"""
    d = Def("mux4", 9, 4)
    sel, a, b = d.i[0], d.i[1:5], d.i[5:9]
    for q, x, y in zip(d.q, a, b):
        d.next_state(q, d.and_(sel, x), d.and_(~sel, y))
    return d.finish()


@cache
def digit_register(k):
    """1 桁のレジスタ。in: clr, sel[k], 値[k][4] / out: q[4]。選択がなければ保持する。

    出力ポート自身が状態で、中へ戻る 1 tick 遅れのワイヤで値を保持する。
    """
    d = Def(f"reg4_{k}", 1 + 5 * k, 4)
    sel, data = d.i[1 : 1 + k], groups(d.i[1 + k :])
    write = d.or_(*d.i[: 1 + k])
    for bit, q in enumerate(d.q):
        d.next_state(q, d.and_(~write, q), *(d.and_(s, v[bit]) for s, v in zip(sel, data)))
    return d.finish()


@cache
def bcd_add_sub():
    """1 桁の加減算。in: a[4], b[4], sub, carry / out: s[4], carry。減算は b の 9 の補数を足す。"""
    d = Def("bcd_add_sub", 10, 5)
    a, b, sub, carry = d.i[0:4], d.i[4:8], d.i[8], d.i[9]
    y = [
        d.xor(b[0], sub),
        b[1],
        d.xor(b[2], d.and_(b[1], sub)),
        d.or_(d.and_(~sub, b[3]), d.and_(sub, ~b[1], ~b[2], ~b[3])),
    ]
    t = []
    for i in range(4):
        s, carry = d.use(FA, [a[i], y[i], carry], f"bin{i}")
        t.append(s)
    # 10 以上なら 6 を足して桁上げする
    over = d.or_(carry, d.and_(t[3], d.or_(t[1], t[2])))
    s1, c1 = d.use(FA, [t[1], over, None], "fix1")
    s2, c2 = d.use(FA, [t[2], over, c1], "fix2")
    for q, v in zip(d.q, [t[0], s1, s2, d.xor(t[3], c2), over]):
        d.next_state(q, v)
    return d.finish()


@cache
def bcd_alu():
    """DIGITS+1 桁の加減算。in: x[桁][4], y[桁][4], sub / out: s[桁][4], carry。

    減算の carry は x >= y（借りがない）を表す。
    """
    n = DIGITS + 1
    d = Def("bcd_alu", 8 * n + 1, 4 * n + 1)
    x, y, sub = groups(d.i[: 4 * n]), groups(d.i[4 * n : 8 * n]), d.i[-1]
    carry = sub
    for i in range(n):
        *s, carry = d.use(bcd_add_sub(), [*x[i], *y[i], sub, carry], f"digit{i}")
        for q, v in zip(d.q[4 * i :], s):
            d.next_state(q, v)
    d.next_state(d.q[-1], carry)
    return d.finish()


@cache
def step4(up):
    """1 桁の +1 / −1（桁上がりなし）。in: a[4] / out: a ± 1"""
    d = Def("inc4" if up else "dec4", 4, 4)
    d.next_state(d.q[0], ~d.i[0])
    lower = d.i if up else [~a for a in d.i]  # 下のビットがすべてこの値なら反転する
    for i in range(1, 4):
        carry = d.and_(*lower[:i]) if i > 1 else lower[0]
        d.next_state(d.q[i], d.xor(d.i[i], carry))
    return d.finish()


@cache
def seven_segment():
    """7 セグメント表示。in: 消灯, b3, b2, b1, b0 / out: a..g（cell_light 付き）"""
    d = Def("seven_segment", 5, 7)
    blank, *bits = d.i
    is_value = [
        d.and_(~blank, *(b if v >> (3 - i) & 1 else ~b for i, b in enumerate(bits))) for v in range(10)
    ]
    for q, segment in zip(d.q, "abcdefg"):
        d.next_state(q, *(is_value[v] for v in range(10) if segment in SEGMENTS[v]))
        d.component("cell_light", q)
    return d.finish()


# --- ルート ---


def circuit():
    b = Body()
    key = dict(zip(KEYS, map(Lit, b.column(0, len(KEYS)))))
    for k in key.values():
        b.component("pulse_btn", k)

    # 状態
    typed = b.state()  # 数字を入力中（表示は E、そうでなければ A）
    negative = b.state()  # A の符号
    mul, div, err = b.state(), b.state(), b.state()
    op = {c: b.state() for c in "+-*/"}  # 待っている演算（1 つだけ 1、なければすべて 0）
    count = [b.state() for _ in range(DIGITS + 1)]  # × ÷ で桁を送った回数（one-hot）
    # レジスタの出力は、制御の信号ができる前に参照する（あとで register() が入力をつなぐ）
    regs = {
        name: [Register(b, 1 + extra) for extra in extras]
        for name, extras in {
            "E": [0] * (DIGITS - 1) + [1],
            "A": [5] + [4] * (DIGITS - 1),
            "P": [1] * (DIGITS + 1),
        }.items()
    }
    e, a, p = ([r.q for r in regs[name]] for name in "EAP")
    e_top_used = b.or_(*e[-1])
    e_zero = ~b.or_(*(bit for digit in e for bit in digit))

    # キーの解釈
    clear = key["C"]
    any_digit = b.or_(*(key[str(v)] for v in range(10)))
    accept = b.and_(~mul, ~div, ~err, ~clear)
    digit = b.and_(any_digit, accept)
    execute = b.and_(b.or_(*(key[c] for c in "+-*/=")), accept, ~any_digit)
    apply = b.and_(execute, typed)  # 待っている演算を E に対して行う
    load = b.and_(apply, *(~q for q in op.values()))
    add_sub = b.and_(apply, b.or_(op["+"], op["-"]))
    start = b.or_(b.and_(apply, op["*"]), b.and_(apply, op["/"], ~e_zero))

    # 演算器: 主 = x ± y、副 = E − A（|A − E| を 1 tick で得るため）
    subtract = b.or_(b.and_(op["-"], ~negative), b.and_(op["+"], negative))  # 絶対値の引き算になる
    busy = b.or_(mul, div)
    pad = [None] * 4
    x = [b.use(mux4(), [busy, *p[i], *a[i]], f"x{i}") for i in range(DIGITS)]
    x.append([b.and_(busy, bit) for bit in p[DIGITS]])
    y = [b.use(mux4(), [mul, *a[i], *e[i]], f"y{i}") for i in range(DIGITS)]
    flat = lambda digits: [bit for digit in digits for bit in digit]
    main_sub = b.or_(div, b.and_(~busy, subtract))
    *s, no_borrow = b.use(bcd_alu(), [*flat(x), *flat(y), *pad, main_sub], "alu")
    *r, _ = b.use(bcd_alu(), [*flat(e), *pad, *flat(a), *pad, ~b.zero()], "alu_rev")
    s, r = groups(s), groups(r)
    reverse = b.and_(subtract, ~no_borrow)

    # × ÷ の 1 手（C が押されたら止める）
    mul_on, div_on = b.and_(mul, ~clear), b.and_(div, ~clear)
    p_over = b.or_(*p[DIGITS])
    mul_add = b.and_(mul_on, ~p_over, e_top_used)
    mul_next = b.and_(mul_on, ~p_over, ~e_top_used)
    mul_shift, mul_done = b.and_(mul_next, ~count[DIGITS - 1]), b.and_(mul_next, count[DIGITS - 1])
    div_sub = b.and_(div_on, no_borrow)
    div_shift = b.and_(div_on, ~no_borrow, ~count[DIGITS])
    div_done = b.and_(div_on, ~no_borrow, count[DIGITS])
    shift = b.or_(mul_shift, div_shift)

    # レジスタの次の値: {選択信号: 値}
    new_entry = b.and_(digit, ~typed)
    more_entry = b.and_(digit, typed, ~e_top_used)
    e_shift = b.or_(more_entry, mul_shift)
    typed_value = [
        b.and_(digit, b.or_(*(key[str(v)] for v in range(10) if v >> bit & 1))) for bit in range(4)
    ]
    e_dec = b.use(step4(False), e[-1], "e_dec")
    a_inc = b.use(step4(True), a[0], "a_inc")
    regs["E"][0].connect(clear, [(b.or_(new_entry, e_shift), typed_value)])
    for i in range(1, DIGITS):
        extra = [(mul_add, e_dec)] if i == DIGITS - 1 else []
        regs["E"][i].connect(b.or_(clear, new_entry), [(e_shift, e[i - 1]), *extra])
    for i in range(DIGITS):
        sources = [
            (load, e[i]),
            (b.and_(add_sub, ~reverse), s[i]),
            (b.and_(add_sub, reverse), r[i]),
            (mul_done, p[i]),
            (div_shift, a[i - 1] if i else pad),
        ]
        regs["A"][i].connect(clear, sources + ([(div_sub, a_inc)] if i == 0 else []))
    from_a = [b.and_(div, bit) for bit in a[-1]]
    for i in range(DIGITS + 1):
        sources = [(shift, p[i - 1] if i else from_a), (b.or_(mul_add, div_sub), s[i])]
        regs["P"][i].connect(b.or_(clear, start), sources)

    # フラグの次の値
    new_sign = b.or_(b.and_(~subtract, negative), b.and_(subtract, b.xor(negative, ~no_borrow)))
    b.next_state(typed, digit, b.and_(typed, ~execute, ~clear))
    b.next_state(negative, b.and_(add_sub, new_sign), b.and_(negative, ~add_sub, ~load, ~clear))
    b.next_state(mul, b.and_(apply, op["*"]), b.and_(mul_on, ~mul_done, ~p_over))
    b.next_state(div, b.and_(apply, op["/"], ~e_zero), b.and_(div_on, ~div_done))
    b.next_state(
        err,
        b.and_(add_sub, ~subtract, b.or_(*s[DIGITS])),
        b.and_(apply, op["/"], e_zero),
        b.and_(mul_on, p_over),
        b.and_(err, ~clear),
    )
    for c, q in op.items():
        b.next_state(q, b.and_(execute, key[c]), b.and_(q, ~execute, ~clear))
    for i, q in enumerate(count):
        b.next_state(q, start if i == 0 else b.and_(shift, count[i - 1]), b.and_(q, ~start, ~shift))

    b.commit_state()
    display(b, typed, negative, busy=(mul, div), err=err, e=e, a=a)
    return b


class Register:
    """1 桁のレジスタの置き場所。出力 q を先に作り、入力は connect() でつなぐ。"""

    serial = {}

    def __init__(self, b, k):
        self.b, self.k = b, k
        self.q = b.use(digit_register(k), [None] * (1 + 5 * k), state=True)
        self.ins = b.modules[-1][2]

    def connect(self, clear, sources):
        assert len(sources) == self.k, (len(sources), self.k)
        lits = [clear, *(s for s, _ in sources), *(bit for _, value in sources for bit in value)]
        for cell, lit in zip(self.ins, lits):
            self.b.connect(cell, [lit] if lit else [])


def display(b, typed, negative, busy, err, e, a):
    """E か A を選び、上の桁の 0 を消して 7 セグメントに出す。"""
    off = b.or_(*busy, err)
    leading = b.or_(~b.zero())  # ここまでの桁がすべて 0
    a_used = b.or_(*(bit for digit in a for bit in digit))
    for i in reversed(range(DIGITS)):
        shown = b.use(mux4(), [typed, *e[i], *a[i]], f"show{i}")
        leading = b.and_(leading, *(~bit for bit in shown))
        blank = b.or_(off, leading) if i else off
        at = (PANEL_X + 3 * (DIGITS - 1 - i), 0)
        b.use(seven_segment(), [blank, *reversed(shown)], f"d{i}", at=at)
    flags = {"neg": b.and_(negative, ~typed, a_used, ~off), "err": err, "busy": b.or_(*busy)}
    for name, (x, y) in FLAGS.items():
        (cell,) = b.column(x, 1, y)
        b.connect(cell, [flags[name]])
        b.component("cell_light", Lit(cell))


def consoles():
    shapes = {  # セグメントの (x, y, 幅, 高さ)
        "a": (0.3, 0, 1.2, 0.3), "b": (1.5, 0.3, 0.3, 1.2), "c": (1.5, 1.8, 0.3, 1.2),
        "d": (0.3, 3, 1.2, 0.3), "e": (0, 1.8, 0.3, 1.2), "f": (0, 0.3, 0.3, 1.2), "g": (0.3, 1.5, 1.2, 0.3),
    }  # fmt: skip
    out_x = seven_segment().outputs[0].x
    lights = [
        {"type": "light", "pos": [round(2 + 2.2 * (DIGITS - 1 - i) + x, 2), round(1 + y, 2)], "size": [w, h],
         "instance": f"d{i}", "target": [out_x, row]}
        for i in reversed(range(DIGITS))
        for row, (x, y, w, h) in enumerate(shapes.values())
    ]  # fmt: skip
    flags = [
        {"type": "light", "pos": [0.5, 1 + 1.2 * i], "size": [0.8, 0.8], "target": pos, "label": name.upper()}
        for i, (name, pos) in enumerate(FLAGS.items())
    ]
    buttons = [
        {"type": "button", "pos": [1 + 4.75 * (i % 4), 5.5 + 2.75 * (i // 4)], "size": [4, 2],
         "target": [0, KEYS.index(k)], "label": k}
        for i, k in enumerate("789/456*123-C0=+")
    ]  # fmt: skip
    return [{"name": "calculator", "title": "電卓", "viewport": [20.25, 17], "components": [*flags, *lights, *buttons]}]


# --- 入出力ケース（回路とは独立した参照モデルで期待値を作る） ---

WAIT = 10 * (DIGITS + 1) + 2  # × ÷ が必ず終わる tick 数（余裕を含む）

# 期待する字形。回路の SEGMENTS の誤りを検出できるよう、別に絵で書く（1 文字 3 桁 × 3 行）
GLYPHS = """
 _     _  _     _  _  _  _  _ 
| |  | _| _||_||_ |_   ||_||_|
|_|  ||_  _|  | _||_|  ||_| _|
"""


def glyph(char):
    """字形の絵から、点灯するセグメント a..g を読む。空白は消灯。"""
    if char == " ":
        return ""
    rows = [row.ljust(30)[int(char) * 3 :][:3] for row in GLYPHS.strip("\n").split("\n")]
    places = {"a": (0, 1), "b": (1, 2), "c": (2, 2), "d": (2, 1), "e": (2, 0), "f": (1, 0), "g": (1, 1)}
    return "".join(segment for segment, (y, x) in places.items() if rows[y][x] != " ")


def evaluate(keys):
    """キー列を打ち終えたときの表示（整数）。エラーなら None。"""
    limit = 10**DIGITS
    acc, entry, op = 0, None, None
    for k in keys:
        if k == "C":
            acc, entry, op = 0, None, None
        elif acc is None:
            continue
        elif k.isdigit():
            grown = (entry or 0) * 10 + int(k)
            entry = grown if grown < limit else entry
        else:
            if entry is not None:
                if op is None:
                    acc = entry
                elif op == "/" and entry == 0:
                    acc = None
                else:
                    sign = -1 if acc < 0 else 1
                    acc = {
                        "+": acc + entry, "-": acc - entry, "*": acc * entry,
                        "/": sign * (abs(acc) // (entry or 1)),
                    }[op]  # fmt: skip
                if acc is not None and abs(acc) >= limit:
                    acc = None
            entry, op = None, None if k == "=" else k
    return acc if entry is None else entry


def expected(value, busy=False):
    """表示の値から、7 セグメント・BCD・ランプのセルの期待値を作る。"""
    text = "" if value is None or busy else str(abs(value))
    cells = {}
    for column, char in enumerate(text.rjust(DIGITS)):
        x = PANEL_X + 3 * column
        lit = glyph(char)
        cells |= {f"{x + 1},{y}": segment in lit for y, segment in enumerate("abcdefg")}
        if text:
            cells |= {f"{x},{1 + y}": bool(int(char.strip() or 0) >> (3 - y) & 1) for y in range(4)}
        cells[f"{x},0"] = char == " "
    flags = {"neg": bool(text) and value < 0, "err": value is None, "busy": busy}
    return cells | {f"{x},{y}": flags[name] for name, (x, y) in FLAGS.items()}


def schedule(keys):
    """キーを 1 tick に 1 つずつ打つ。× ÷ を実行するキーの後は、終わるまで待つ。→ (tick の列, tick 数)"""
    times, now, op = [], 0, None
    for k in keys:
        times.append(now)
        now += 1
        if k in "+-*/=C":
            now += WAIT if op and op in "*/" and k != "C" else 0
            op = k if k in "+-*/" else None
    return times, now


def press(times, keys):
    """各キーの generator。押した tick だけ 1（最後は 0 のまま）。"""
    out = []
    for y, k in enumerate(KEYS):
        ticks = {t for t, pressed in zip(times, keys) if pressed == k}
        if ticks:
            pattern = "".join("01"[t in ticks] for t in range(max(ticks) + 2))
            out.append({"type": "generator", "target": [0, y], "pattern": pattern})
    return out


def case(name, keys, comment="", value=...):
    value = evaluate(keys) if value is ... else value
    times, ticks = schedule(keys)
    shown = "ERR" if value is None else value
    return {
        "name": name, "comment": f"{keys} → {shown}" + (f"（{comment}）" if comment else ""),
        "ticks": ticks, "components": press(times, keys), "expected": expected(value),
    }  # fmt: skip


def cases():
    out = [
        case("initial_display", "C", "0 を 1 桁だけ表示する"),
        case("digits_1_to_8", "12345678", "7 セグメントの字形"),
        case("digits_9_and_0", "90"),
        case("ninth_digit_ignored", "123456789"),
        case("leading_zeros", "0007"),
        case("add", "12+34="),
        case("add_long_carry", "99999998+1="),
        case("subtract", "1000-1=", "桁借りの連鎖"),
        case("subtract_to_negative", "5-12="),
        case("negative_back_to_positive", "5-12+10="),
        case("negative_minus", "3-5-4="),
        case("negative_to_zero", "3-5+2=", "−0 と表示しない"),
        case("multiply", "1234*5678="),
        case("multiply_by_zero", "987*0="),
        case("multiply_negative", "2-9*8="),
        case("multiply_max_steps", "1*99999999=", "加算の回数が最大"),
        case("divide", "98765432/123="),
        case("divide_by_larger", "7/8="),
        case("divide_max_steps", "99999999/1="),
        case("divide_negative", "3-10/2=", "0 の方向に切り捨て"),
        case("chain_left_to_right", "2+3*4-6/7=", "左から順に計算する"),
        case("result_then_operator", "6*7=+8="),
        case("result_then_new_number", "6*7=5+1="),
        case("operator_replaced", "8+*2=", "演算子の打ち直し"),
        case("equals_repeated", "4+5==", "2 回目の = は何もしない"),
        case("entry_display_after_operator", "12+3", "入力中の数を表示する"),
        case("add_overflow", "99999999+1="),
        case("multiply_overflow", "99999999*2="),
        case("multiply_overflow_by_shift", "10000000*10=", "桁送りであふれる"),
        case("subtract_overflow", "0-99999999-1="),
        case("divide_by_zero", "5/0="),
        case("error_ignores_keys", "5/0=1+2="),
        case("clear_after_error", "5/0=C7+8="),
        case("clear_mid_entry", "12+34C5="),
    ]
    # × の途中: 表示は消えて BUSY だけがつく。キーは無視され、C で中断できる
    keys, times = "9*99999999=", list(range(11))
    out.append({
        "name": "busy_blanks_display", "comment": "× の途中は BUSY だけ点灯", "ticks": 20,
        "components": press(times, keys), "expected": expected(0, busy=True),
    })  # fmt: skip
    out.append({
        "name": "busy_ignores_keys", "comment": "3*99999= の途中に押した 5 + 5 は無視", "ticks": 8 + WAIT,
        "components": press([*range(8), 12, 14, 16], "3*99999=5+5"), "expected": expected(299997),
    })  # fmt: skip
    out.append({
        "name": "clear_aborts_busy", "comment": "× の途中の C で中断し、続けて 4+5=", "ticks": 26,
        "components": press([*times, 20, 21, 22, 23, 24], keys + "C4+5="), "expected": expected(9),
    })  # fmt: skip
    out.append({
        "name": "clear_wins_over_other_keys", "comment": "C と 7・+・= を同時に押す", "ticks": 3,
        "components": press([0, 1, 2, 2, 2, 2], "12C7+="), "expected": expected(0),
    })  # fmt: skip
    # 表示の移り変わりを tick ごとに検証する。1 の位の BCD と、レジスタの中（インスタンスのセル）
    watched = case("display_every_tick", "7+5=", "tick ごとの表示の 1 の位を検証")
    ones = [7, 7, 5, 2]
    x = PANEL_X + 3 * (DIGITS - 1)
    for bit in range(4):
        pattern = "".join(str(v >> bit & 1) for v in ones)
        watched["components"].append({"type": "tester", "target": [x, 4 - bit], "expected": pattern})
        watched["components"].append({"type": "tester", "instance": "d0", "target": [0, 4 - bit], "expected": pattern})
    return [*out, watched]


def render(cells):
    """1 tick 分の出力 {"x,y": 0/1} を文字にする。"""
    on = lambda x, y: cells[f"{x},{y}"]
    shapes = {glyph(char): char for char in " 0123456789"}
    digits = ["".join(s for y, s in enumerate("abcdefg") if on(PANEL_X + 3 * c + 1, y)) for c in range(DIGITS)]
    flags = " ".join(name.upper() for name, pos in FLAGS.items() if on(*pos))
    return "[" + "".join(shapes.get(d, "?") for d in digits) + "] " + flags


def build():
    return to_json(circuit(), consoles())
