"""サンプルを CLI（lgcell2）で動かし、画面を文字で表示する。

使い方（先に cargo build --release）:
    python3 tools/samples/play.py calculator "12+34*5="     # キーを打つたびの表示
    python3 tools/samples/play.py life_game glider 8        # 0..8 世代の盤面

CLI は回路の components を外から差し替えられないので、入力を generator に置き換えた回路 JSON を作って渡す。
"""

import json
import subprocess
import sys

import calculator
import life
from generate import OUT, SAMPLES

CLI = OUT.parents[3] / "target/release/lgcell2"


def run(name, inputs, ticks):
    """入力コンポーネントを inputs（generator）で上書きして実行し、tick ごとのセルを返す。"""
    circuit = json.loads((OUT / name / "circuit.json").read_text(encoding="utf-8"))
    replaced = [c["target"] for c in inputs]
    circuit["components"] = [c for c in circuit["components"] if c["target"] not in replaced] + inputs
    circuit["consoles"] = []  # 置き換えたボタンを指すコンソールボタンはエラーになる
    result = subprocess.run(
        [CLI, "--ticks", str(ticks)], input=json.dumps(circuit), capture_output=True, text=True
    )
    if result.returncode:
        sys.exit(result.stderr)
    return [t["cells"] for t in json.loads(result.stdout)["ticks"]]


def main():
    if len(sys.argv) < 3 or sys.argv[1] not in SAMPLES:
        sys.exit(__doc__)
    if sys.argv[1] == "calculator":
        keys = sys.argv[2]
        times, ticks = calculator.schedule(keys)
        states = run("calculator", calculator.press(times, keys), ticks)
        for key, end in zip(keys, [*times[1:], ticks]):
            print(key, calculator.render(states[end - 1]), f"(tick {end - 1})")
    else:
        generations = int(sys.argv[3]) if len(sys.argv) > 3 else 4
        case = life.case("play", "", life.cells_of(sys.argv[2]), generations)
        for generation, cells in enumerate(run("life_game", case["components"], generations + 1)):
            print(f"generation {generation}\n{life.render(cells)}\n")


if __name__ == "__main__":
    main()
