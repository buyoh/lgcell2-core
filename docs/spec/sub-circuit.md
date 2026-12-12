# サブ回路仕様

サブ回路（Sub-Circuit）は、再利用可能な回路テンプレートを定義し、親回路内で複数回インスタンス化する仕組みです。

## 概念

### サブ回路定義（`subs`）

再利用可能な回路テンプレートです。独立したローカル座標系を持ち、入出力インターフェースを宣言します。

- `wires`: サブ回路内部のワイヤ接続
- `sub_input`: 外部から値を受け取る入力ポート座標
- `sub_output`: 外部へ値を返す出力ポート座標
- `modules`: ネストされたサブ回路モジュール（別のサブ回路を内部で使用）

### モジュールインスタンス（`modules`）

サブ回路定義を親回路に配置したものです。親回路のどのセルを入力・出力として使うかを指定します。

- `type`: 現在は `"sub"` のみ
- `sub_circuit`: 参照するサブ回路名
- `input`: 親回路側の入力ポート座標
- `output`: 親回路側の出力ポート座標

## JSON フォーマット

スキーマ（ルートの `modules` / `subs`、Module オブジェクト、SubCircuit オブジェクト）は [circuit-json.md の「スキーマ」](circuit-json.md#スキーマ) を参照してください。

## 制約

バリデーションの制約とエラーは [circuit-json.md の「制約とエラー」](circuit-json.md#制約とエラー) に一元化しています。サブ回路に関係するのは「サブ回路の参照」「ポート配置」「モジュールのポートセル」の各節です。

### ポート列制約（Column Port Constraint）

入出力ポートは、同一 x 座標の縦 1 列に並べ、出力列を入力列より右（x が大きい側）に置きます。規則の正確な定義は [circuit-json.md の「ポート配置」](circuit-json.md#ポート配置) を参照してください。

```text
親回路の処理順序:
  ... → [入力ポート列] → [出力ポート列] → ...
          ↓                    ↑
         サブ回路内部で伝搬
```

親回路はセルを座標の辞書順で処理するため、入力ポート列がすべて確定した後に出力ポート列へ到達します。モジュールは最初の出力ポートを処理する時点で評価されます。

### 帯制約（Band Constraint）

サブ回路定義の中のセルは、定義自身のポートを除いて、すべて辞書順で「すべての `sub_input` より後ろ、すべての `sub_output` より前」に置きます。定義は「左の壁が入力ポート、右の壁が出力ポート」の箱で、中身はすべて壁の間にある、と考えてください。

- 対象は、ワイヤの端点と、定義の中に置いたモジュールのポートセルです
- `sub_input` が空なら左の壁、`sub_output` が空なら右の壁はありません
- 違反すると `sub-cell-outside-band` になります（[circuit-json.md の「ポート配置」](circuit-json.md#ポート配置)）

理由: ワイヤの遅延は、そのワイヤを含む定義のローカル座標で決まります（`dst < src` なら 1 tick 遅延）。帯制約の下では、この決め方が、定義を親回路にインライン展開したときの処理順と常に一致します。帯制約がないと、たとえば `sub_input` から辞書順で手前のセルへ向かう逆方向ワイヤの遅延が、インライン展開した回路と食い違います。

## シミュレーション動作

### 階層的シミュレーション

各モジュールインスタンスは内部に独立したシミュレータを保持します。

1. 親回路の tick 処理中、モジュールの最初の出力セルに到達した時点でサブ回路を評価
2. 親の入力ポートの値をサブ回路の `sub_input` に注入
3. サブ回路を 1 tick 実行
4. サブ回路の `sub_output` の値を親の出力ポートに反映

### 状態の独立性

- 各モジュールインスタンスは独立した内部状態を持つ（同じサブ回路を複数回使っても状態は共有しない）
- サブ回路内部の状態は tick 間で保持される（順序回路サブ回路に対応）
- サブ回路内部のセルは親回路の `getState()` / `getCell()` には含まれない

### View モード

View モード（`--view`）は `modules` を含む回路に未対応です。詳細は [view-mode.md の「制限事項」](../view-mode.md#制限事項) を参照してください。

## 使用例

### 基本: インバータモジュール

```json
{
  "wires": [],
  "modules": [
    {
      "type": "sub",
      "sub_circuit": "inverter",
      "input": [[0, 0]],
      "output": [[1, 0]]
    }
  ],
  "subs": {
    "inverter": {
      "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
      "sub_input": [[0, 0]],
      "sub_output": [[1, 0]]
    }
  }
}
```

セル `(0,0)` の値を反転して `(1,0)` に出力します。

### 同一サブ回路の複数インスタンス

```json
{
  "wires": [
    { "src": [0, 0], "dst": [1, 0], "kind": "positive" },
    { "src": [0, 0], "dst": [3, 0], "kind": "positive" }
  ],
  "modules": [
    {
      "type": "sub",
      "sub_circuit": "inverter",
      "input": [[1, 0]],
      "output": [[2, 0]]
    },
    {
      "type": "sub",
      "sub_circuit": "inverter",
      "input": [[3, 0]],
      "output": [[4, 0]]
    }
  ],
  "subs": {
    "inverter": {
      "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
      "sub_input": [[0, 0]],
      "sub_output": [[1, 0]]
    }
  }
}
```

同じ `inverter` を 2 回インスタンス化。各インスタンスは独立した状態を持ちます。

### ネストされたサブ回路

サブ回路の中で別のサブ回路を使うことができます。

```json
{
  "wires": [],
  "modules": [
    {
      "type": "sub",
      "sub_circuit": "double_inverter",
      "input": [[0, 0]],
      "output": [[1, 0]]
    }
  ],
  "subs": {
    "inverter": {
      "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
      "sub_input": [[0, 0]],
      "sub_output": [[1, 0]]
    },
    "double_inverter": {
      "wires": [],
      "sub_input": [[0, 0]],
      "sub_output": [[3, 0]],
      "modules": [
        {
          "type": "sub",
          "sub_circuit": "inverter",
          "input": [[0, 0]],
          "output": [[1, 0]]
        },
        {
          "type": "sub",
          "sub_circuit": "inverter",
          "input": [[1, 0]],
          "output": [[3, 0]]
        }
      ]
    }
  }
}
```

`double_inverter` は内部で `inverter` を 2 回使い、NOT(NOT(x)) = x（バッファ）として動作します。

### 複数サブ回路が共通の依存先を参照

```json
{
  "wires": [],
  "modules": [
    { "type": "sub", "sub_circuit": "a_inv", "input": [[0, 0]], "output": [[1, 0]] },
    { "type": "sub", "sub_circuit": "b_buf", "input": [[2, 0]], "output": [[3, 0]] }
  ],
  "subs": {
    "c_not": {
      "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
      "sub_input": [[0, 0]],
      "sub_output": [[1, 0]]
    },
    "a_inv": {
      "wires": [],
      "sub_input": [[0, 0]],
      "sub_output": [[1, 0]],
      "modules": [
        { "type": "sub", "sub_circuit": "c_not", "input": [[0, 0]], "output": [[1, 0]] }
      ]
    },
    "b_buf": {
      "wires": [],
      "sub_input": [[0, 0]],
      "sub_output": [[3, 0]],
      "modules": [
        { "type": "sub", "sub_circuit": "c_not", "input": [[0, 0]], "output": [[1, 0]] },
        { "type": "sub", "sub_circuit": "c_not", "input": [[1, 0]], "output": [[3, 0]] }
      ]
    }
  }
}
```

`a_inv`（1 回 NOT = 反転）と `b_buf`（2 回 NOT = バッファ）が共通の `c_not` を参照します。依存関係が DAG であれば、複数のサブ回路が同じ定義を共有できます。

## WASM API

WASM API では、JSON パス（`WasmSimulator.fromJson()`）と型付きパス（`new WasmSimulator()`）の両方でサブ回路を利用できます。

### 型付きパスの型定義

```typescript
interface WasmCircuitInput {
    wires: WasmWireInput[];
    generators?: WasmGeneratorInput[];
    modules?: WasmModuleInput[];
    sub_circuits?: Map<string, WasmSubCircuitInput>;
}

interface WasmModuleInput {
    type: string;
    sub_circuit: string | undefined;
    input: [number, number][];
    output: [number, number][];
}

interface WasmSubCircuitInput {
    wires: WasmWireInput[];
    sub_input: [number, number][];
    sub_output: [number, number][];
    modules?: WasmModuleInput[];
}
```

### API の動作

| メソッド | サブ回路の影響 |
|---|---|
| `run()` / `runSteps()` | サブ回路を含む場合も正常に動作 |
| `getState()` / `getCell()` | 親回路のセルのみ返す（サブ回路内部は不可視） |
| `setCell()` | 親回路のセルのみ設定可能 |
| `currentTick` | 親回路の tick カウント |
