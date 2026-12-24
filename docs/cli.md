# コマンドライン（`lgcell2`）

回路 JSON を読み込み、指定した tick 数だけシミュレーションして結果を JSON で出力します。

## 起動方法

```bash
lgcell2 [FILE] [-t <N> | --ticks <N>] [-v | --view] [--error-format <human|json>]
```

| 引数 | 説明 |
|---|---|
| `FILE` | 回路 JSON ファイル（[spec/circuit-json.md](spec/circuit-json.md)）。省略すると標準入力から読み込む |
| `-t`, `--ticks <N>` | 実行する tick 数。既定値 100 |
| `-v`, `--view` | ビューモードで起動する（[view-mode.md](view-mode.md)）。`--ticks` とは併用できない |
| `--error-format <human\|json>` | エラーの出力形式（[エラー](#エラー)）。既定値 `human` |

ビルド: `cargo build --release`（`cli` feature はデフォルトで有効）

## 出力

標準出力に、シミュレーション結果を整形済み JSON で出力します。形式は [spec/circuit-json.md の「シミュレーション出力」](spec/circuit-json.md#シミュレーション出力) を参照してください。

- `ticks` の要素数は `--ticks` の値と同じです。`tick` は 0 から N-1（[tick 番号](index.md#tick-の数え方)）です。`--ticks 0` なら `ticks` は空配列です
- 各要素の `cells` には回路の全セルが含まれます。キーは文字列 `"x,y"` の辞書順に並びます（`"10,0"` が `"2,0"` より前）
- tester の検証結果は出力されません
- 経過時間を進めないので、clock（[circuit-json.md](spec/circuit-json.md#clock)）は `false` のままです（実時間で動かすにはビューモード `--view` を使います）
- 結果は tick ごとに書き出します（全 tick をメモリに溜めません）。メモリ使用量は tick 数によらず回路の大きさで決まり、tick 数に上限はありません。大きな tick 数でも `| head` などで途中から読み捨てられます

## エラー

次の場合は、標準エラー出力にエラーを 1 行出して終了コード 1 で終了します。

| 原因 | コード | メッセージの例 |
|---|---|---|
| ファイル・標準入力の読み込みに失敗 | `io` | `failed to read circuit.json: No such file or directory (os error 2)`（標準入力なら `failed to read standard input: ...`） |
| 標準出力への書き込みに失敗 | `io` | `failed to write output: No space left on device (os error 28)` |
| JSON の解析・回路の検証に失敗 | [spec/circuit-json.md の「制約とエラー」](spec/circuit-json.md#制約とエラー) を参照 | 同左 |
| `--ticks` と `--view` を同時に指定 | `invalid-arguments` | `--ticks and --view cannot be used together` |
| `--view` で `modules` を含む回路を指定、ビューモードの端末操作に失敗 | `view` | `view mode does not support circuits with sub-circuit modules` |
| 出力 JSON の生成に失敗 | `output` | serde_json のメッセージ |

出力形式は `--error-format` で選びます。

- `human`（既定）: `error[<code>]: <message>`

  ```text
  error[self-loop]: self-loop wire is not allowed: src=(0, 0), dst=(0, 0)
  ```

- `json`: [構造化されたエラー情報](spec/circuit-json.md#構造化されたエラー情報) を 1 行の JSON で出力します（エディタ連携用）

  ```json
  {"code":"self-loop","message":"in sub-circuit 'bad': self-loop wire is not allowed: src=(1, 0), dst=(1, 0)","sub_circuit_path":["bad"],"pos":[1,0],"line":null,"column":null,"console_name":null,"console_component_index":null}
  ```

出力の読み手が先に終了した場合（`lgcell2 ... | head -1` など、broken pipe）は、エラーを出さずに終了コード 0 で終了します。

標準エラー出力に書き込めない場合（`2>&-` で閉じている場合など）も、終了コードは 1 です（エラーの 1 行は出力されません）。

引数の書式誤り（未知のオプション、`--ticks` に数値以外など）は clap が検出し、終了コード 2 で終了します。この場合は `--error-format` に関わらず clap の形式で出力します。

## 例

`not.json`（generator で入力を与えた NOT ゲート）:

```json
{
  "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
  "components": [{ "type": "generator", "target": [0, 0], "pattern": "01" }]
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
