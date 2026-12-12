# 02. ネストによる規模爆発に上限がない

- **重要度**: high
- **違反しているルール**: フェイルセーフ設計、DoS 耐性（WASM で信頼できない JSON を受け取り得る）、効率性

## 問題点

- インスタンスごとにテンプレートの `Circuit` を深くコピーする: `src/parser/json.rs:409`（`resolved_sub.circuit.clone()`）
- シミュレータ構築時にもう一度コピーする: `src/simulation/engine_simple.rs:77`（`SimulatorSimple::new(module.circuit().clone())`）
- `Rc`/`Arc` による定義の共有がない
- 未使用の `subs` も全部構築する（`json.rs:196`）
- 深さ・総セル数・インスタンス数のどれにも上限がない
- 構築・tick・Clone・Drop がすべて再帰である
- 子シミュレータは、誰も読まない `last_output`（HashMap）を毎 tick 再構築する（`engine_simple.rs:126`）

### 計測結果（debug ビルド）

1 段あたり 2 インスタンス × d 段:

| d | JSON サイズ | 時間 | 最大 RSS |
|---|---|---|---|
| 14 | 3.5KB | 0.6s | 0.36GB |
| 16 | 4.0KB | 2.6s | 1.6GB |
| 18 | 4.5KB | 11s | 7.1GB |
| 20 | 5.0KB | 49s | 31GB |

- インスタンス 1 つあたり約 15KB（HashMap と出力キャッシュによる）
- root の `modules` を空にした「定義だけ」の JSON でも、d=16 で 178MB を消費する

1 段 1 インスタンスの直線的な連鎖:

| d | 結果 |
|---|---|
| 1000 | 0.29GB |
| 3000 | 2.5GB（各段が下位を丸ごとコピーするため二乗で増加） |
| 10000 | stack overflow で abort |

WASM release は `panic = "abort"` のため、こうした入力でインスタンスごと落ちる。

### 本質

インスタンスごとに状態を持つ以上、状態量が展開後サイズに比例するのは避けられない。避けられるのは「定義の重複」だけである。したがって防御の中心は**上限**である。

## 解決策

### 案 A: 展開サイズの事前計算と上限（必須）

- 構築前に DAG 上のメモ化 DP で `expanded_cells(sub) = 自身のセル数 + Σ 子の展開後セル数` を O(subs 数 + modules 数) で計算する。オーバーフローを避けるため飽和加算を使う
- `max_expanded_cells`、`max_depth` を仕様に明記し、超えたら parse エラーにする
- 上限値はビルド定数とし、WASM API からは引き下げのみ可能にする
- 影響範囲: `src/parser/json.rs`、`src/base/error.rs`、`docs/spec/sub-circuit.md`、`resources/tests/parse_error/`

### 案 B: 定義を Arc で共有する

- `ResolvedModule` は `Arc<Circuit>` を持ち、インスタンスは状態だけを持つ
- 未使用の subs は遅延構築するか、検証のみにする
- 影響範囲: `src/circuit/module.rs`、`src/parser/json.rs`、`src/simulation/engine_simple.rs`

### 案 C: 再帰の除去と子の出力キャッシュ廃止

- 構築と tick の再帰を明示的なスタックに置き換える
- 子シミュレータでは `build_output` を省略する
- 影響範囲: `src/simulation/engine_simple.rs`

推奨: **A と B は Phase 0 で必須**。C は 04（フラット展開）を採用すれば不要になる。
