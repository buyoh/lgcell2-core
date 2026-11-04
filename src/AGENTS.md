# src/ ソースコード構成ガイド

## 概要

LGCELL2-Core は、論理回路をグリッドベースの有向グラフとして表現し、ステップ実行可能なシミュレーションを提供する Rust ライブラリである。セル（ノード）とワイヤ（辺）で回路を構成し、OR ロジックによる信号合成で NAND ゲート（万能ゲート）を実現する。

wasm ライブラリとしても native バイナリとしても動作する。

このドキュメントはファイル配置と依存関係の案内に留める。データモデルやシミュレーションの詳細は `docs-ai/architecture/` を参照する（[index.md](../docs-ai/architecture/index.md)）。

## ディレクトリ構造と役割

```text
src/
├── lib.rs                  # クレートルート（モジュール公開）
├── base/                   # 共通の基本型（内部依存なし）
│   ├── pos.rs              # グリッド座標 Pos
│   ├── rect.rs             # 矩形領域 Rect（ビューポート出力用）
│   └── error.rs            # CircuitError, ParseError, FormatError, SimulationError
├── circuit/                # 回路データモデル
│   ├── circuit.rs          # 回路全体 Circuit（構築時検証）
│   ├── wire.rs             # ワイヤ定義 Wire, WireKind
│   ├── builder.rs          # CircuitBuilder（セルの自動登録）
│   ├── module.rs           # サブ回路インスタンス ResolvedModule
│   ├── component.rs        # Input / Output enum と InputComponent / OutputComponent trait
│   ├── input_com/
│   │   └── generator.rs    # Generator（tick ごとのパターン注入）
│   └── output_com/
│       └── tester.rs       # Tester（期待値検証）
├── parser/
│   └── json.rs             # JSON スキーマ（CircuitJson）と Circuit への変換、サブ回路解決、出力 JSON
├── simulation/
│   ├── engine.rs           # Simulator trait と型定義（StepResult, TickOutput, OutputFormat）
│   └── engine_simple.rs    # SimulatorSimple 実装
├── view/
│   └── renderer.rs         # 回路のテキスト描画 ViewRenderer
├── platform/               # cli feature のみ
│   └── console.rs          # 端末操作の抽象 Console trait と CrosstermConsole
├── wasm_api/               # wasm feature のみ
│   ├── legacy.rs           # simulate / simulate_n（ステートレス API）
│   ├── simulator.rs        # WasmSimulator（ステートフル API）
│   └── types.rs            # JS とやり取りする型（tsify）
└── bin/lgcell2/            # CLI（cli feature）
    ├── main.rs             # エントリポイント（JSON 出力モード）
    └── view.rs             # ビューモード（-v）
```

上の図では `mod.rs` と `*_tests.rs` を省略している。Unit テストはテスト対象と同じディレクトリに `<対象>_tests.rs` として置く（一部の小さなモジュール、`circuit/builder.rs` と `wasm_api/simulator.rs` はインラインの `mod tests` を持つ）。

## モジュール間の依存関係

本番コード（`*_tests.rs` を除く）の `use crate::...` に基づく。

```text
bin/lgcell2 ──→ parser, simulation, view, platform, circuit
wasm_api    ──→ parser, simulation, circuit, base
parser      ──→ simulation, circuit, base
view        ──→ circuit（セル値は HashMap<Pos, bool> で受け取る）
simulation  ──→ circuit, base
circuit     ──→ base
base        ──→ (内部依存なし)
platform    ──→ (内部依存なし)
```

## 各モジュールの詳細

### `base/` — 共通の基本型

- **`Pos`**: グリッド座標 `(x: i32, y: i32)`。`Ord` は `(x, y)` の辞書順で導出され、この順序がシミュレーションの処理順序とワイヤ遅延を決定する。`circuit` からも再エクスポートされる。
- **`Rect`**: 矩形領域。`OutputFormat::ViewPort` で出力するセルを絞り込む。
- **エラー型**: 回路の構築時検証（`CircuitError`）、JSON の解析（`ParseError`）、文字列表現の変換（`FormatError`）、シミュレーション操作（`SimulationError`）。

### `circuit/` — 回路データモデル

- **`Circuit`**: 回路全体の不変定義。セル、ワイヤ、Input / Output、モジュールを保持し、構築時に検証する（`with_components` / `with_modules`）。検証項目は [data-model.md](../docs-ai/architecture/data-model.md) を参照。
- **`Wire` / `WireKind`**: 有向辺と極性（`Positive` / `Negative`）。
- **`CircuitBuilder`**: ワイヤの端点からセルを自動登録して `Circuit` を組み立てる。
- **`ResolvedModule`**: サブ回路インスタンス。子回路と、親側・子側の入出力ポートを持つ。
- **`Input` / `Output`**: 入力コンポーネント（`Generator`）と出力コンポーネント（`Tester`）。

### `parser/` — JSON 入出力

- **`CircuitJson` 等**: 回路 JSON のスキーマに対応する入力モデル。`TryFrom<CircuitJson> for Circuit` で内部モデルに変換し、サブ回路の依存順の解決と検証もここで行う。
- **`parse_circuit_json()`**: JSON 文字列 → `Circuit`。
- **`simulate_to_output_json()` / `output_json_to_string()`**: シミュレーション結果の出力 JSON モデルの生成と文字列化。

### `simulation/` — シミュレーションエンジン

- **`Simulator`**: シミュレーションエンジンの公開インターフェース（trait）。`step()` / `tick()` / `run()` / `run_with_snapshots()` / `run_with_verification()` などを持つ。
- **`SimulatorSimple`**: `Simulator` の標準実装。サブ回路はモジュールごとに子の `SimulatorSimple` で階層的にシミュレーションする。
- 伝搬ルール・ステップ実行の詳細は [simulation-model.md](../docs-ai/architecture/simulation-model.md) を参照。

### `view/` — テキスト描画

- **`ViewRenderer`**: ビューポートの位置を持ち、セル値の `HashMap<Pos, bool>` からグリッドとステータスバーの文字列を生成する。端末には依存しない。

### `platform/` — 端末操作（cli feature）

- **`Console`**: 端末サイズ取得、alternate screen の出入り、フレーム書き込み、キー入力待ちを抽象化する trait。テストではスタブ実装に差し替える。
- **`CrosstermConsole`**: crossterm による実装。

### `wasm_api/` — wasm エクスポート（wasm feature）

- **`simulate` / `simulate_n`**: 回路 JSON と tick 数から結果 JSON を返すステートレス API。
- **`WasmSimulator`**: JS 側から tick・ステップ単位で操作できるステートフル API。
- 公開 API の一覧は `docs/wasm-build.md` を参照。

### `bin/lgcell2/` — CLI（cli feature）

`clap` による CLI。ファイルまたは stdin から回路 JSON を読み込む。

- 既定: `--ticks` で指定した tick 数（省略時 100）を実行し、結果を JSON で stdout に出力する
- `-v` / `--view`: 端末上で回路を表示し、自動 tick・一時停止・スクロールを行うビューモード

## 主要な設計パターン

1. **イミュータブル Circuit + ミュータブル SimulatorSimple**: `Circuit` は構築後不変。`SimulatorSimple` が変更可能な状態を管理する。
2. **座標順序ベースのシミュレーション**: `Pos` の `Ord` が処理順を決定し、ワイヤ遅延も自動決定される。明示的な遅延宣言は不要。
3. **ステップ実行エンジン**: セル 1 個単位で処理位置を保持する明示的なステートマシン。async/await を使わずに Web 上での中断・再開に対応。
4. **JSON スキーマの分離**: `CircuitJson` ↔ `Circuit` を `TryFrom` で変換し、スキーマと内部実装を隔離する。
5. **端末の抽象化**: ビューモードは `Console` trait 経由で端末を操作し、テストではスタブで置き換える。

## テスト構成

- 各モジュールに `*_tests.rs` を配置（Unit-Fake テスト）
- `tests/circuit_tests.rs` が、`build.rs` の生成するテスト関数を取り込む（Feature-Fake テスト）
  - テストの一覧は `resources/tests/test-manifest.yaml` で定義する
  - simulation 型: `resources/tests/simulation/**/circuit.json` と `check.json`（ケースごとの初期値・期待値）
  - parse_error 型: `resources/tests/parse_error/**/circuit.json` と `expected.json`（期待するエラーメッセージ）
  - 実行ロジックは `tests/test_helpers.rs`
- 外部リソースへのアクセスやファイル作成を伴うテストは必ずモックを使用
- Mock ライブラリによるメソッド差し替えは禁止。スタブ・依存性注入を使う
