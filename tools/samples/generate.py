"""サンプル回路と入出力ケースを resources/tests/simulation/example/ に書き出す。

使い方: python3 tools/samples/generate.py
書き出したケースは `cargo test --test circuit_tests` で実行される。
"""

import json
from pathlib import Path

import calculator
import life

SAMPLES = {"calculator": calculator, "life_game": life}
OUT = Path(__file__).resolve().parents[2] / "resources/tests/simulation/example"


def dump_check(cases):
    """check.json。セルの表は 16 個ずつ、コンポーネントは 1 行に 1 つ書く。"""
    text = lambda v: json.dumps(v, ensure_ascii=False)

    def table(cells):
        items = [f"{text(k)}: {text(v)}" for k, v in cells.items()]
        rows = [", ".join(items[i : i + 16]) for i in range(0, len(items), 16)]
        return "{\n        " + ",\n        ".join(rows) + "\n      }"

    def field(key, value):
        if isinstance(value, dict):
            return table(value)
        if isinstance(value, list):
            return "[\n        " + ",\n        ".join(map(text, value)) + "\n      ]"
        return text(value)

    blocks = [
        "    {\n" + ",\n".join(f"      {text(k)}: {field(k, v)}" for k, v in case.items()) + "\n    }"
        for case in cases
    ]
    return '{\n  "ticks": 1,\n  "cases": [\n' + ",\n".join(blocks) + "\n  ]\n}\n"


def main():
    for name, sample in SAMPLES.items():
        folder = OUT / name
        folder.mkdir(parents=True, exist_ok=True)
        cases = sample.cases()
        (folder / "circuit.json").write_text(sample.build(), encoding="utf-8")
        (folder / "check.json").write_text(dump_check(cases), encoding="utf-8")
        print(f"{folder.relative_to(OUT.parents[3])}: {len(cases)} cases")


if __name__ == "__main__":
    main()
