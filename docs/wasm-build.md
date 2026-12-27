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

WASM API（`simulate`、`WasmSimulator`、入出力の型、エラー）の仕様は [spec/wasm-api.md](spec/wasm-api.md) にまとめています。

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
- clock: `advanceTime` / `elapsedTime` と、`advanceTime` に負・`NaN`・`Infinity` を渡すと `invalid-time-advance` になること
- 不正 JSON 入力でエラーが返ること
- 不正ワイヤ種別でエラーが返ること
- throw されたエラーの `code` / `line` / `sub_circuit_path` / `pos`（`simulate`、`WasmSimulator.fromJson()`、`setCell()`）
- 整数でない・i32 の範囲外の座標で、`setCell()` / `setInteractiveInput()` が `invalid-coordinate` になり、`getCell()` / `getInstanceCell()` が `undefined` を返すこと
- 型付きコンストラクタが `fromJson` と同じ結果になること、変換の失敗もコード付きのエラーになること
- `getCellPositions()` / `getValues()` が型付き配列で、`getState()` と同じ順・同じ値であること
- `limits` 引数で上限を引き下げられること
- `getConsoles()` のコンソールボタンの `light`（参照先の種類が解決され、省略したときはキーがないこと）
- `getConsoles()` の light の `shape`（省略・`null` は `"circle"` に正規化し、常にキーがあること）
