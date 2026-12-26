# コマンドライン（`lgcell2`）

回路 JSON を読み込み、次のどれかのモードで実行します。

| モード | 内容 |
|---|---|
| 通常モード（既定） | 指定した tick 数だけシミュレーションし、全 tick のセルの値を JSON で出力する |
| [シナリオモード](#シナリオモード)（`--scenario`） | ボタンの操作などを与えて実行し、観測するセルの変化と検証の結果を JSON Lines で出力する |
| [診断モード](#診断モード)（`--inspect`） | シミュレーションはせず、遅延ワイヤと未知のフィールドの一覧を JSON で出力する |
| ビューモード（`--view`） | 端末に表示する（[view-mode.md](view-mode.md)） |

## 起動方法

```bash
lgcell2 [FILE] [-t <N> | --ticks <N>] [--verify] [--seed <N>]   # 通常モード
lgcell2 [FILE] --scenario <SCENARIO>                             # シナリオモード
lgcell2 [FILE] --inspect                                         # 診断モード
lgcell2 [FILE] -v | --view                                       # ビューモード
# 共通: [--strict] [--error-format <human|json>]
```

| 引数 | 説明 |
|---|---|
| `FILE` | 回路 JSON ファイル（[spec/circuit-json.md](spec/circuit-json.md)）。省略すると標準入力から読み込む |
| `-t`, `--ticks <N>` | 実行する tick 数。既定値 100（通常モードだけ） |
| `--verify` | tester を検証し、結果を出力に加える。不一致があれば終了コード 3（通常モードだけ） |
| `--seed <N>` | rand_in のシード（[circuit-json.md](spec/circuit-json.md#rand_in)）。既定値 0（通常モードだけ。シナリオではシナリオ JSON の `seed` で指定する） |
| `--scenario <SCENARIO>` | シナリオモードで実行する。`SCENARIO` はシナリオ JSON のファイル（[spec/scenario.md](spec/scenario.md)）。`-` なら標準入力から読み込む（`FILE` の指定が必要） |
| `--inspect` | 診断モードで実行する |
| `-v`, `--view` | ビューモードで起動する（[view-mode.md](view-mode.md)） |
| `--strict` | 回路 JSON に未知のフィールドがあれば、警告ではなくエラーにする（[未知のフィールドの警告](#未知のフィールドの警告)） |
| `--error-format <human\|json>` | エラーと警告の出力形式（[エラー](#エラー)）。既定値 `human` |

`--scenario`・`--inspect`・`--view` は、どれか 1 つだけ指定できます。通常モードだけの引数（`--ticks`・`--verify`・`--seed`）は、ほかのモードと併用できません。

ビルド: `cargo build --release`（`cli` feature はデフォルトで有効）

## 出力（通常モード）

標準出力に、シミュレーション結果を整形済み JSON で出力します。形式は [spec/circuit-json.md の「シミュレーション出力」](spec/circuit-json.md#シミュレーション出力) を参照してください。

- `ticks` の要素数は `--ticks` の値と同じです。`tick` は 0 から N-1（[tick 番号](index.md#tick-の数え方)）です。`--ticks 0` なら `ticks` は空配列です
- 各要素の `cells` には回路の全セルが含まれます。キーは文字列 `"x,y"` の辞書順に並びます（`"10,0"` が `"2,0"` より前）
- tester の検証結果は、`--verify` を指定したときだけ `verification` に出力します。不一致があれば、出力を最後まで書いてから終了コード 3 で終了します。不一致は全 tick の後にまとめて書くので、それまでメモリに溜めます。不一致が大量にありうるときは、tick ごとに書き出すシナリオモードを使ってください
- 経過時間を進めないので、clock（[circuit-json.md](spec/circuit-json.md#clock)）は `false` のままです（実時間で動かすにはビューモード `--view`、一定の速さで進めるにはシナリオの `tick_duration_ms` を使います）
- 結果は tick ごとに書き出します（全 tick をメモリに溜めません）。メモリ使用量は tick 数によらず回路の大きさで決まり、tick 数に上限はありません。大きな tick 数でも `| head` などで途中から読み捨てられます

## シナリオモード

`--scenario` で、ボタンの操作・セルの設定・入力の固定（操作の列）、期待値、観測するセルを書いたシナリオ JSON を与えて実行します。シナリオと出力の形式は [spec/scenario.md](spec/scenario.md) を参照してください。

```bash
lgcell2 calc.json --scenario press.json
# 最後の tick の値だけを得る
echo '{"ticks":1000,"observe":{"mode":"final"}}' | lgcell2 calc.json --scenario -
```

- 出力は JSON Lines（1 行 1 レコード）です。既定では、値が変わった tick の変わったセルだけを出します。観測するセルは `observe` で選べます（インスタンスの中のセルも可）
- 回路の tester とシナリオの期待値（`expect`）を必ず検証します。不一致があれば終了コード 3 で終了します

## 診断モード

`--inspect` は、回路の診断を 1 つの JSON で標準出力に出します。シミュレーションはしません。

```json
{
  "delayed_wires": [
    { "def": null, "src": [5, 0], "dst": [2, 0], "kind": "positive", "declared": null },
    { "def": "adder", "src": [3, 1], "dst": [1, 1], "kind": "negative", "declared": true }
  ],
  "unknown_fields": [{ "path": "$.componets" }]
}
```

| フィールド | 説明 |
|---|---|
| `delayed_wires` | 1 tick 遅延するワイヤ（[伝搬遅延](index.md#伝搬遅延)）の一覧。ルート、続いてモジュールから使われている定義（名前の順に 1 回ずつ）の順で、それぞれの中は `wires` の順 |
| `delayed_wires[].def` | ワイヤのある定義の名前。ルートなら `null`。定義の中のワイヤの座標は、定義のローカル座標 |
| `delayed_wires[].src` / `dst` / `kind` | 入力元・出力先の座標と極性。回路 JSON のワイヤの `s` / `d` / `k` に当たり、極性は `"positive"` / `"negative"` で表す |
| `delayed_wires[].declared` | ワイヤの `expect_delayed`（[circuit-json.md](spec/circuit-json.md#wire-オブジェクト)）。書かれていなければ `null`。意図した遅延に `true` を書いておけば、`null` のものだけを確かめればよくなる |
| `unknown_fields` | [未知のフィールド](#未知のフィールドの警告)の場所（`path`）の一覧。一覧を出力できたときは、標準エラー出力に警告を出さない。調べられなければ `null`（標準エラー出力に警告を出す） |

回路に誤りがあれば、ほかのモードと同じくエラーで終了します。`--strict` を指定して未知のフィールドがある場合も、一覧は出力せずにエラーで終了します。どちらの場合も、未知のフィールドは標準エラー出力に警告します。

## 終了コード

| コード | 意味 |
|---|---|
| 0 | 成功（検証したなら、すべて一致） |
| 1 | [エラー](#エラー)（読み込み・回路・シナリオ・出力の失敗） |
| 2 | 引数の書式誤り |
| 3 | 検証の不一致（シナリオモードの tester・期待値、通常モードの `--verify`） |

出力の読み手が先に終了した場合（`lgcell2 ... | head -1` など、broken pipe）は、エラーを出しません。通常モードは、そこで実行をやめて終了コード 0 で終了します（`--verify` を指定していて不一致があっても 0 です）。シナリオモードは、実行と検証を最後まで続け、その結果の終了コード（0 または 3）で終了します。出力を読み捨てつつ検証したいときは、シナリオモードを使ってください。

## エラー

次の場合は、標準エラー出力にエラーを 1 行出して終了コード 1 で終了します。

| 原因 | コード | メッセージの例 |
|---|---|---|
| 回路・シナリオのファイル、標準入力の読み込みに失敗 | `io` | `failed to read circuit.json: No such file or directory (os error 2)`（標準入力なら `failed to read standard input: ...`） |
| 標準出力への書き込みに失敗 | `io` | `failed to write output: No space left on device (os error 28)` |
| JSON の解析・回路の検証に失敗 | [spec/circuit-json.md の「制約とエラー」](spec/circuit-json.md#制約とエラー) を参照 | 同左 |
| シナリオの解析・参照の解決に失敗 | [spec/scenario.md の「シナリオのエラー」](spec/scenario.md#シナリオのエラー)（`scenario-*`）を参照 | `events[0]: (1, 1) is not a button` |
| `--strict` で、回路 JSON に未知のフィールドがある | `unknown-field` | `unknown field at $.componets (and 1 more)` |
| 引数の組み合わせの誤り | `invalid-arguments` | `--ticks cannot be used with --view`、`--scenario - requires FILE` |
| ビューモードの端末操作に失敗 | `view` | 端末操作のエラーのメッセージ |
| 出力 JSON の生成に失敗 | `output` | serde_json のメッセージ |

出力形式は `--error-format` で選びます。

- `human`（既定）: `error[<code>]: <message>`

  ```text
  error[self-loop]: self-loop wire is not allowed: src=(0, 0), dst=(0, 0)
  ```

- `json`: [構造化されたエラー情報](spec/circuit-json.md#構造化されたエラー情報) を 1 行の JSON で出力します（エディタ連携用）

  ```json
  {"code":"self-loop","message":"in sub-circuit 'bad': self-loop wire is not allowed: src=(1, 0), dst=(1, 0)","sub_circuit_path":["bad"],"pos":[1,0],"line":null,"column":null,"console_name":null,"console_component_index":null,"scenario_location":null}
  ```

標準エラー出力に書き込めない場合（`2>&-` で閉じている場合など）も、終了コードは 1 です（エラーの 1 行は出力されません）。

引数の書式誤り（未知のオプション、`--ticks` に数値以外など）は clap が検出し、終了コード 2 で終了します。この場合は `--error-format` に関わらず clap の形式で出力します。

### 未知のフィールドの警告

回路 JSON の未知のフィールドは無視されます（[circuit-json.md](spec/circuit-json.md#未知のフィールド)）が、フィールド名の打ち間違い（`componets` など）に気づけるよう、1 つごとに標準エラー出力へ警告を 1 行出します。警告は回路の解析の前に出すので、解析がエラーになる場合も、その前に出ます。形式は `--error-format` に従います。

- `human`: `warning[unknown-field]: unknown field at $.componets`
- `json`: エラーの行と違い、`severity` を持ちます

  ```json
  {"severity":"warning","code":"unknown-field","message":"unknown field at $.componets","path":"$.componets"}
  ```

`--strict` を指定すると、警告を出した後、回路を解析せずにエラー `unknown-field`（終了コード 1）で終了します。`path` は JSON の中の場所で、配列の要素は `[0]`、定義は `$.defs["adder"]` のように書きます。100 文字を超える名前は、後ろを `…` で省略します。

未知のフィールドの値が読めない（`1e999`、深すぎる入れ子など）ために調べられないときは、`cannot check for unknown fields: ...` と警告し（`path` は `null`）、`--strict` では同じメッセージのエラー `unknown-field` にします。

## 例

`not.json`（generator で入力を与えた NOT ゲート）:

```json
{
  "wires": [{ "s": [0, 0], "d": [1, 0], "k": "n" }],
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
