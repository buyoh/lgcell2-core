# 01. sub_input からの遅延ワイヤの遅延が消える（インライン展開と非等価）

- **重要度**: high
- **違反しているルール**: 抽象化の漏れ、最小驚き原則、仕様（`docs/index.md` 伝搬遅延）との不一致

## 問題点

`evaluate_module` が親の入力値をサブ回路の `cell_values` だけでなく `prev_cell_values` にも書き込む（`src/simulation/engine_simple.rs:143-144`）。

これは「入力ワイヤのない sub_input が前値保持で `prev` を読む」（`engine_simple.rs:214-216`）ための回避策である。その副作用で、サブ回路内の **sub_input から辞書順で手前のセルへ向かう逆方向（遅延）ワイヤ** が、前 tick ではなく現 tick の値を読む。

- `docs/index.md:28-33` の「`dst < src` なら 1 tick 遅延」に反する
- generator（`apply_inputs`、`engine_simple.rs:111-119`）は `cell_values` しか書かないため、generator 駆動の場合と挙動が食い違う
- 設計文書 `docs-ai/done-task/sub-circuit/03-simulation.md` の「フラット展開との等価性」は、内部セルが x_input < x < x_output に収まることを前提にしているが、その配置はどこでも検証されていない

### 反例（実測、generator パターン `1100`）

```json
{
  "wires": [{"src":[0,0],"dst":[1,0],"kind":"positive"}],
  "input": [{"type":"generator","target":[0,0],"pattern":"1100"}],
  "modules": [{"type":"sub","sub_circuit":"probe","input":[[1,0]],"output":[[2,0]]}],
  "subs": {"probe": {
    "wires": [{"src":[2,0],"dst":[1,0],"kind":"positive"},
              {"src":[1,0],"dst":[3,0],"kind":"positive"}],
    "sub_input": [[2,0]], "sub_output": [[3,0]]}}
}
```

| 方式 | 出力 tick0..3 | 遅延 |
|---|---|---|
| モジュール版 `(2,0)` | 1,1,0,0 | 0 |
| 同じ配線をインライン化した版 | 0,1,1,0 | 1 |

sub_input 以外の内部セルは、順序を保ったまま埋め込めば等価になる（B レビューで確認）。漏れているのはこの 1 点である。

遅延ワイヤを含むサブ回路のテストは存在しない（`engine_tests.rs` も `resources/` も組合せのインバータのみ）。

## 解決策

### 案 A: 帯制約（Band Constraint）を導入する

サブ回路内の非ポートセルは、ローカル辞書順で全 sub_input より後ろ、全 sub_output より前に配置することを必須にする。

- 「左壁 = 入力、右壁 = 出力の箱」という直感的なモデルになる
- 逆方向ワイヤが sub_input の手前を参照する構成自体を禁止するので、漏れが起こり得なくなる
- 影響範囲: `src/parser/json.rs`（`build_sub_circuit` に検証追加）、`src/base/error.rs`（新エラー）、`resources/tests/parse_error/`、`docs/spec/sub-circuit.md`

### 案 B: sub_input を「外部駆動セル」として扱う

generator の対象セルと同様に、`cell_values` にのみ注入し、`step()` の前値保持分岐で上書きしない。

- 配置の自由度を保ったまま意味論をインラインと一致させる
- 影響範囲: `src/simulation/engine_simple.rs`（`evaluate_module` と前値保持分岐。外部駆動セルの集合を事前計算すると、`inputs().iter().any(...)` の線形探索も解消できる）

### 共通

- 仕様に「モジュールはインライン展開と等価である」と明記する（`docs/spec/sub-circuit.md`）
- 回帰テストを追加する: 上記反例、およびモジュール版とインライン版の出力を比較する等価性テスト
- 推奨は **B を実施し、A は UI 用の配置ルールとして 07 と併せて検討**。04 のフラット展開を採る場合、この問題は定義上消える
