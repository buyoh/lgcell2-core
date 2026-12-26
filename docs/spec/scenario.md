# シナリオの仕様

シナリオは、回路に与える操作の列（いつ・どのボタンを押すか、どのセルに値を設定するか）、期待値、観測するセルを書いた JSON です。`lgcell2 [FILE] --scenario <SCENARIO>`（[cli.md](../cli.md#シナリオモード)）が実行し、結果を JSON Lines（1 行 1 レコード）で標準出力に書きます。テストのスクリプトや CI など、プログラムから使うことを想定しています。

- 回路はシナリオに含めません。1 つの回路に複数のシナリオを当てられます
- 未知のフィールドはエラーです（回路 JSON と違い、無視しません）
- 以下の表でオブジェクトとしている値は、必ずオブジェクトで書いてください。配列など、ほかの形での記述は、読み込めても互換性の対象外です
- 参照の書き方は回路 JSON と同じです。`instance` はインスタンスパス（[sub-circuit.md の「インスタンス名とインスタンスパス」](sub-circuit.md#インスタンス名とインスタンスパス)。省略・空文字列ならルート回路）、`target` は `[x, y]`（インスタンスを指したときは、その定義のローカル座標）です

## シナリオ JSON

```json
{
  "ticks": 20,
  "tick_duration_ms": 0,
  "seed": 0,
  "events": [
    { "tick": 0, "type": "set_cell", "instance": "reg", "target": [1, 0], "value": true },
    { "tick": 2, "type": "press", "target": [0, 1] },
    { "tick": 3, "type": "release", "target": [0, 1] },
    { "tick": 5, "type": "press", "console": "input", "index": 0 },
    { "tick": 0, "type": "force", "instance": "calc/rng", "target": [0, 0], "value": true },
    { "tick": 10, "type": "force", "instance": "calc/rng", "target": [0, 0], "value": null }
  ],
  "expect": [
    { "tick": 5, "target": [3, 0], "value": true },
    { "instance": "calc", "target": [1, 2], "value": false }
  ],
  "observe": {
    "mode": "changes",
    "cells": [
      { "region": { "min": [0, 0], "max": [10, 5] } },
      { "instance": "calc", "target": [1, 2] }
    ]
  }
}
```

### ルート

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `ticks` | `u64` | はい | 実行する tick 数。0 も可 |
| `tick_duration_ms` | `u64` | いいえ | 1 tick ごとに進める経過時間（ミリ秒。[clock](circuit-json.md#clock) 用）。既定値 0（clock は `false` のまま）。tick `k` の開始時の経過時間は `k × tick_duration_ms` |
| `seed` | `u64` | いいえ | rand_in のシード。既定値 0（[rand_in](circuit-json.md#rand_in)） |
| `events` | `Event[]` | いいえ | 操作の列。既定値 `[]` |
| `expect` | `Expect[]` | いいえ | 期待値。既定値 `[]` |
| `observe` | `Observe` | いいえ | 出力する値の選び方。既定値は `{ "mode": "changes" }`（ルートの全セル） |

### Event

`type` で種類を区別します。`tick` はすべてに必須で、範囲は `0 ≤ tick < max(ticks, 1)` です（範囲外はエラー `scenario-tick-out-of-range`）。tick 0 のイベントは `ticks` が 0 でも書けます（初期状態の設定に使う。`set_cell` は初期状態に反映され、`press` / `force` など tick の開始時に効くものは効く tick がないので状態を変えない）。

**適用の時点**: `tick` が `t` のイベントは、tick `t − 1` の完了（と経過時間の前進）の後、tick `t` の開始前に適用します（`t = 0` なら最初の tick の前）。同じ `tick` のイベントは配列の順に適用します。配列が `tick` の順に並んでいる必要はありません。

| `type` | フィールド | 挙動 |
|---|---|---|
| `press` | 参照（下記）。ボタンを指す | GUI でボタンを押したのと同じ。toggle: 現在の値を反転して設定、pulse: `true` を設定（1 tick で `false` に戻る）、push: `true` を設定 |
| `release` | 参照。ボタンを指す | GUI でボタンを離したのと同じ。push: `false` を設定、toggle・pulse: 何もしない |
| `set_button` | 参照、`value: bool`。ボタンを指す | ボタンの値をそのまま設定する（WASM の `setInteractiveInput` と同じ） |
| `set_cell` | `instance`（省略可）、`target`、`value: bool` | セルの値を設定する（WASM の `setCell` と同じ規則。インスタンスの中も可）。外部駆動セルの値は、その tick の開始時に入力コンポーネントの値で上書きされる |
| `force` | `instance`（省略可）、`target`、`value: bool \| null`（**必須**。キーの省略はエラー） | 入力コンポーネント（generator・ボタン・rand_in・clock）の出力を `value` に固定する。`null` で解除する。tick `t` の開始時から効く |

ボタンを指す参照（`press` / `release` / `set_button`）は、次のどちらかで書きます（両方を書く・どちらも書かない・`console` と `index` の片方だけ・`console` と `instance` の併用、はエラー `scenario-invalid-ref`）。

| 書き方 | フィールド | 説明 |
|---|---|---|
| 回路のボタン | `instance`（省略可）、`target` | 回路のボタンの target（コンソールの `button` 部品と同じ指し方） |
| コンソールボタン | `console`（コンソール名）、`index`（`components` の 0 始まりの添字） | コンソールの `button` 部品が指すボタン。コンソールの配線（どの部品がどのボタンを押すか）まで含めて確かめられる |

### Expect

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `tick` | `u64` | いいえ | 検証する tick 番号（`0 ≤ tick < ticks`）。省略すると最後の tick（`ticks − 1`）。`ticks` が 0 のときは初期状態（tick 0 のイベント適用後）を検証する（不一致のレコードの `tick` は `null`） |
| `instance` | `string` | いいえ | インスタンスパス。省略・空文字列ならルート |
| `target` | `[i32, i32]` | はい | 検証するセル |
| `value` | `bool` | はい | 期待値 |

tick `t` の完了時点の値を比べます（tester と同じ時点）。回路の tester も常に検証します。

### Observe

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `mode` | `string` | いいえ | `"changes"`（既定）/ `"all"` / `"final"` / `"none"`。[出力](#出力json-lines)を参照 |
| `cells` | `CellSelector[]` | いいえ | 観測するセル。省略するとルートの全セル。空配列なら観測するセルなし |

`CellSelector` は次のどちらかです。

| 形 | 説明 |
|---|---|
| `{ "region": { "min": [x, y], "max": [x, y] } }` | ルート回路の矩形（含む-含む）の中にあるセル。セルがない領域や、`min` が `max` より大きい領域は 0 個 |
| `{ "instance": "...", "target": [x, y] }` | 1 つのセル（`instance` は省略可）。セルがなければエラー `scenario-unknown-cell` |

観測するセルの順は、セレクタの順に、`region` はその中を処理順（`(x, y)` の辞書順）に並べます。同じセル（インスタンスパスと座標が同じ指定）が 2 回現れたら最初だけを残します。

## 出力（JSON Lines）

標準出力に、1 行 1 つの JSON オブジェクトを書きます。`type` でレコードを区別します。値は `0` / `1`（通常モードの出力と同じ）です。

```jsonl
{"type":"header","format":1,"ticks":20,"seed":0,"cells":[{"instance":"","target":[0,0]},{"instance":"calc","target":[1,2]}]}
{"type":"initial","values":[0,0]}
{"type":"tick","tick":2,"changes":[[0,1]]}
{"type":"mismatch","source":"expect","instance":"","target":[3,0],"tick":5,"expected":1,"actual":0}
{"type":"tick","tick":7,"changes":[[0,0],[1,1]]}
{"type":"summary","ticks":20,"passed":false,"tester_mismatches":0,"expect_mismatches":1}
```

| `type` | フィールド | いつ出すか |
|---|---|---|
| `header` | `format`（出力形式の版。今は `1`）、`ticks`、`seed`、`cells`（観測するセルの一覧。以降のレコードの添字はこの配列の添字） | 最初に 1 回 |
| `initial` | `values`（`cells` の順の値） | `mode` が `changes` / `all` のとき、`header` の直後に 1 回。tick 0 のイベントの適用後の状態（`set_cell` は反映済み。`press` / `force` などは tick 0 の開始時に効くのでまだ反映されない） |
| `tick` | `tick`（tick 番号）と、`values`（`all`・`final`）または `changes`（`changes`。`[添字, 値]` の配列。直前に出した状態から変わったセルだけを、添字の昇順に並べる） | `all`: 毎 tick。`changes`: 変わったセルがある tick だけ。`final`: 最後の状態を 1 回だけ（`ticks` が 0 なら `tick` を `null` にして初期状態を出す。`final` は必ず `tick` レコードを 1 つ出す）。`none`: 出さない |
| `mismatch` | `source`（`"tester"` / `"expect"`）、`instance`、`target`、`tick`（`ticks` が 0 の期待値は `null`）、`expected`、`actual` | 不一致があった tick の `tick` レコードの後（その tick の `tick` レコードを出さない場合も同じ位置）。どの `mode` でも出す。同じ tick では tester（回路の `components` の順）→ 期待値（`expect` の順） |
| `summary` | `ticks`、`passed`（不一致が 0 か）、`tester_mismatches`、`expect_mismatches`（件数） | 最後に 1 回 |

- 終了コードは、`passed` が `true` なら 0、`false` なら 3 です。シナリオの誤り（参照の解決の失敗など）は実行前に検出し、何も出力せずに標準エラーにエラーを出して終了コード 1 で終了します
- `changes` の比較の基準は「直前に出した状態」（最初は `initial`）です。`initial` に `changes` を順に当てると、各 tick の値を復元できます
- 不一致のレコードはすべて出します（件数の上限はありません）。`summary` の件数は出したレコードの数と一致します
- 書き出しの途中で読み手が終了した（broken pipe）場合は、以降の書き出しを捨てて実行と検証を最後まで続け、終了コードは `passed` で決めます（0 または 3）。通常モード（終了コード 0）とは扱いが違います

## シナリオのエラー

すべてコード付きで、`--error-format`（[cli.md](../cli.md#エラー)）に従って標準エラーに 1 行出します。

- 場所（`events[3]`、`expect[1]`、`observe.cells[0]`）はメッセージに含め、`--error-format json` では [`scenario_location`](circuit-json.md#構造化されたエラー情報) にも入れます
- `pos` には、参照がルート（`instance` が空）のときだけ `target` を入れます。インスタンスの中を指すときは `null` です（インスタンスパスはメッセージに含めます）

| コード | 原因 |
|---|---|
| `io` | シナリオファイルの読み込みの失敗 |
| `scenario-json` | シナリオ JSON の構文・型の誤り、未知のフィールド、必須フィールドの欠落（`force` の `value` を含む）。`line` / `column` を持つ |
| `scenario-invalid-ref` | ボタンの参照の書き方の誤り（`target` と `console` の両方、どちらもない、`console` と `index` の片方だけ、`console` と `instance` の併用）。`line` / `column` は持たない |
| `scenario-tick-out-of-range` | イベント・期待値の `tick` が `ticks` 以上 |
| `scenario-unknown-instance` | インスタンスパスがどのインスタンスも指さない |
| `scenario-unknown-cell` | `set_cell` / `expect` / `observe.cells` のセルがない |
| `scenario-not-button` | `press` / `release` / `set_button` がボタンを指していない（コンソールの `index` の部品が `button` でない場合を含む） |
| `scenario-not-input` | `force` が入力コンポーネントの target を指していない |
| `scenario-unknown-console` | `console` の名前のコンソールがない、または `index` が部品の数以上 |
