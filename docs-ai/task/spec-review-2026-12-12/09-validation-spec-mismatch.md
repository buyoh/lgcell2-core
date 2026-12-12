# 09. バリデーション仕様とエラーの不一致

- **重要度**: medium
- **違反しているルール**: ドキュメントと実装の一致、エラーメッセージの正確性、DRY（制約記述の二重管理）

## 問題点

### 9-1. ネストした参照先が存在しないと「循環依存」エラーになる（不一致）

- ドキュメント: `docs/spec/sub-circuit.md:58`、`docs/spec/circuit-json.md:65`
- コード: `src/parser/json.rs:226-283`
- `subs` の中のモジュールが存在しないサブ回路を参照していると、トポロジカルソートでその依存が解消されず、`circular dependency detected in sub-circuits: a` になる（実測）。`sub-circuit not found` にはならない
- 循環エラーに列挙される名前も、循環の当事者に限らず未解決のサブ回路すべてになる

### 9-2. 表のエラー文字列が実際のメッセージと部分一致しない（不一致）

`docs/spec/sub-circuit.md:62-63` ↔ `src/base/error.rs:37-38, 58-59`

| 表の文字列 | 実際のメッセージ |
|---|---|
| `sub_input must not have incoming wires` | `sub_input (0, 0) must not have incoming wires within sub-circuit` |
| `module output must not have incoming wires` | `module output (1, 0) must not have incoming wires` |

どちらも座標が間に入るため、部分文字列として一致しない。

### 9-3. 実装にあるのにバリデーション表にないチェック（未定義）

| ケース | 実際のエラー | コード |
|---|---|---|
| ポート列違反（x が揃わない／y が連続しない） | `port column constraint violated…` | `circuit.rs:247-261` |
| モジュールの output x ≤ input x | `module output must come after all module inputs in lexicographic order` | `circuit.rs:66-72` |
| sub_output x ≤ sub_input x | `sub_output must come after all sub_input…` | `json.rs:338-342` |
| generator target とモジュール出力が重なる | `module output … must not have incoming wires`（原因と不一致） | `circuit.rs:86-91` |
| `type` が `"sub"` 以外 | `sub-circuit not found: <type値>`（原因と不一致） | `json.rs:364-368` |
| `sub_circuit` フィールドがない | `sub-circuit not found: (missing sub_circuit field)` | `json.rs:370-373` |

メッセージの「lexicographic order」も、実際の判定（x の厳密比較）と合っていない。

### 9-4. circuit-json.md の内部矛盾と、sub-circuit.md との重複・不一致（矛盾）

- `circuit-json.md:7` は「ワイヤの一覧のみで構成」「セルはワイヤ端点から推論」としているが、同じファイルの 17-24 行で modules/subs/input/output を追加している
- 実装では、ポート座標・sub_input/sub_output・generator/tester の target もセルとして自動登録される（`circuit.rs:44-51, 162, 180`、`json.rs:310-315`）
- 制約一覧（`circuit-json.md:59-68`）には、sub-circuit.md にある次の制約が欠けている
  - output x > input x
  - sub_input への入力ワイヤ禁止
  - モジュール出力への入力ワイヤ禁止
  - モジュール出力の重複禁止
- Module / SubCircuit の表が両ファイルに重複して記載されている

### 9-5. 使われていない subs も検証される（未定義）

参照されていない定義のエラーでも、全体が失敗する（`json.rs:186-220`、実測）。仕様にない。

## 解決策

| 指摘 | 対応 | 影響範囲 |
|---|---|---|
| 9-1 | トポロジカルソートの前に、subs 内の参照先がすべて存在するか確認する。循環エラーには実際の循環経路だけを列挙する | `src/parser/json.rs`、`resources/tests/parse_error/` |
| 9-2 | 表を「メッセージの一部（座標が入る）」と分かる書き方にするか、エラーを識別子（エラーコード）で記載する。エラーコードの導入（`CircuitError` の variant 名を安定 ID として公開）を推奨 | `docs/spec/sub-circuit.md`、任意で `src/base/error.rs` |
| 9-3 | 表に追加する。type 不正・generator 重なりには専用エラーを用意する（06 案 D）。メッセージの「lexicographic order」を「x 座標」に修正する | `docs/spec/sub-circuit.md`、`src/base/error.rs` |
| 9-4 | 概要を書き直す（セルはワイヤ端点・ポート・コンポーネント target から推論）。制約は circuit-json.md に一元化し、sub-circuit.md はリンクにする（またはその逆）。スキーマ表の重複も解消する | `docs/spec/circuit-json.md`、`docs/spec/sub-circuit.md` |
| 9-5 | 「全定義を検証する」を仕様に明記するか、到達可能な定義だけを構築する（02 と整合） | `docs/spec/sub-circuit.md` または `src/parser/json.rs` |
