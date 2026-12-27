"""サンプルのシナリオ（lgcell2 --scenario）と、期待する出力（JSON Lines）。

形式は docs/spec/scenario.md。期待する出力は、ケースと同じく回路を使わない参照モデルから作る
（実装の出力を写さない）。
"""

import json

import calculator
import life


def region(x0, y0, x1, y1):
    return {"region": {"min": [x0, y0], "max": [x1, y1]}}


DISPLAY = region(calculator.PANEL_X, 0, calculator.FLAG_X, 6)
BOARD = region(life.BOARD_X, 0, life.BOARD_X + life.SIZE - 1, life.SIZE - 1)


def press_console(sample, console, ticks_and_keys, field):
    """コンソールのボタンを押す操作の列。ボタンは部品の field（label または target）の値で探す。"""
    components = next(c for c in sample.consoles() if c["name"] == console)["components"]
    index = {str(c[field]): i for i, c in enumerate(components) if c["type"] == "button"}
    return [
        {"tick": tick, "type": "press", "console": console, "index": index[str(key)]} for tick, key in ticks_and_keys
    ]


def positions(cells):
    """{"x,y": 値} のセルを、出力と同じ順（x、y の順）に並べる。"""
    return sorted(tuple(map(int, key.split(","))) for key in cells)


def header(ticks, refs):
    cells = [{"instance": instance, "target": list(target)} for instance, target in refs]
    return {"type": "header", "format": 1, "ticks": ticks, "seed": 0, "cells": cells}


def passed(ticks):
    return {"type": "summary", "ticks": ticks, "passed": True, "tester_mismatches": 0, "expect_mismatches": 0}


def calculator_keys(keys="12+34*5="):
    """コンソールからキーを打つ。打つたびの表示の 1 の位（BCD）を検証し、最後の表示だけを出力する。"""
    times, ticks = calculator.schedule(keys)
    x = calculator.PANEL_X + 3 * (calculator.DIGITS - 1)
    expect = []
    for i in range(len(keys)):
        shown = calculator.expected(calculator.evaluate(keys[: i + 1]))
        # 次のキーの直前の tick。最後のキーは tick を省略する（最後の tick）
        when = {"tick": times[i + 1] - 1} if i + 1 < len(keys) else {}
        expect += [when | {"target": [x, y], "value": shown[f"{x},{y}"]} for y in range(1, 5)]
    scenario = {
        "ticks": ticks,
        "events": press_console(calculator, "calculator", zip(times, keys), "label"),
        "expect": expect,
        "observe": {"mode": "final", "cells": [DISPLAY]},
    }
    final = calculator.expected(calculator.evaluate(keys))
    cells = positions(final)
    values = [int(final[f"{x},{y}"]) for x, y in cells]
    output = [
        header(ticks, [("", cell) for cell in cells]),
        {"type": "tick", "tick": ticks - 1, "values": values},
        passed(ticks),
    ]
    return scenario, output


def life_glider(ticks=9, pause=5):
    """コンソールからグライダーを置いて進め、tick pause で止める。盤面の変化だけを出力する。"""
    glider = life.cells_of("glider")
    scenario = {
        "ticks": ticks,
        "events": [
            *press_console(life, "edit", [(0, list(cell)) for cell in sorted(glider)], "target"),
            *press_console(life, "board", [(0, "run"), (pause, "run")], "label"),
        ],
        # 2 つ目は盤面の (2, 1) と同じ値になる（モジュールの出力ポート）
        "observe": {"mode": "changes", "cells": [BOARD, {"instance": "c2/r1", "target": [life.ALIVE_X, 0]}]},
    }

    def values(live):
        board = life.expected(live)
        return [int(board[f"{x},{y}"]) for x, y in positions(board)] + [int((2, 1) in live)]

    refs = [("", cell) for cell in positions(life.expected(set()))] + [("c2/r1", (life.ALIVE_X, 0))]
    last = values(set())
    output = [header(ticks, refs), {"type": "initial", "values": last}]
    for tick in range(ticks):
        now = values(life.after(glider, min(tick, pause - 1)))
        changes = [[i, value] for i, (before, value) in enumerate(zip(last, now)) if before != value]
        if changes:
            output.append({"type": "tick", "tick": tick, "changes": changes})
        last = now
    return scenario, [*output, passed(ticks)]


SCENARIOS = {"calculator_keys": calculator_keys, "life_glider": life_glider}


def dump_scenario(scenario):
    """scenario.json。配列の要素は 1 行に 1 つ書く。"""

    def field(value):
        if isinstance(value, list):
            return "[\n    " + ",\n    ".join(map(json.dumps, value)) + "\n  ]"
        return json.dumps(value)

    return "{\n" + ",\n".join(f'  "{key}": {field(value)}' for key, value in scenario.items()) + "\n}\n"


def dump_output(records):
    return "".join(json.dumps(record, separators=(",", ":")) + "\n" for record in records)


def replay(output):
    """mode が changes の出力（JSON Lines）から、tick ごとのルートのセル {"x,y": 0/1} を復元する。"""
    records = [json.loads(line) for line in output.splitlines()]
    head, initial = records[:2]
    names = ["{},{}".format(*cell["target"]) for cell in head["cells"]]
    changes = {r["tick"]: r["changes"] for r in records if r["type"] == "tick"}
    values, states = initial["values"], []
    for tick in range(head["ticks"]):
        for index, value in changes.get(tick, []):
            values[index] = value
        states.append(dict(zip(names, values)))
    return states
