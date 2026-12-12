# 11. View モードの tick 表示とサブ回路制限

- **重要度**: medium
- **違反しているルール**: ドキュメントと実装の一致、最小驚き原則

## 問題点

### 11-1. tick:0 が 2 回表示される（不一致）

- ドキュメント: `docs/view-mode.md:53`（「起動直後は tick 0（初期状態）」）、`:64`（「現在の tick 番号」）
- コード: `src/simulation/engine_simple.rs:52-53, 121-129`、`src/bin/lgcell2/view.rs:96-98`
- 初期の `last_output.tick` は 0 である。1 tick 実行した後も `last_output.tick` は 0（完了した tick の 0 始まり番号）なので、初期状態と最初の tick の結果がどちらも `tick:0` と表示される（実測）
- 初期表示には generator の値も反映されていない（すべて 0）

### 11-2. サブ回路制限の記述が不正確（不一致）

- `docs/spec/sub-circuit.md:102` は「サブ回路を含む回路」でエラーとしているが、実際の判定は `modules` が空でないかどうかである（`view.rs:12-14`）。`subs` があっても `modules` が空なら起動できる
- `docs/view-mode.md` 自体には、この制限が書かれていない

## 解決策

### 11-1

ステータスバーが表す値を定義し、どちらかに揃える。

- 案 A: 「完了した tick 数」を表示する。初期は 0、1 tick 後は 1。WASM の `run()` 戻り値と一致する
- 案 B: 「直近に完了した tick 番号」を表示し、初期状態は `-`（未実行）とする。JSON 出力と一致する

推奨は案 A。人が見る表示なので直感的であり、10-3 の用語定義と併せて決める。初期表示で generator の値を反映するかどうかも仕様に書く。

影響範囲: `src/bin/lgcell2/view.rs`、`src/bin/lgcell2/view_tests.rs`、`docs/view-mode.md`

### 11-2

- 記述を「`modules` を 1 つ以上含む回路」に修正し、`docs/view-mode.md` にも制限を記載する
- 04 Phase 2 でフラット展開と併せて対応する予定であることを明記する

影響範囲: `docs/spec/sub-circuit.md`、`docs/view-mode.md`
