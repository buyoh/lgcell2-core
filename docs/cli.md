# コマンドライン（`lgcell2`）

回路 JSON を読み込み、指定した tick 数だけシミュレーションして結果を JSON で出力します。

## 起動方法

```bash
lgcell2 [FILE] [-t <N> | --ticks <N>] [-v | --view]
```

| 引数 | 説明 |
|---|---|
| `FILE` | 回路 JSON ファイル（[spec/circuit-json.md](spec/circuit-json.md)）。省略すると標準入力から読み込む |
| `-t`, `--ticks <N>` | 実行する tick 数。既定値 100 |
| `-v`, `--view` | ビューモードで起動する（[view-mode.md](view-mode.md)）。`--ticks` とは併用できない |

ビルド: `cargo build --release`（`cli` feature はデフォルトで有効）

## 出力

標準出力に、シミュレーション結果を整形済み JSON で出力します。形式は [spec/circuit-json.md の「シミュレーション出力」](spec/circuit-json.md#シミュレーション出力) を参照してください。

- `ticks` の要素数は `--ticks` の値と同じです。`tick` は 0 から N-1（[tick 番号](index.md#tick-の数え方)）です。`--ticks 0` なら `ticks` は空配列です
- 各要素の `cells` には回路の全セルが含まれます。キーは文字列 `"x,y"` の辞書順に並びます（`"10,0"` が `"2,0"` より前）
- tester の検証結果は出力されません

## エラー

次の場合は、標準エラー出力にメッセージを出して終了コード 1 で終了します。

| 原因 | メッセージの例 |
|---|---|
| ファイル・標準入力の読み込みに失敗 | OS のエラーメッセージ |
| JSON の解析・回路の検証に失敗 | [spec/circuit-json.md の「制約とエラー」](spec/circuit-json.md#制約とエラー) を参照 |
| `--ticks` と `--view` を同時に指定 | `--ticks and --view cannot be used together` |
| `--view` で `modules` を含む回路を指定 | `view mode does not support circuits with sub-circuit modules` |

引数の書式誤り（未知のオプション、`--ticks` に数値以外など）は clap が検出し、終了コード 2 で終了します。

## 例

`not.json`（generator で入力を与えた NOT ゲート）:

```json
{
  "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
  "input": [{ "type": "generator", "target": [0, 0], "pattern": "01" }]
}
```

```bash
lgcell2 --ticks 3 not.json
```

```json
{
  "ticks": [
    {
      "tick": 0,
      "cells": {
        "0,0": 0,
        "1,0": 1
      }
    },
    {
      "tick": 1,
      "cells": {
        "0,0": 1,
        "1,0": 0
      }
    },
    {
      "tick": 2,
      "cells": {
        "0,0": 1,
        "1,0": 0
      }
    }
  ]
}
```

`pattern` は `"01"` で `loop` を省略しているので、tick 2 以降の入力は最後の値 `1` のままです。
