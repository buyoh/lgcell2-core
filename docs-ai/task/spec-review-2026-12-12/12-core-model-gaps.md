# 12. コアモデルの記述の抜け

- **重要度**: low
- **違反しているルール**: 仕様の網羅性

## 問題点

### 12-1. 「入力ワイヤなし → 前 tick の値を保持」の例外が書かれていない

`docs/index.md:17` のルールには、次の例外がある。

- generator target（`apply_inputs` で上書き）
- モジュール出力セル（`evaluate_module` で上書き）
- sub_input（親から注入）

また、全セルの初期値が 0 であることも書かれていない。

コアモデルの単純さを示す肝心の節なので、例外は「外部駆動セル」という 1 つの概念にまとめて記述するのが望ましい（01 案 B と整合）。

### 12-2. 通常 CLI モードの説明がない

- `--ticks` の既定値 100（`src/bin/lgcell2/main.rs:48`）、入力元（ファイル / stdin）、出力形式を含め、通常モードの使い方のドキュメントがない
- `docs/index.md` の「使い方」から `wasm-build.md` へのリンクもない

### 12-3. 補足: docs 範囲外の陳腐化

- `src/io/json.rs` は `lib.rs` に組み込まれておらず、どこからも使われない古いファイルである。存在しない `Simulator::new` を呼んでいる
- `src/AGENTS.md` も `io/` を前提に書かれており、`parser/`、`base/`、`view/`、`wasm_api/`、`circuit/module.rs` などが反映されていない

## 解決策

| 指摘 | 対応 | 影響範囲 |
|---|---|---|
| 12-1 | `docs/index.md` に「外部駆動セル」と初期値 0 を追記する | `docs/index.md` |
| 12-2 | `docs/cli.md` を新設し、`docs/index.md` からリンクする。wasm-build.md へのリンクも追加する | `docs/cli.md`（新規）、`docs/index.md` |
| 12-3 | `src/io/` を削除し、`src/AGENTS.md` を現状の構成に更新する | `src/io/`、`src/AGENTS.md` |
