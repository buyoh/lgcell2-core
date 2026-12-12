# 回路 JSON ファイル仕様

回路を定義する JSON ファイルのフォーマットを規定します。回路 JSON のスキーマ・制約・エラーの正本はこのドキュメントです。

## 概要

回路 JSON は、ワイヤ・入出力コンポーネント（generator / tester）・モジュールインスタンス・サブ回路定義で構成されます。

セルは明示的に定義しません。次の座標から自動的に登録されます。

- ワイヤの端点（`src` / `dst`）
- generator / tester の `target`
- モジュールの `input` / `output` ポート
- サブ回路定義の中では、`sub_input` / `sub_output`

サブ回路の概念と動作は [sub-circuit.md](sub-circuit.md) を参照してください。

## スキーマ

### ルートオブジェクト

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `wires` | `Wire[]` | はい | ワイヤ定義の配列 |
| `input` | `Input[]` | いいえ | 入力コンポーネント（generator）の配列。既定値 `[]` |
| `output` | `Output[]` | いいえ | 出力コンポーネント（tester）の配列。既定値 `[]` |
| `modules` | `Module[]` | いいえ | モジュールインスタンスの配列。既定値 `[]` |
| `subs` | `{ [name: string]: SubCircuit }` | いいえ | サブ回路定義のマップ（キー: サブ回路名）。既定値 `{}` |

注記: ルートの `input` / `output` はコンポーネントの配列、`modules[].input` / `output` はポート座標の配列です。同じ名前ですが意味が異なります。

### Wire オブジェクト

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `src` | `[i32, i32]` | はい | 入力元セルの座標 `[x, y]` |
| `dst` | `[i32, i32]` | はい | 出力先セルの座標 `[x, y]` |
| `kind` | `string` | はい | ワイヤの極性。`"positive"` または `"negative"` |

### Input オブジェクト（generator）

```json
{ "type": "generator", "target": [0, 0], "pattern": "0110", "loop": false }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `type` | `string` | はい | `"generator"` |
| `target` | `[i32, i32]` | はい | 値を書き込むセル |
| `pattern` | `string` | はい | `0` / `1` の並び。1 文字目が tick 0 の値 |
| `loop` | `bool` | いいえ | 既定値 `false` |

挙動:

- tick `t` の処理開始時に、target のセルへ `pattern[t]` を書き込みます（`loop: true` のときは `pattern[t mod len]`）
- `loop: false` で `t ≥ len` のときは、パターンの最後の値を出し続けます
- target は外部駆動セルです（[index.md](../index.md#セル値の合成)）

### Output オブジェクト（tester）

```json
{ "type": "tester", "target": [3, 0], "expected": "01x0", "loop": false }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `type` | `string` | はい | `"tester"` |
| `target` | `[i32, i32]` | はい | 検証するセル |
| `expected` | `string` | はい | `0` / `1` / `x` の並び。`x` は「その tick は検証しない」 |
| `loop` | `bool` | いいえ | 既定値 `false` |

挙動:

- tick `t` の完了時点の target の値を `expected[t]` と比較します（`loop: true` のときは `expected[t mod len]`）
- `loop: false` で `t ≥ len` のときは検証しません
- 検証結果は CLI の JSON 出力にも WASM の出力にも**含まれません**。ライブラリ API の `Simulator::run_with_verification` と、`resources/tests` のテストハーネスだけが使います

### Module オブジェクト

サブ回路定義を親回路に配置したもの（モジュールインスタンス）です。

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `type` | `string` | はい | 現在は `"sub"` のみ |
| `sub_circuit` | `string` | はい | 参照するサブ回路名（`subs` のキー） |
| `input` | `[i32, i32][]` | はい | 親回路側の入力ポート座標 |
| `output` | `[i32, i32][]` | はい | 親回路側の出力ポート座標 |

### SubCircuit オブジェクト（`subs.<name>`）

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `wires` | `Wire[]` | はい | サブ回路内部のワイヤ |
| `sub_input` | `[i32, i32][]` | はい | サブ回路内部の入力ポート座標 |
| `sub_output` | `[i32, i32][]` | はい | サブ回路内部の出力ポート座標 |
| `modules` | `Module[]` | いいえ | ネストされたモジュールインスタンス。既定値 `[]` |

サブ回路定義は `input` / `output`（generator / tester）を持てません。

### kind の値

| 値 | 説明 |
|---|---|
| `"positive"` | 入力元の値をそのまま伝搬する |
| `"negative"` | 入力元の値を反転して伝搬する |

### 未知のフィールド

- すべてのオブジェクトで、表にないフィールドは無視されます（エラーになりません）
- **注意**: フィールド名を打ち間違えた場合も無視されます。省略可能なフィールド（`input`、`loop` など）を打ち間違えると、既定値が使われ、エラーにならないまま意図と違う動作になります
- **注意**: 旧形式の `generators` / `testers` は無視され、入力・出力のない回路として動きます。`input` / `output` に移行してください
- サブ回路定義（`subs.<name>`）に `input` / `output` を書いても無視されます

## 制約とエラー

回路 JSON は以下の制約を満たす必要があります。違反した場合はエラーになります。

- **コード**は、エラーを判別するための安定した文字列です（kebab-case）。互換性の対象で、variant 名やメッセージが変わっても変えません。Rust では `code()`、CLI では `error[<code>]`（[cli.md](../cli.md#エラー)）、WASM では throw される値の `code` プロパティ（[wasm-build.md](../wasm-build.md#エラー)）で得られます
- **エラー種別**は Rust の variant 名です（`ParseError::` / `CircuitError::` / `FormatError::` を省略）。コードと違い、互換性の対象ではありません
- **メッセージ形式**の `<pos>` は `(x, y)` 形式の座標、`<name>` などはその他の可変部分です
- `subs.<name>` の中で見つかったエラーは、`CircularDependency` と JSON の構文・スキーマエラー（`Json`）を除き、すべて `InSubCircuit { name, source }` に包まれ、メッセージの先頭に `in sub-circuit '<name>': ` が付きます。表のエラー種別は、包まれる前（`source` 側）の種別です。Rust からは `ParseError::innermost()` で取り出せます。コードも内側のエラーのものになり、定義名は構造化されたエラー情報の `sub_circuit_path` に入ります

### 構造化されたエラー情報

Rust の `ParseError::info()` / `SimulationError::info()` は、次の情報（`ErrorInfo`）を返します。CLI の `--error-format json` の出力と、WASM で throw される値も同じフィールドを持ちます。

| フィールド | 型 | 説明 |
|---|---|---|
| `code` | 文字列 | コード（下表） |
| `message` | 文字列 | メッセージ（`Display` と同じ。文言は互換性の対象外） |
| `sub_circuit_path` | 文字列の配列 | エラーが見つかったサブ回路定義名を外側から並べたもの。トップレベルなら空配列 |
| `pos` | `[x, y]` または `null` | 関係するセル。下表のメッセージ形式に `<pos>` を含むエラーで設定され、ワイヤのエラーは `src` です。`sub_circuit_path` が空でなければ、最も内側の定義の座標系の値です |
| `line` / `column` | 数値または `null` | `json` エラーの位置（serde_json の値）。`line` は 1 始まりの行、`column` は行頭からの**バイト数**で、ファイル末尾のエラーでは 0 になることがあります |

シミュレーション中のエラーとして、存在しないセルを指定した場合の `unknown-cell`（`SimulationError::UnknownCell`。`pos` はそのセル）があります。

### JSON の構文・スキーマ

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| JSON として不正、必須フィールドの欠落、型の不一致 | `json` | `Json` | serde_json のメッセージ |
| `input[].type` / `output[].type` が未知の値、または `type` がない | `json` | `Json` | `` unknown variant `<type>`, expected ... `` / `` missing field `type` `` |
| `kind` が `positive` / `negative` 以外 | `invalid-wire-kind` | `InvalidWireKind` | `wire kind must be positive or negative: <kind>` |

未知のフィールドはエラーになりません（[未知のフィールド](#未知のフィールド)）。

`input` / `output` の `type` は serde のタグ付き enum で判定するため `Json` エラーになります。`modules[].type` だけが専用のエラー（`UnknownModuleType`）を持つのは、WASM の型付き入力（`WasmModuleInput`）が `type` を文字列で受け取り、serde を通らずに検証するためです。

### ワイヤ

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| `src` と `dst` が同じ（self-loop） | `self-loop` | `SelfLoop` | `self-loop wire is not allowed: src=<pos>, dst=<pos>` |
| 同じ `(src, dst)` のワイヤが複数（`kind` を問わない） | `duplicate-wire` | `DuplicateWire` | `duplicate wire is not allowed: src=<pos>, dst=<pos>` |

### 入出力コンポーネント（generator / tester）

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| generator target に入力ワイヤがある | `input-target-has-incoming-wires` | `InputTargetHasIncomingWires` | `input target <pos> must not have incoming wires` |
| generator target の重複 | `duplicate-input-target` | `DuplicateInputTarget` | `duplicate input target is not allowed: <pos>` |
| generator `pattern` が空 | `empty-generator-pattern` | `EmptyGeneratorPattern` | `generator pattern must not be empty: <pos>` |
| generator `pattern` に `0` / `1` 以外 | `invalid-pattern-char` | `InvalidPatternChar` | `invalid pattern character: '<c>' (expected '0' or '1')` |
| tester target の重複 | `duplicate-output-target` | `DuplicateOutputTarget` | `duplicate output target is not allowed: <pos>` |
| tester `expected` が空 | `empty-tester-pattern` | `EmptyTesterPattern` | `tester expected pattern must not be empty: <pos>` |
| tester `expected` に `0` / `1` / `x` 以外 | `invalid-expected-pattern-char` | `InvalidExpectedPatternChar` | `invalid expected pattern character: '<c>' (expected '0', '1', or 'x')` |

### サブ回路の参照

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| `modules[].type` が `"sub"` 以外 | `unknown-module-type` | `UnknownModuleType` | `unknown module type: <type> (expected "sub")` |
| `modules[].sub_circuit` がない | `missing-sub-circuit-field` | `MissingSubCircuitField` | `module of type "sub" requires sub_circuit field` |
| `sub_circuit` が `subs` にない | `sub-circuit-not-found` | `SubCircuitNotFound` | `sub-circuit not found: <name>` |
| `subs` 間の参照が循環する | `circular-dependency` | `CircularDependency` | `circular dependency detected in sub-circuits: <a> -> <b> -> <a>` |
| `modules[].input` の要素数 ≠ `sub_input` の要素数 | `sub-input-count-mismatch` | `SubInputCountMismatch` | `sub_input count mismatch: expected <n>, got <m>` |
| `modules[].output` の要素数 ≠ `sub_output` の要素数 | `sub-output-count-mismatch` | `SubOutputCountMismatch` | `sub_output count mismatch: expected <n>, got <m>` |

`modules[].sub_circuit` を打ち間違えた場合（`sub_circut` など）は、未知のフィールドとして無視されるため `MissingSubCircuitField` になります。循環エラーには、循環している経路だけが列挙されます。

### ポート配置

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| `modules[].input` / `output`、`sub_input` / `sub_output` のそれぞれが「全要素が同一 x、かつ配列順に y が 1 ずつ増加する」列でない（降順や重複も違反。空配列は違反しない） | `port-column-invalid` | `InvalidPortColumn` | `port column constraint violated at <pos>: ports must share same x and have y ascending by 1 in array order` |
| input・output がどちらも空でなく、モジュールの output 列の x ≤ input 列の x | `module-output-before-input` | `ModuleOutputBeforeInput` | `module output column x (<out_x>) must be greater than module input column x (<in_x>)` |
| sub_input・sub_output がどちらも空でなく、`sub_output` 列の x ≤ `sub_input` 列の x | `sub-output-before-sub-input` | `SubOutputBeforeSubInput` | `sub_output column x (<out_x>) must be greater than sub_input column x (<in_x>)` |

| サブ回路定義の中のセル（定義自身の `sub_input` / `sub_output` 以外。ワイヤの端点と、定義の中に置いたモジュールのポートセルを含む）が、辞書順で「すべての `sub_input` より後ろ、すべての `sub_output` より前」にない（帯制約。ポート配列が空の側の境界は課さない） | `sub-cell-outside-band` | `SubCellOutsideBand` | `cell <pos> in sub-circuit must lie after all sub_input ports and before all sub_output ports (lexicographic order)` |

`InvalidPortColumn` の `<pos>` は、最初に規則を破ったポートです。`SubCellOutsideBand` の `<pos>` は、違反したセルのうち辞書順で最小のもの（定義のローカル座標）です。帯制約の理由は [sub-circuit.md の「帯制約」](sub-circuit.md#帯制約band-constraint) を参照してください。

### モジュールのポートセル

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| モジュール出力セルに入力ワイヤがある | `module-output-has-incoming-wires` | `ModuleOutputHasIncomingWires` | `module output <pos> must not have incoming wires` |
| モジュール出力セルが generator target と重なる | `module-output-is-input-target` | `ModuleOutputIsInputTarget` | `module output <pos> must not be an input component target` |
| モジュール出力セルが複数モジュール間で重複 | `duplicate-module-output` | `DuplicateModuleOutput` | `duplicate module output: <pos>` |
| `sub_input` にサブ回路内から入力ワイヤがある | `sub-input-has-incoming-wires` | `SubInputHasIncomingWires` | `sub_input <pos> must not have incoming wires within sub-circuit` |
| モジュールの `input` または `output` が空（ポート配列が空の定義をインスタンス化した）。定義だけなら空でもよい | `module-port-empty` | `ModulePortEmpty` | `module input and output ports must both be non-empty` |

`WireSrcNotFound` / `WireDstNotFound` と `PortCellNotFound`（コード `port-cell-not-found`、定義ポートのセルが定義の本体にない）は内部 API（`Circuit::new`、`SubCircuitDef::new` 等）専用です。回路 JSON ではセルがワイヤ端点とポートから推論されるため発生しません。

### 展開サイズの上限

サブ回路をすべてインライン展開した後の規模に上限があります。同じ定義を倍々に重ねると、小さな JSON から巨大な回路を作れるためです。

| 項目 | 上限 | 数え方 |
|---|---|---|
| 展開セル数 | 1,000,000 | 本体のセル数（モジュールのポートセルを含む）＋ 各モジュールの定義の展開セル数 − 定義のポート数（定義のポートはモジュールのポートと同じセル） |
| 展開後のワイヤ数 | 4,000,000 | 本体のワイヤ数 ＋ 各モジュールの定義の展開後のワイヤ数 |
| インスタンス数 | 1,000,000 | 各モジュールについて 1 ＋ その定義の中のインスタンス数 |
| ネストの深さ | 64 | モジュールを含まない本体は 0、含む本体は 1 ＋ 定義のネストの深さの最大 |

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| 展開セル数・ワイヤ数・インスタンス数のいずれかが上限を超える（cells → wires → instances の順に判定し、最初に超えた項目を報告） | `expansion-limit-exceeded` | `ExpansionLimitExceeded` | `expanded <kind> count <actual> exceeds limit <limit>`（`<kind>` は `cells` / `wires` / `instances`） |
| ネストの深さが上限を超える | `nesting-depth-limit-exceeded` | `NestingDepthLimitExceeded` | `module nesting depth exceeds limit <limit>` |

- 定義は、1 回インスタンス化したときの規模（展開セル数・ワイヤ数は定義の本体の値、インスタンス数と深さは定義自身の分の 1 を加えた値）で判定し、`sub_circuit_path` は定義名になります。ルートは本体の値で判定し、`sub_circuit_path` は空です
- 上限値はビルド時の定数です。WASM API からは、より小さい上限を指定できます（[wasm-build.md](../wasm-build.md)）

### 検証の規則

- `subs` のすべての定義を、参照されているかどうかに関わらず検証します。未使用の定義に誤りがあっても全体がエラーになります。展開サイズの上限も、未使用の定義に課します
- 複数の違反がある場合に、どのエラーが報告されるかは規定しません（最初に見つかった 1 つだけを返します）
- エラーメッセージの文言は互換性の対象外です。プログラムで判別する場合はコードを使ってください
- `resources/tests/parse_error/*/expected.json` には、`code`（必須）、`sub_circuit_path`（省略時は空配列）、`pos`（`[x, y]`。省略時は検証しない）、`error_contains`（メッセージの固定部分、または具体値を含む部分文字列）を書きます

## 例

### 最小の例

NOT ゲート（入力を反転する回路）:

```json
{
  "wires": [
    { "src": [0, 0], "dst": [1, 0], "kind": "negative" }
  ]
}
```

セル `(0, 0)` の値を反転してセル `(1, 0)` に伝搬します。セル `(0, 0)` と `(1, 0)` はワイヤ端点から自動的に生成されます。

### NAND ゲートの例

```json
{
  "wires": [
    { "src": [0, 0], "dst": [2, 0], "kind": "negative" },
    { "src": [1, 0], "dst": [2, 0], "kind": "negative" }
  ]
}
```

セル `(0, 0)` と `(1, 0)` を入力、`(2, 0)` を出力とする NAND ゲートです。2 本の Negative ワイヤの伝搬値が OR 合成されることで NAND 演算を実現します。

### 半加算器の例

```json
{
  "wires": [
    { "src": [0, 0], "dst": [1, 0], "kind": "positive" },
    { "src": [0, 1], "dst": [1, 0], "kind": "positive" },
    { "src": [0, 0], "dst": [1, 1], "kind": "negative" },
    { "src": [0, 1], "dst": [1, 1], "kind": "negative" },
    { "src": [1, 0], "dst": [2, 0], "kind": "negative" },
    { "src": [1, 1], "dst": [2, 0], "kind": "negative" },
    { "src": [2, 0], "dst": [3, 0], "kind": "negative" },
    { "src": [0, 0], "dst": [2, 1], "kind": "negative" },
    { "src": [0, 1], "dst": [2, 1], "kind": "negative" },
    { "src": [2, 1], "dst": [3, 1], "kind": "negative" }
  ]
}
```

入力セル `(0, 0)` と `(0, 1)` から、和 `sum` をセル `(3, 0)` に、桁上げ `carry` をセル `(3, 1)` に出力する半加算器です。

### generator・tester の例

```json
{
  "wires": [
    { "src": [0, 0], "dst": [1, 0], "kind": "negative" }
  ],
  "input": [
    { "type": "generator", "target": [0, 0], "pattern": "01" }
  ],
  "output": [
    { "type": "tester", "target": [1, 0], "expected": "10" }
  ]
}
```

NOT ゲートの入力に generator で `0, 1` を与え、出力が `1, 0` になることを tester で検証します。`loop` を省略しているので、tick 2 以降の入力は最後の値 `1` のままで、tester は検証しません。

### サブ回路を含む例

```json
{
  "wires": [
    { "src": [0, 0], "dst": [2, 0], "kind": "positive" }
  ],
  "modules": [
    {
      "type": "sub",
      "sub_circuit": "inverter",
      "input": [[2, 0]],
      "output": [[3, 0]]
    }
  ],
  "subs": {
    "inverter": {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "negative" }
      ],
      "sub_input": [[0, 0]],
      "sub_output": [[1, 0]],
      "modules": []
    }
  }
}
```

その他の例は [sub-circuit.md](sub-circuit.md#使用例) を参照してください。

## シミュレーション出力

CLI の通常モード（[cli.md](../cli.md)）と、WASM の旧 API `simulate`（[wasm-build.md](../wasm-build.md)）は、シミュレーション結果を次の JSON で返します。

```json
{ "ticks": [ { "tick": 0, "cells": { "0,0": 0, "1,0": 1 } } ] }
```

`ticks` 配列には、各 tick 完了時点の状態が格納されます。

| フィールド | 型 | 説明 |
|---|---|---|
| `tick` | `u64` | 完了した tick の tick 番号（0 始まり。[index.md](../index.md#tick-の数え方)） |
| `cells` | `object` | キーが `"x,y"`、値が `0` または `1` のセル状態 |

- 最初の tick 完了後の要素は `tick: 0` です
- `cells` には回路の全セルが含まれます。サブ回路内部のセルは含まれません
- tester の検証結果は含まれません
