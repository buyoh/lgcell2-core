# 08. generator / tester のスキーマが未記載、未知フィールドの扱い

- **重要度**: high
- **違反しているルール**: 仕様の網羅性（公開スキーマが未定義）、フェイルセーフ（旧形式の黙殺）

## 問題点

### 8-1. ルートの `input` / `output` のスキーマがどこにも書かれていない

`docs/spec/circuit-json.md:23-24` は表に名前を載せているだけである。しかも「サブ回路対応フィールド（拡張）」に分類されている。

実装上の形式（`src/parser/json.rs:53-75`、`src/circuit/input_com/generator.rs`、`src/circuit/output_com/tester.rs`、`src/circuit/circuit.rs:143-181`）:

```json
{"type": "generator", "target": [x, y], "pattern": "0110", "loop": false}
{"type": "tester",    "target": [x, y], "expected": "01x0", "loop": false}
```

書かれていない挙動:

- `loop` の既定値は false
- loop が false のとき、generator はパターンの最後の値を保持し続ける。tester はパターンが尽きた後は検証しない
- tester の `x` は「検証しない」を意味する
- tester の結果は CLI の出力にも WASM の出力にも現れず、`run_with_verification` だけが使う

書かれていない制約とエラー（`resources/tests/parse_error/*` でテスト済み）:

| 制約 | エラー |
|---|---|
| target に入力ワイヤがある | `input target … must not have incoming wires` |
| input target の重複 | `duplicate input target` |
| output target の重複 | `duplicate output target` |
| パターンが空 | `generator pattern must not be empty` / `tester expected pattern must not be empty` |
| パターンの不正な文字 | `invalid pattern character` / `invalid expected pattern character` |

### 8-2. 未知のフィールドを黙って無視する

- `src/parser/json.rs:12-43` に `deny_unknown_fields` がない。テストもこの挙動を意図している（`json_tests.rs:200-232` `legacy_*_is_silently_ignored`）
- 7a12363 より前の形式で書かれた `generators` は、エラーにならず入力なしの回路として動く。サイレントな誤動作である
- `subs.<name>` の中に `input`/`output` を書いても無視される（サブ回路内では generator/tester を使えない）
- `sub_circuit` を打ち間違えると「missing sub_circuit field」になる

## 解決策

### 案 A: circuit-json.md に Input / Output オブジェクトの節を追加（必須）

- 上記の形式・既定値・挙動・制約・エラーを記載し、「サブ回路対応フィールド」から分離する
- 影響範囲: `docs/spec/circuit-json.md`

### 案 B: 未知フィールドをエラーにする

- `#[serde(deny_unknown_fields)]` を付与する。最低限、旧 `generators`/`testers` は明示的なエラーにする
- 影響範囲: `src/parser/json.rs`、`src/parser/json_tests.rs`（`legacy_*_is_silently_ignored` を反転）、`resources/tests/parse_error/`
- 注意: 前方互換（新しいフィールドを古いパーサで読む）を捨てることになる。採用するならスキーマに `version` フィールドの導入も検討する

### 案 C: 無視する仕様を明記する

- 案 B を採らない場合は、「未知フィールドは無視する」を仕様に明記する
- 影響範囲: `docs/spec/circuit-json.md`

推奨: A は必須。旧フィールドのサイレント誤動作は実害が大きいため B（少なくとも旧フィールドのみエラー化）。
