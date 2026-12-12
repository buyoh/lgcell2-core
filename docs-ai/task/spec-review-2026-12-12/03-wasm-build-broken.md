# 03. WASM feature がコンパイルできない

- **重要度**: high
- **違反しているルール**: ドキュメント（`docs/spec/sub-circuit.md:251`「JSON パスと型付きパスの両方でサブ回路を利用できます」、`docs/wasm-build.md`）と実装の不一致、ビルドの健全性

## 問題点

コミット 7a12363 で `CircuitJson` から `generators`/`testers` フィールドを削除した。しかし `src/wasm_api/simulator.rs:180-181` の `convert_to_circuit_json` がまだ次のように設定している。

```rust
generators: Vec::new(),
testers: Vec::new(),
```

`cargo check --no-default-features --features wasm --lib` は `E0560: struct CircuitJson has no field named generators / testers` で失敗する（実測）。ドキュメントに書かれた WASM API は、現状どれもビルドできない。

## 解決策

1. 上記 2 行を削除する
2. CI（`.github/`）に `--features wasm` の `cargo check` を追加し、feature 別ビルドの退行を検知する

## 影響範囲

- `src/wasm_api/simulator.rs`
- `.github/workflows/*`
