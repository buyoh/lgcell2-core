# 06. テンプレート/インスタンスの用語と型の混在

- **重要度**: medium
- **違反しているルール**: 用語の一貫性（ユビキタス言語）、最小驚き原則、単一責任

## 問題点

### 用語の揺れ

同じ概念・同じ名前が層ごとにずれている。

| 概念 | JSON | WASM 型付き | 設計文書 |
|---|---|---|---|
| サブ回路定義のマップ | `subs` | `sub_circuits`（`wasm_api/types.rs:16`） | `sub_circuits` |
| 入力コンポーネント | `input`（`type` タグ付き） | `generators`（`type` なし） | — |
| 出力コンポーネント | `output` | 指定不可 | — |

さらに root の `input`/`output` は**コンポーネント（generator/tester）の一覧**だが、`modules[].input/output` は**ポート座標**である。同じ名前で意味が違う。

### 型の混在

- `ResolvedModule`（`src/circuit/module.rs:8`）が `Circuit` の実体コピーを持っており、定義とインスタンスが 1 つの型に混ざっている
- `Circuit` は「実行可能な root」と「テンプレート」の両方に使われているが、構造が非対称である。テンプレートはコンポーネントを持てず、root はテンプレートにできない

### エラー名の不整合

`type` に不明な値を指定すると `SubCircuitNotFound(<type値>)` が返る（`parser/json.rs:364-368`）。`sub_circuit` フィールドがないときも `sub-circuit not found: (missing sub_circuit field)` になる。

## 解決策

### 案 A: 名称を統一する（JSON スキーマの破壊的変更を伴う）

- 例: 定義 `defs`、インスタンス `instances`（または `modules` を維持）、ポート `in`/`out`、コンポーネント `inputs`/`outputs` → `components` に統合
- WASM 型付きパスも同じ名前にする
- 影響範囲: `src/parser/json.rs`、`src/wasm_api/types.rs`、`src/wasm_api/simulator.rs`、`resources/` 全 JSON、`docs/spec/*`

### 案 B: 「root も 1 つのサブ回路定義」と位置づけてスキーマを揃える

- root = ポートを持たない定義、とする
- テンプレート単体のテストや、サブ回路内のコンポーネント配置（05）につながる
- 影響範囲: 案 A と同じ + `src/circuit/circuit.rs`

### 案 C: 型を分離する

- `SubCircuitDef`（不変、`Arc` で共有）と `ModuleInstance { def: Arc<SubCircuitDef>, ports, name }` に分ける
- 02 案 B と同時に実施する
- 影響範囲: `src/circuit/module.rs`、`src/parser/json.rs`、`src/simulation/engine_simple.rs`

### 案 D: エラーを分ける（小）

- `UnknownModuleType`、`MissingSubCircuitField` を追加する
- 影響範囲: `src/base/error.rs`、`src/parser/json.rs`、`resources/tests/parse_error/`

推奨: D は即時。A/B は 04 Phase 1 のスキーマ改訂でまとめて実施（破壊的変更を 1 回に集約する）。
