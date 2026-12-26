"""サンプルを CLI（lgcell2）で動かし、画面を文字で表示する。

使い方（先に cargo build --release）:
    python3 tools/samples/play.py calculator "12+34*5="     # キーを打つたびの表示
    python3 tools/samples/play.py life_game glider 8        # 0..8 世代の盤面

ボタンの操作をシナリオ（--scenario）で渡し、表示部のセルの変化だけを受け取る。
"""

import json
import subprocess
import sys

import calculator
import life
import scenario
from generate import OUT, SAMPLES, TESTS

CLI = TESTS.parents[1] / "target/release/lgcell2"


def run(name, events, ticks, cells):
    """操作の列を与えて実行し、cells（observe の CellSelector）の値を tick ごとに返す。"""
    inputs = {"ticks": ticks, "events": events, "observe": {"mode": "changes", "cells": [cells]}}
    result = subprocess.run(
        [CLI, OUT / name / "circuit.json", "--scenario", "-"], input=json.dumps(inputs), capture_output=True, text=True
    )
    if result.returncode:
        sys.exit(result.stderr)
    return scenario.replay(result.stdout)


def main():
    if len(sys.argv) < 3 or sys.argv[1] not in SAMPLES:
        sys.exit(__doc__)
    if sys.argv[1] == "calculator":
        keys = sys.argv[2]
        times, ticks = calculator.schedule(keys)
        states = run("calculator", calculator.press(times, keys), ticks, scenario.DISPLAY)
        for key, end in zip(keys, [*times[1:], ticks]):
            print(key, calculator.render(states[end - 1]), f"(tick {end - 1})")
    else:
        generations = int(sys.argv[3]) if len(sys.argv) > 3 else 4
        case = life.case("play", "", life.cells_of(sys.argv[2]), generations)
        states = run("life_game", case["events"], generations + 1, scenario.BOARD)
        for generation, cells in enumerate(states):
            print(f"generation {generation}\n{life.render(cells)}\n")


if __name__ == "__main__":
    main()
