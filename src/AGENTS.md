# src/ ソースコード構成ガイド

## 概要

LGCELL2-Core は、論理回路をグリッドベースの有向グラフとして表現し、ステップ実行可能なシミュレーションを提供する Rust ライブラリである。セル（ノード）とワイヤ（辺）で回路を構成し、OR ロジックによる信号合成で NAND ゲート（万能ゲート）を実現する。

wasm ライブラリとしても native バイナリとしても動作する。

このファイルは「ソースの地図」である。設計の説明は [docs-ai/architecture/](../docs-ai/architecture/index.md)、利用者向けの仕様は [docs/](../docs/index.md) を参照する。

## ディレクトリ構造と役割

```text
src/
├── lib.rs              # クレートルート（モジュール公開。feature で platform / wasm_api を切り替え）
├── base/               # 共通の基本型（最下層・依存なし）
│   ├── pos.rs          #   グリッド座標 Pos
│   ├── rect.rs         #   矩形領域 Rect（ビューポート指定用）
│   ├── error.rs        #   エラー型 CircuitError / FormatError / ParseError / SimulationError と code()
│   └── error_info.rs   #   ErrorInfo（code・message・sub_circuit_path・pos 等の構造化エラー情報）
├── circuit/            # 回路データモデル（base に依存）
│   ├── wire.rs         #   Wire, WireKind
│   ├── circuit.rs      #   Circuit（構築時に制約を検証、構築後は不変）
│   ├── builder.rs      #   CircuitBuilder（ワイヤ等からセルを推論して Circuit を組み立てる）
│   ├── component.rs    #   Input / Output コンポーネントの enum と trait
│   ├── input_com/      #   入力コンポーネント（generator.rs: Generator）
│   ├── output_com/     #   出力コンポーネント（tester.rs: Tester）
│   └── module.rs       #   ResolvedModule（サブ回路インスタンス）
├── simulation/         # シミュレーションエンジン（base, circuit に依存）
│   ├── engine.rs       #   Simulator trait, StepResult, TickOutput, TesterResult, OutputFormat
│   └── engine_simple.rs#   SimulatorSimple（標準実装）
├── parser/             # 回路 JSON の入出力（base, circuit, simulation に依存）
│   └── json.rs         #   CircuitJson → Circuit、サブ回路の解決、シミュレーション出力 JSON
├── view/               # TUI 描画（circuit に依存。端末にもシミュレータにも依存しない）
│   └── renderer.rs     #   ViewRenderer
├── platform/           # 端末入出力（cli feature のみ）
│   └── console.rs      #   Console trait と crossterm 実装
├── wasm_api/           # WASM エクスポート（wasm feature のみ。base, circuit, parser, simulation に依存）
│   ├── simulator.rs    #   WasmSimulator（ステートフル API）
│   ├── legacy.rs       #   simulate / simulate_n（JSON 文字列を返す旧 API）
│   ├── error.rs        #   ErrorInfo → throw する Error オブジェクト
│   └── types.rs        #   TS 型を生成する入出力型（tsify）
└── bin/lgcell2/        # CLI（cli feature のみ）
    ├── main.rs         #   引数解析と通常モード（JSON 出力）
    ├── error.rs        #   CliError と標準エラー出力の形式（--error-format）
    └── view.rs         #   ビューモード（--view）
```

## モジュール間の依存関係

```text
bin/lgcell2 ──→ parser, simulation, view, platform, circuit
wasm_api    ──→ parser, simulation, circuit, base
parser      ──→ simulation, circuit, base
view        ──→ circuit
simulation  ──→ circuit, base
circuit     ──→ base
base        ──→ (内部依存なし)
platform    ──→ (内部依存なし)
```

## feature

| feature | 有効になるもの |
|---|---|
| `cli`（デフォルト） | `platform/`、`bin/lgcell2`（clap, crossterm） |
| `wasm` | `wasm_api/`（wasm-bindgen, tsify-next, serde-wasm-bindgen） |

## 各モジュールの要点

### `base/`

- **`Pos`**: `(x: i32, y: i32)`。`Ord` は `(x, y)` の辞書順で、シミュレーションの処理順とワイヤ遅延を決める。`Display` は `(x, y)`
- **エラー型**: 回路 JSON の制約とエラーの一覧は [docs/spec/circuit-json.md](../docs/spec/circuit-json.md#制約とエラー) が正本。サブ回路定義内のエラーは `ParseError::InSubCircuit` に包まれ、`ParseError::innermost()` で取り出せる
- **エラーコード**: 各エラー型の `code()` は variant ごとの kebab-case 固定文字列で、互換性の対象（全コードは `base/error_tests.rs` で固定）。`ParseError::info()` / `SimulationError::info()` が `ErrorInfo` を作り、CLI と WASM はこれを外へ出す

### `circuit/`

- **`Circuit`**: セル（`BTreeSet<Pos>`）、ワイヤ、入出力コンポーネント、モジュールを持つ不変の回路定義。`incoming`（dst → ワイヤインデックス）と `sorted_cells` を事前計算する。構築時に self-loop・重複ワイヤ・コンポーネント・モジュールポートの制約を検証する
- **`Input` / `Output`**: 入力コンポーネント（`Generator`）と出力コンポーネント（`Tester`）
- **`ResolvedModule`**: サブ回路の `Circuit` と、親側・子側のポート座標

### `simulation/`

- **`Simulator`** trait と **`SimulatorSimple`**: `prev_cell_values`（前 tick の値）と `cell_values`（現在の値）を `Vec<bool>` で持ち、セル 1 個ずつ（`step()`）処理する。`cell_index` で処理位置を保持し、Web 上での中断・再開に対応する
- 伝搬ルールの詳細は [docs/index.md](../docs/index.md#回路の動作原理) と [docs-ai/architecture/simulation-model.md](../docs-ai/architecture/simulation-model.md) を参照
- tick の値（用語は [docs/index.md](../docs/index.md#tick-の数え方)）:
  - tick 番号 = `TickOutput.tick`（`Option<u64>`。tick を 1 つも完了していない初期状態は `None`）、`TesterResult.tick`
  - 完了 tick 数 = `Simulator::current_tick()`
- `replay_tick()` は出力キャッシュのセルだけを作り直し、`TickOutput.tick` は保つ

### `parser/`

- **`CircuitJson`** などの入力モデル ↔ `Circuit` を `TryFrom` で変換し、スキーマと内部モデルを隔離する。未知のフィールドは無視する
- サブ回路は、参照の事前検証（`validate_module_refs`）→ トポロジカルソート → 依存順に構築、の順で解決する
- **`simulate_to_output_json()`** / **`output_json_to_string()`**: シミュレーション出力 JSON

### `view/`、`platform/`、`bin/lgcell2/`

- `ViewRenderer` はセル状態と tick 数からフレーム文字列を作るだけで、端末を知らない。端末操作は `platform::console::Console` に閉じ込め、`bin/lgcell2/view.rs` が両者をつなぐ
- CLI の使い方は [docs/cli.md](../docs/cli.md) と [docs/view-mode.md](../docs/view-mode.md)

### `wasm_api/`

- `WasmSimulator.fromJson()` と旧 API は `parser::json::parse_circuit_json` を使う。型付きコンストラクタは `WasmCircuitInput` を `CircuitJson` に変換してから同じ `TryFrom` を通す

## 主要な設計パターン

1. **イミュータブル Circuit + ミュータブル SimulatorSimple**: `Circuit` は構築後不変。`SimulatorSimple` が変更可能な状態を管理する
2. **座標順序ベースのシミュレーション**: `Pos` の `Ord` が処理順を決定し、ワイヤ遅延も自動決定される。明示的な遅延宣言は不要
3. **ステップ実行エンジン**: async/await を使わずに中断・再開できる明示的なステートマシン
4. **JSON スキーマの分離**: `CircuitJson` ↔ `Circuit` を `TryFrom` で変換し、スキーマと内部実装を隔離する

## テスト構成

- 各モジュールに `*_tests.rs` を配置する（Unit-Fake テスト）
- 統合テスト: `tests/circuit_tests.rs` が、`build.rs` で `resources/tests/test-manifest.yaml` から生成したテスト関数を include する
  - `type: simulation`: `resources/tests/simulation/**`（`circuit.json` と `check.json`）を実行し、期待値と比較する
  - `type: parse_error`: `resources/tests/parse_error/**`（`circuit.json` と `expected.json`）で、エラーコード（`code`）・サブ回路パス（`sub_circuit_path`）と、メッセージの部分一致（`error_contains`）を検証する
  - 実行ロジックは `tests/test_helpers.rs`
- 外部リソースへのアクセスやファイル作成を伴うテストは必ずモックを使用する
- Mock ライブラリによるメソッド差し替えは禁止。スタブ・依存性注入を使う
