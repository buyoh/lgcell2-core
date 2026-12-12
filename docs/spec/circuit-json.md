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

- **エラー種別**は Rust の variant 名です（`ParseError::` / `CircuitError::` / `FormatError::` を省略）
- **メッセージ形式**の `<pos>` は `(x, y)` 形式の座標、`<name>` などはその他の可変部分です
- `subs.<name>` の中で見つかったエラーは、`CircularDependency` と JSON の構文・スキーマエラー（`Json`）を除き、すべて `InSubCircuit { name, source }` に包まれ、メッセージの先頭に `in sub-circuit '<name>': ` が付きます。表のエラー種別は、包まれる前（`source` 側）の種別です。Rust からは `ParseError::innermost()` で取り出せます

### JSON の構文・スキーマ

| 制約 | エラー種別 | メッセージ形式 |
|---|---|---|
| JSON として不正、必須フィールドの欠落、型の不一致 | `Json` | serde_json のメッセージ |
| `input[].type` / `output[].type` が未知の値、または `type` がない | `Json` | `` unknown variant `<type>`, expected ... `` / `` missing field `type` `` |
| `kind` が `positive` / `negative` 以外 | `InvalidWireKind` | `wire kind must be positive or negative: <kind>` |

未知のフィールドはエラーになりません（[未知のフィールド](#未知のフィールド)）。

`input` / `output` の `type` は serde のタグ付き enum で判定するため `Json` エラーになります。`modules[].type` だけが専用のエラー（`UnknownModuleType`）を持つのは、WASM の型付き入力（`WasmModuleInput`）が `type` を文字列で受け取り、serde を通らずに検証するためです。

### ワイヤ

| 制約 | エラー種別 | メッセージ形式 |
|---|---|---|
| `src` と `dst` が同じ（self-loop） | `SelfLoop` | `self-loop wire is not allowed: src=<pos>, dst=<pos>` |
| 同じ `(src, dst)` のワイヤが複数（`kind` を問わない） | `DuplicateWire` | `duplicate wire is not allowed: src=<pos>, dst=<pos>` |

### 入出力コンポーネント（generator / tester）

| 制約 | エラー種別 | メッセージ形式 |
|---|---|---|
| generator target に入力ワイヤがある | `InputTargetHasIncomingWires` | `input target <pos> must not have incoming wires` |
| generator target の重複 | `DuplicateInputTarget` | `duplicate input target is not allowed: <pos>` |
| generator `pattern` が空 | `EmptyGeneratorPattern` | `generator pattern must not be empty: <pos>` |
| generator `pattern` に `0` / `1` 以外 | `InvalidPatternChar` | `invalid pattern character: '<c>' (expected '0' or '1')` |
| tester target の重複 | `DuplicateOutputTarget` | `duplicate output target is not allowed: <pos>` |
| tester `expected` が空 | `EmptyTesterPattern` | `tester expected pattern must not be empty: <pos>` |
| tester `expected` に `0` / `1` / `x` 以外 | `InvalidExpectedPatternChar` | `invalid expected pattern character: '<c>' (expected '0', '1', or 'x')` |

### サブ回路の参照

| 制約 | エラー種別 | メッセージ形式 |
|---|---|---|
| `modules[].type` が `"sub"` 以外 | `UnknownModuleType` | `unknown module type: <type> (expected "sub")` |
| `modules[].sub_circuit` がない | `MissingSubCircuitField` | `module of type "sub" requires sub_circuit field` |
| `sub_circuit` が `subs` にない | `SubCircuitNotFound` | `sub-circuit not found: <name>` |
| `subs` 間の参照が循環する | `CircularDependency` | `circular dependency detected in sub-circuits: <a> -> <b> -> <a>` |
| `modules[].input` の要素数 ≠ `sub_input` の要素数 | `SubInputCountMismatch` | `sub_input count mismatch: expected <n>, got <m>` |
| `modules[].output` の要素数 ≠ `sub_output` の要素数 | `SubOutputCountMismatch` | `sub_output count mismatch: expected <n>, got <m>` |

`modules[].sub_circuit` を打ち間違えた場合（`sub_circut` など）は、未知のフィールドとして無視されるため `MissingSubCircuitField` になります。循環エラーには、循環している経路だけが列挙されます。

### ポート配置

| 制約 | エラー種別 | メッセージ形式 |
|---|---|---|
| `modules[].input` / `output`、`sub_input` / `sub_output` のそれぞれが「全要素が同一 x、かつ配列順に y が 1 ずつ増加する」列でない（降順や重複も違反。空配列は違反しない） | `InvalidPortColumn` | `port column constraint violated at <pos>: ports must share same x and have y ascending by 1 in array order` |
| input・output がどちらも空でなく、モジュールの output 列の x ≤ input 列の x | `ModuleOutputBeforeInput` | `module output column x (<out_x>) must be greater than module input column x (<in_x>)` |
| sub_input・sub_output がどちらも空でなく、`sub_output` 列の x ≤ `sub_input` 列の x | `SubOutputBeforeSubInput` | `sub_output column x (<out_x>) must be greater than sub_input column x (<in_x>)` |

`InvalidPortColumn` の `<pos>` は、最初に規則を破ったポートです。

### モジュールのポートセル

| 制約 | エラー種別 | メッセージ形式 |
|---|---|---|
| モジュール出力セルに入力ワイヤがある | `ModuleOutputHasIncomingWires` | `module output <pos> must not have incoming wires` |
| モジュール出力セルが generator target と重なる | `ModuleOutputIsInputTarget` | `module output <pos> must not be an input component target` |
| モジュール出力セルが複数モジュール間で重複 | `DuplicateModuleOutput` | `duplicate module output: <pos>` |
| `sub_input` にサブ回路内から入力ワイヤがある | `SubInputHasIncomingWires` | `sub_input <pos> must not have incoming wires within sub-circuit` |

`WireSrcNotFound` / `WireDstNotFound` は内部 API（`Circuit::new` 等）専用です。回路 JSON ではセルがワイヤ端点から推論されるため発生しません。

### 検証の規則

- `subs` のすべての定義を、参照されているかどうかに関わらず検証します。未使用の定義に誤りがあっても全体がエラーになります
- 複数の違反がある場合に、どのエラーが報告されるかは規定しません（最初に見つかった 1 つだけを返します）
- エラーメッセージの文言は互換性の対象外です。プログラムで判別する場合はエラー種別を使ってください
- `resources/tests/parse_error/*/expected.json` の `error_contains` には、メッセージの固定部分、または具体値を含む部分文字列を使えます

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

CLI の通常モード（[cli.md](../cli.md)）と、WASM の旧 API `simulate` / `simulate_n`（[wasm-build.md](../wasm-build.md)）は、シミュレーション結果を次の JSON で返します。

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
