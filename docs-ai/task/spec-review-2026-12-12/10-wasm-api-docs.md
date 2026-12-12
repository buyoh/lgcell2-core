# 10. WASM API ドキュメントの陳腐化

- **重要度**: medium
- **違反しているルール**: ドキュメントと実装の一致、API 契約の明示性

## 問題点

### 10-1. wasm-build.md の WASM API 説明が古い（不一致）

- `docs/wasm-build.md:69` は `src/wasm_api.rs` としているが、実際はディレクトリ構成（`src/wasm_api/{mod,legacy,simulator,types}.rs`）である
- ドキュメントには `simulate`/`simulate_n` しか載っていない（`docs/wasm-build.md:71-94`）
- `WasmSimulator` のメソッド（constructor, fromJson, run, runSteps, currentTick, isUpdating, getState, getCell, setCell）は、sub-circuit.md の表で一部触れられているだけである

### 10-2. 型付きパスと JSON パスの対応が書かれていない（未定義）

`docs/spec/sub-circuit.md:255-276` の TS 定義自体はコードと一致する。ただし次の点が書かれていない。

- JSON の `input`（`type` タグ付き）に対応するのが、型付きでは `generators`（`type` なし）である
- `subs` に対応するのが `sub_circuits` である
- 型付きパスでは tester（`output`）を指定できない
- `WasmGeneratorInput` と `WasmWireInput` の型定義がない

### 10-3. tick の意味が API ごとに違う（未定義）

- `WasmSimulator.run()` が返す `tick` は**完了した tick の数**（`src/wasm_api/simulator.rs:128`）
- JSON 出力の `tick` は **0 始まりの番号**（`docs/spec/circuit-json.md:152`）
- この違いが書かれていない

## 解決策

| 指摘 | 対応 | 影響範囲 |
|---|---|---|
| 10-1 | wasm-build.md に WasmSimulator の節を追加し、全メソッドのシグネチャと意味を記載する。WASM API の正本は 1 箇所（例: `docs/spec/wasm-api.md` を新設）にまとめ、sub-circuit.md からはリンクにする | `docs/wasm-build.md`、`docs/spec/wasm-api.md`（新規）、`docs/index.md` |
| 10-2 | 命名を JSON パスに揃える（`input`/`output`/`subs`、06 案 A と同時）。揃えるまでは対応表をドキュメントに書く | `src/wasm_api/types.rs`、`src/wasm_api/simulator.rs`、docs |
| 10-3 | 「tick 番号（0 始まり、完了した tick）」と「tick 数」の用語を定義し、API 間で統一する（11 と同時） | `src/wasm_api/simulator.rs` または docs |
