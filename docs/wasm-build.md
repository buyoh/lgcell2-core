# WASM ビルドとテスト

lgcell2-core は feature flag により WASM ターゲットへのビルドに対応しています。

## 前提条件

以下のツールが必要です。

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
```

Node.js（動作確認テスト用）も必要です。

## Feature flag 構成

| Feature | 内容 | デフォルト |
|---------|------|-----------|
| `cli` | clap 等の CLI 専用依存 | 有効 |
| `wasm` | wasm-bindgen / tsify-next / serde-wasm-bindgen | 無効 |

- `cargo build` / `cargo test` は `cli` feature が有効な状態で動作します（従来通り）。
- WASM ビルドでは `--no-default-features --features wasm` を指定し、CLI 依存を除外します。

## ビルド

### ビルドスクリプト

```bash
./build-wasm.sh
```

release / debug 両方のパッケージを生成します。debug ビルドをスキップする場合は:

```bash
NO_DEBUG=true ./build-wasm.sh
```

### 出力先

| ディレクトリ | ビルド種別 |
|-------------|-----------|
| `pkg/` | release（`wasm-release` プロファイル、wasm-opt 最適化済み） |
| `pkg-dev/` | debug |

いずれも `.gitignore` で除外されています。

### 手動ビルド

```bash
# release
wasm-pack build --profile wasm-release --target bundler --no-default-features --features wasm

# debug
wasm-pack build --dev --out-dir pkg-dev --target bundler --no-default-features --features wasm
```

### ビルドプロファイル

WASM とネイティブ CLI で release 向けのプロファイルを分けています（`Cargo.toml`）。

| プロファイル | 用途 | 主な設定 |
|---|---|---|
| `release` | ネイティブ CLI（`cargo build --release`） | 速度優先（opt-level 3）、LTO、panic = unwind |
| `wasm-release` | WASM release（`wasm-pack build --profile wasm-release`） | `release` を継承し、opt-level = "z"、panic = "abort" |

`--profile` を付けずに `wasm-pack build` を実行すると、CLI 向けの `release` プロファイルが使われ、成果物が大きくなります。
wasm-opt の引数は `[package.metadata.wasm-pack.profile.custom]` に書きます。wasm-pack は、`--profile` で指定したプロファイルに対して `profile.release` ではなく `profile.custom` を参照するためです。
この挙動は wasm-pack 0.14.0 で確認しています。wasm-pack を更新したときは、`pkg/` の `.wasm` のサイズが変わっていないこと（`-Oz` が効いていること）を確認してください。

wasm-pack は内部で `cargo build --lib --target wasm32-unknown-unknown` を実行するため、事前の `cargo build` は不要です。

出力形式は `--target bundler`（ES Modules）です。

コンパイルが通るかだけを確認する場合は、wasm-pack を使わずに次を実行します。

```bash
cargo check --no-default-features --features wasm --lib --target wasm32-unknown-unknown
```

## WASM API

`src/wasm_api/` で定義されます。TypeScript の型定義はビルド後の `pkg/lgcell2_core.d.ts` に出力されます。

- ステートレス API: `simulate`（`src/wasm_api/legacy.rs`）
- ステートフル API: `WasmSimulator`（`src/wasm_api/simulator.rs`、型は `src/wasm_api/types.rs`）

エラーはいずれも例外（`Error`）としてスローされます。

tick 番号・tick 数を表す値（`simulate` の `ticks`、`run` の `ticks`、`currentTick`、`WasmTickResult.tick`）はすべて `bigint` です。`number` を渡すと `TypeError` になります（ただし文字列や真偽値は `BigInt` に変換されて受け付けられるため、主な防御は TypeScript の型定義です）。

### `simulate(circuit_json: string, ticks: bigint): string`

回路 JSON を受け取り、シミュレーション結果 JSON を返します。`ticks` は `BigInt` で渡します。

- `circuit_json` — 回路定義 JSON 文字列（[回路 JSON 仕様](spec/circuit-json.md) 参照）
- `ticks` — シミュレーションする tick 数（`BigInt`）
- 戻り値 — シミュレーション結果 JSON 文字列
- エラー時は例外をスローします

```javascript
const result = simulate(circuitJson, 3n);
const parsed = JSON.parse(result);
// parsed.ticks: Array — 各 tick のセル状態
// parsed.ticks[0].tick === 0
```

### `WasmSimulator`

回路を保持し、tick 単位またはセル単位（ステップ）で実行できるステートフルなシミュレータです。

```javascript
const sim = WasmSimulator.fromJson(circuitJson);
const result = sim.run(3n);          // 3 tick 実行して最終状態を返す（bigint）
console.log(result.tick, sim.currentTick);

// UI をブロックしないよう、少しずつ進める
const step = sim.runSteps(1000);
if (!step.completed) {
  // setTimeout 等で再度 runSteps を呼ぶ
}

sim.setCell(0, 0, true);
const value = sim.getCell(1, 0);
sim.free();
```

#### 構築

| API | 説明 |
|---|---|
| `new WasmSimulator(input: WasmCircuitInput)` | 型付きの回路データから構築する |
| `WasmSimulator.fromJson(circuitJson: string)` | 回路 JSON 文字列（[回路 JSON 仕様](spec/circuit-json.md)）から構築する |

#### 実行・状態

| API | 説明 |
|---|---|
| `run(ticks: bigint): WasmTickResult` | 指定 tick 数を実行し、最終状態を返す |
| `runSteps(maxSteps: number): WasmStepRunResult` | 最大 `maxSteps` セル分だけ処理を進める。1 ステップはサブ回路を展開した後のセル 1 個（モジュールの内部セルも 1 個ずつ数える）なので、1 回の呼び出しのコストは `maxSteps` に比例する。tick が完了した時点で止まり `completed: true` を返す |
| `currentTick: bigint`（読み取り専用） | 完了した tick 数 |
| `isUpdating: boolean`（読み取り専用） | tick の途中かどうか。`true` の間、`getState()` / `getCell()` は前 tick の値を含む |
| `getState(): WasmCellState[]` | 全セルの状態を返す |
| `getCell(x: number, y: number): boolean \| undefined` | 指定セルの値を返す。セルがなければ `undefined` |
| `setCell(x: number, y: number, value: boolean): void` | 指定セルの値を設定する（入力注入用）。存在しないセルなら例外 |
| `free(): void` | wasm 側のメモリを解放する |

#### 入力型

| 型 | フィールド |
|---|---|
| `WasmCircuitInput` | `wires: WasmWireInput[]`、`generators?: WasmGeneratorInput[]`、`modules?: WasmModuleInput[]`、`sub_circuits?: Map<string, WasmSubCircuitInput>` |
| `WasmWireInput` | `src: [number, number]`、`dst: [number, number]`、`kind: "positive" \| "negative"` |
| `WasmGeneratorInput` | `target: [number, number]`、`pattern: string`（`0` / `1` の列）、`loop?: boolean` |
| `WasmModuleInput` | `type: string`（現状 `"sub"` のみ有効）、`sub_circuit: string \| undefined`、`input: [number, number][]`、`output: [number, number][]` |
| `WasmSubCircuitInput` | `wires: WasmWireInput[]`、`sub_input: [number, number][]`、`sub_output: [number, number][]`、`modules?: WasmModuleInput[]` |

#### 戻り値型

| 型 | フィールド |
|---|---|
| `WasmTickResult` | `tick: bigint`、`cells: WasmCellState[]` |
| `WasmStepRunResult` | `steps_executed: number`、`ticks_completed: number`（0 または 1）、`completed: boolean` |
| `WasmCellState` | `x: number`、`y: number`、`value: boolean` |

#### 既知の制約

- `new WasmSimulator(input)` と `fromJson` では受け付ける回路の形が異なります。`new` は Input を `generators`、サブ回路を `sub_circuits` で受け取り、Output（Tester）は指定できません。`fromJson` は回路 JSON 仕様に従います。

## エラー

`simulate`、`WasmSimulator` の `constructor` / `fromJson()` / `setCell()` は、失敗すると `Error` インスタンスを throw します。`message` に加えて、[構造化されたエラー情報](spec/circuit-json.md#構造化されたエラー情報) と同じプロパティを持ちます。TypeScript では、生成される `.d.ts` がエクスポートする `WasmErrorInfo` を使い、`Error & WasmErrorInfo` として扱えます。

```typescript
// 生成される WasmErrorInfo
interface WasmErrorInfo {
  code: string;                    // 安定したエラーコード（例: "self-loop"）
  message: string;                 // 文言は互換性の対象外
  sub_circuit_path: string[];      // サブ回路定義名（外側から）
  pos: [number, number] | null;    // 関係するセル（サブ回路内なら定義内の座標）
  line: number | null;             // JSON エラーの行（1 始まり）
  column: number | null;           // 行頭からのバイト数（EOF では 0 もありうる）
}
```

```javascript
try {
  simulate(circuitJson, 3n);
} catch (e) {
  if (e.code === "self-loop") {
    // e.pos のセルを強調する、など
  }
}
```

コードの一覧は [spec/circuit-json.md の「制約とエラー」](spec/circuit-json.md#制約とエラー) を参照してください。ほかに、シミュレーション出力 JSON の生成失敗（`output`）と `setCell()` で存在しないセルを指定した場合（`unknown-cell`）があります。

型付きコンストラクタ（`new WasmSimulator(input)`）で、`input` が型定義に合わない（必須フィールドの欠落など）場合は、引数の変換時に tsify が throw するため、この形式になりません。

## テスト

### Rust ユニットテスト

```bash
# wasm feature 有効で Rust テストを実行
cargo test --no-default-features --features wasm --lib
```

wasm feature 限定のコードは `cargo test`（default feature）ではコンパイルされません。CI（`.github/workflows/ci.yml`）では上記テストに加え、`cargo check --target wasm32-unknown-unknown --no-default-features --features wasm --lib` を実行し、feature 別ビルドの退行を検知します。

### Node.js 動作確認テスト

WASM ビルド後に実行します。

```bash
./build-wasm.sh
node tools/wasm-test/test.mjs
```

テスト内容:

- 基本的なシミュレーション実行（tick 数の検証）
- `simulate_n` が export されていないこと
- `WasmSimulator` の `run` の戻り値の `tick` と `currentTick` が `bigint` であること、`run` に `number` を渡すと `TypeError` になること
- 不正 JSON 入力でエラーが返ること
- 不正ワイヤ種別でエラーが返ること
- throw されたエラーの `code` / `line` / `sub_circuit_path` / `pos`（`simulate`、`WasmSimulator.fromJson()`、`setCell()`）
