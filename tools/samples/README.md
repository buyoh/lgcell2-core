# 大規模サンプル（電卓・ライフゲーム）

動作確認用の大きな回路を、論理式から生成する Python スクリプト（標準ライブラリだけを使う）。

| ファイル | 役割 |
|---|---|
| `builder.py` | 論理式 → セルの配置 → 回路 JSON。遅延（即時 / 1 tick）の想定違いを検出する |
| `calculator.py` | 8 桁の整数電卓。回路・コンソール・入出力ケース |
| `life.py` | 16×16 トーラスのライフゲーム。回路・コンソール・入出力ケース |
| `scenario.py` | コンソールから操作するシナリオと、期待する出力（JSON Lines） |
| `generate.py` | `resources/tests/simulation/example/{calculator,life_game}/` と `resources/tests/scenario/{calculator_keys,life_glider}/` に書き出す |
| `play.py` | CLI のシナリオモード（[scenario.md](../../docs/spec/scenario.md)）で動かし、画面を文字で表示する |

配置図と動作の説明は、`calculator.py` と `life.py` の先頭にある。各ファイルは「部品の定義 → ルート → コンソール → 入出力ケース」の順に並ぶ。
ケースとシナリオの期待値は、回路を使わない参照モデル（`calculator.evaluate`・`life.step`）で計算する。

| サンプル | ルートのセル | 展開後のセル | 展開後のワイヤ | インスタンス | ケース |
|---|---|---|---|---|---|
| 電卓 | 1,265 | 3,917 | 7,876 | 187 | 39 |
| ライフゲーム | 1,075 | 21,043 | 45,104 | 1,296 | 24 |

## 使い方

```bash
python3 tools/samples/generate.py                    # 回路・ケース・シナリオを作り直す
cargo test --test circuit_tests -- calculator life_  # ケースとシナリオを実行する

cargo build --release
python3 tools/samples/play.py calculator "12+34*5="
python3 tools/samples/play.py life_game glider 8
```

`circuit.json`・`check.json`・`scenario.json`・`expected.jsonl` は生成物なので、直接編集せず、スクリプトを直して作り直す。
