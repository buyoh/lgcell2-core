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
│   ├── js_number.rs    #   JS の数のエラーメッセージ用の表示（format_js_number）
│   ├── error.rs        #   エラー型 CircuitError / FormatError / ParseError（JsonError）/ SimulationError と code()
│   └── error_info.rs   #   ErrorInfo（code・message・sub_circuit_path・pos・console_name・console_component_index 等の構造化エラー情報）
├── circuit/            # 回路データモデル（base に依存）
│   ├── wire.rs         #   Wire, WireKind
│   ├── port.rs         #   PortColumn（ポート列の値オブジェクト）
│   ├── body.rs         #   CircuitBody（セル・ワイヤ・モジュールの構造。ルートと定義で共通。resolve_path / resolve_def）
│   ├── circuit.rs      #   Circuit（ルート回路 = CircuitBody + コンポーネント + コンソール。構築後は不変）
│   ├── def.rs          #   SubCircuitDef（定義。Arc で共有）、DefComponents（定義の中の UI コンポーネント）
│   ├── module.rs       #   ModuleInstance（定義を親に配置したモジュール）
│   ├── limits.rs       #   ExpandedSize / ExpansionLimits（展開サイズと上限）
│   ├── builder.rs      #   CircuitBuilder（ワイヤ等からセルを推論して Circuit / CircuitBody を組み立てる）
│   ├── component.rs    #   Input / Output コンポーネントの enum と trait
│   ├── component_check.rs # コンポーネントの検証（check_input_targets / check_display_footprints。ルートと定義で共通）
│   ├── input_com/      #   入力コンポーネント
│   │   ├── generator.rs    # Generator
│   │   ├── button.rs       # Button, ButtonKind（toggle_btn / pulse_btn / push_btn）
│   │   ├── clock.rs        # Clock, ClockInterval（clock。8 種類の間隔）
│   │   └── random_input.rs # RandomInput（rand_in）
│   ├── output_com/     #   出力コンポーネント
│   │   ├── tester.rs       # Tester
│   │   ├── cell_light.rs   # CellLight
│   │   └── cell_color3_light.rs # CellColor3Light（2×2 の 3 bit カラーライト）
│   ├── console/        #   コンソール（GUI 向けの操作画面の配置。シミュレーションには使わない）
│   │   ├── layout.rs       # ConsoleLayout / ConsoleComponent などの型と幾何の検証（ConsoleLayout::new）
│   │   ├── name.rs         # ConsoleName（空でない名前）、check_console_names（名前の一意性）
│   │   └── refs.rs         # check_console_refs（回路への参照の検証）、UiComponentLookup（参照先の種類の解決）
│   └── flat/           #   FlatCircuit（サブ回路をインライン展開した回路）と flatten
├── simulation/         # シミュレーションエンジン（base, circuit に依存）
│   ├── engine.rs       #   Simulator trait, StepResult, TickOutput, TesterResult, OutputFormat
│   ├── engine_simple.rs#   SimulatorSimple（標準実装）
│   ├── output.rs       #   OutputProjector（出力形式に合わせて展開セルの値から TickOutput を切り出す）
│   ├── tester.rs       #   TesterVerifier（テスターの対象の展開セルを解決し、値の配列から検証する）
│   ├── button.rs       #   ButtonInputs（ボタンの値と対象の展開セル）
│   ├── clock.rs        #   ClockInputs（clock の対象の展開セルと間隔ごとの状態。経過時間で切り替える）、duration_from_millis
│   ├── random.rs       #   RandomInputs（rand_in の対象の展開セルとシード）
│   ├── input_override.rs #   InputOverrides（強制した入力コンポーネントの値）
│   ├── random_bits.rs  #   rand_in の値を決める状態のないハッシュ関数、DEFAULT_RANDOM_SEED
│   ├── output_components.rs # OutputComponents（出力コンポーネントの一覧。GUI 向け）
│   └── report.rs       #   シミュレーション出力 JSON を tick ごとに書き出す（write_simulation_output）
├── scenario/           # シナリオ（操作の列・期待値・観測）の読み込みと実行（base, circuit, simulation に依存。エラーは base/error.rs の ScenarioError）
│   ├── schema.rs       #   シナリオ JSON の DTO（未知のフィールドはエラー）
│   ├── model.rs        #   Scenario（ドメイン）。TryFrom<ScenarioJson> で値の範囲と参照の書き方を検証
│   ├── resolve.rs      #   ResolvedScenario（インスタンス・セル・ボタン・コンソールの参照を回路に対して解決）
│   ├── runner.rs       #   ScenarioRun（入口）、ScenarioSink trait（出力先）、ScenarioSummary
│   └── jsonl.rs        #   JsonLinesSink（JSON Lines で Write に書く）
├── parser/             # 回路 JSON の読み込み（base, circuit に依存）
│   ├── schema.rs       #   回路 JSON（スキーマ v2）の DTO。WASM の型付き入力も兼ねる（wasm feature で Tsify）
│   ├── json.rs         #   入口: 文字列 → CircuitJson → Circuit（parse_circuit_json / circuit_from_json / TryFrom）
│   ├── defs.rs         #   定義（defs）の解決: 参照の検証、トポロジカルソート、循環の検出、構築
│   ├── console.rs      #   コンソールの変換: ConsoleJson[] → ConsoleLayout[]（consoles_from_json）
│   ├── unknown_fields.rs # 未知のフィールドの検出（find_unknown_fields）。既知のキーの表は schema.rs の DTO と対応させる
│   └── convert.rs      #   要素の変換: ワイヤ・座標・パターン（DTO → ドメインの型）
├── view/               # TUI 描画（circuit に依存。端末にもシミュレータにも依存しない）
│   └── renderer.rs     #   ViewRenderer
├── platform/           # 端末入出力（cli feature のみ）
│   ├── console.rs      #   Console trait と crossterm 実装、端末を復元する panic hook
│   └── terminal_guard.rs#  TerminalGuard（alternate screen 区間のガード。Drop で復元）
├── wasm_api/           # WASM エクスポート（wasm feature のみ。base, circuit, parser, simulation に依存）
│   ├── simulator.rs    #   WasmSimulator（ステートフル API）
│   ├── legacy.rs       #   simulate（JSON 文字列を返す旧 API）
│   ├── coord.rs        #   JS の数の座標 → Pos（pos_from_js。i32 で表せない値はエラー）
│   ├── number.rs       #   JS の number → runSteps のステップ数（u32 の範囲外・整数でない値を拒否）
│   ├── error.rs        #   ErrorInfo → throw する Error オブジェクト
│   └── types.rs        #   TS 型を生成する出力型・WasmExpansionLimits（tsify）
└── bin/lgcell2/        # CLI（cli feature のみ）
    ├── main.rs         #   入口（run）。通常モード（JSON 出力）とシナリオモード（JSON Lines）
    ├── args.rs         #   引数（Cli）と実行モードの決定（select_mode）
    ├── io.rs           #   CliIo trait（標準入出力・ファイル）と RealIo。テストはフェイク
    ├── inspect.rs      #   診断モード（--inspect。遅延ワイヤと未知のフィールドの一覧）
    ├── error.rs        #   CliError、警告と標準エラー出力の形式（--error-format）
    └── view.rs         #   ビューモード（--view）
```

## モジュール間の依存関係

```text
bin/lgcell2 ──→ scenario, parser, simulation, view, platform, circuit, base
wasm_api    ──→ parser, simulation, circuit, base
parser      ──→ circuit, base
view        ──→ circuit, base
scenario    ──→ simulation, circuit, base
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

- **`CircuitBody`**: セル（処理順にソート済みの `Vec<Pos>`）、ワイヤ、モジュールを持つ不変の構造。`incoming`（dst → ワイヤインデックス）・展開サイズ（`ExpandedSize`）を事前計算する。構築時に self-loop・重複ワイヤ・モジュール出力の制約を検証する
- **`Circuit`**: 実行できるルート回路。`CircuitBody` と入出力コンポーネントを持ち、コンポーネントの制約と展開サイズの上限を検証する。構築の入口は `Circuit::from_parts()` と `CircuitBuilder` の 2 つ
- **`SubCircuitDef`** / **`ModuleInstance`** / **`PortColumn`**: 定義（`Arc` で共有）、定義の配置、ポート列。ドメインの不変条件は各コンストラクタで検証する（[data-model.md](../docs-ai/architecture/data-model.md#構築時検証の配置)）
- **`Input` / `Output`**: 入力コンポーネント（`Generator`・`Button`・`RandomInput`・`Clock`）と出力コンポーネント（`Tester`・`CellLight`・`CellColor3Light`）。generator・tester のパターンは空でない。UI コンポーネント（ボタン・rand_in・clock・cell_light・cell_color3_light）は定義にも置け（`DefComponents`）、インスタンスごとに実体化される
- **`ConsoleLayout`**（`console/`）: 回路 JSON の `consoles[]` の 1 つ（名前 `ConsoleName`・タイトル・ビューポート・部品）。`Circuit::with_consoles` で付け、`Circuit::consoles()` で読む。名前は `ConsoleName::new`（空でない）と `check_console_names`（一意）、幾何は `ConsoleLayout::new`、参照（ボタン・表示コンポーネント・インスタンスパス）は `check_console_refs` が検証する。`UiComponentLookup` は参照の検証と WASM の `getConsoles` で共有する（[data-model.md](../docs-ai/architecture/data-model.md#コンソールconsolelayout)）
- **`flat::FlatCircuit`** / **`flat::flatten`**: サブ回路を名前空間付きでインライン展開した回路。展開セル（`CellAddr`）を処理順に並べ、入力ワイヤを CSR で持つ。インスタンスパス（名前のあるモジュールを `/` でつないだもの）を `instance_by_path`、(インスタンス, ローカル座標) を `index_of` で展開セルに対応づける

### `simulation/`

- **`Simulator`** trait と **`SimulatorSimple`**: 構築時に `FlatCircuit` を作り、`prev_cell_values`（前 tick の値）と `cell_values`（現在の値）を展開セルごとの `Vec<bool>` で持ち、展開セル 1 個ずつ（`step()`）処理する。`cell_index` で処理位置を保持し、Web 上での中断・再開に対応する。`Simulator` trait と `TickOutput` はルートのセルだけを扱い、インスタンスの中はインスタンスパスで指す `SimulatorSimple` のメソッド（`instance_cell()`・`set_instance_cell()`・`set_button()`・`set_input_override()`）と tester で扱う
- 伝搬ルールの詳細は [docs/index.md](../docs/index.md#回路の動作原理) と [docs-ai/architecture/simulation-model.md](../docs-ai/architecture/simulation-model.md) を参照
- tick の値（用語は [docs/index.md](../docs/index.md#tick-の数え方)）:
  - tick 番号 = `TickOutput.tick`（`Option<u64>`。tick を 1 つも完了していない初期状態は `None`）、`TesterResult.tick`
  - 完了 tick 数 = `Simulator::current_tick()`
- `replay_tick()` は出力キャッシュのセルだけを作り直し、`TickOutput.tick` は保つ
- `apply_inputs()` は tick の開始時に generator → ボタン（`ButtonInputs`）→ rand_in（`RandomInputs`）→ clock（`ClockInputs`）の順に書き込み、最後に `set_input_override()` で強制した値（`InputOverrides`）で上書きする。rand_in の値は（シード, インスタンスパス, 座標, tick）だけで決まり、シードは `set_random_seed()`（既定値 `DEFAULT_RANDOM_SEED` = 0）
- clock の値は経過時間で決まる。経過時間（初期値 0）はホストが `advance_time()` で進め、コアは時計を読まない。clock は間隔ごとに状態（`ClockPhase`）を持つ（[simulation-model.md](../docs-ai/architecture/simulation-model.md#clockclockinputsと経過時間)）

### `parser/`

- **`schema::CircuitJson`** などの DTO ↔ `Circuit` を `TryFrom`（上限は `ExpansionLimits::DEFAULT`）または `circuit_from_json`（引き下げた上限）で変換し、スキーマと内部モデルを隔離する。未知のフィールドは無視するが、旧スキーマ（v1）のフィールドは serde の段階でエラーにする
- 定義は、参照の事前検証（`validate_module_refs`）→ トポロジカルソート → 依存順に `SubCircuitDef::new` で構築、の順で解決する。検証は各型のコンストラクタが行い、parser は変換と名前の解決だけを行う
- `find_unknown_fields` は回路の読み込みとは独立で、CLI だけが呼ぶ（読み込みは未知のフィールドを無視する）
- コンソールは `circuit_from_json` が回路の構築・展開サイズの判定の後に `consoles_from_json`（全コンソールの名前 → 名前の一意性 → 各コンソールの幾何）→ `Circuit::with_consoles`（参照の検証）の順で付ける
- モジュールの依存は `json` → `defs` / `console` → `convert` → `schema`（上位は下位を直接使ってよい。逆向きの依存はない）
- シミュレーション出力 JSON（`write_simulation_output()`。tick ごとに書き出し、全 tick をメモリに溜めない）は parser ではなく `simulation::report` にある。parser は simulation に依存しない

### `scenario/`

- 仕様は [docs/spec/scenario.md](../docs/spec/scenario.md)。CLI の `--scenario` とリソーステスト（`tests/support/test_helpers.rs`）が同じ `ScenarioRun` を使う
- `ScenarioRun::new` がすべての参照を解決して誤りを報告するので、実行中に起きるエラーは `ScenarioSink`（出力先）のものだけ
- 回路は `Circuit` で受け取り、parser に依存しない

### `view/`、`platform/`、`bin/lgcell2/`

- `ViewRenderer` はセル状態と tick 数からフレーム文字列を作るだけで、端末を知らない。端末操作は `platform::console::Console` に閉じ込め、`bin/lgcell2/view.rs` が両者をつなぐ
- CLI の入出力は `CliIo`（`bin/lgcell2/io.rs`）を通す。`run` の結果（`ExitStatus`・`CliError`）と出力は、フェイクの `CliIo` で `main_tests.rs` が確かめる。引数の組み合わせの検証は `args.rs` の `select_mode`
- CLI の使い方は [docs/cli.md](../docs/cli.md) と [docs/view-mode.md](../docs/view-mode.md)

### `wasm_api/`

- `WasmSimulator.fromJson()` と旧 API は回路 JSON 文字列をパースする。型付きコンストラクタは `JsValue` を `serde_wasm_bindgen` で同じ `CircuitJson` に変換し、同じ変換を通す（tsify の `from_wasm_abi` は使わない。変換の失敗もコード `json` の構造化エラーにするため）
- `limits` 引数（`WasmExpansionLimits`）で展開サイズの上限を引き下げられる。`getCellPositions()` / `getValues()` は状態を型付き配列で返す
- `getConsoles()` は回路のコンソールを `WasmConsole` の配列（回路 JSON の `consoles` の順）で返す。button・light の `kind` は `UiComponentLookup` で解決する

## 主要な設計パターン

1. **イミュータブル Circuit + ミュータブル SimulatorSimple**: `Circuit` は構築後不変。`SimulatorSimple` が変更可能な状態を管理する
2. **座標順序ベースのシミュレーション**: `Pos` の `Ord` が処理順を決定し、ワイヤ遅延も自動決定される。回路 JSON の `expect_delayed` は座標で決まる遅延と照合するだけの宣言で、`Wire` には持たせない
3. **ステップ実行エンジン**: async/await を使わずに中断・再開できる明示的なステートマシン
4. **JSON スキーマの分離**: `CircuitJson` ↔ `Circuit` を `TryFrom` で変換し、スキーマと内部実装を隔離する

## テスト構成

- 各モジュールに `*_tests.rs` を配置する（Unit-Fake テスト）
- 統合テスト: `tests/circuit_tests.rs` は `harness = false` の自作ランナーで、実行時に `resources/tests/test-manifest.yaml` を読み、エントリごと（simulation 型は `check.json` のケースごと）にテストを実行する。テスト名は simulation 型が `<name>::<case>`、scenario 型と parse_error 型が `<name>`。`cargo test <filter>`（部分一致）、`--exact`、`--skip`、`--list` が使える。JSON 出力（`--format json`）と、IDE のテストエクスプローラーからの個別実行には対応しない。build.rs はない（ライブラリのビルドはテストリソースを読まない）
  - `type: simulation`: `resources/tests/simulation/**`（`circuit.json` と `check.json`）を実行し、期待値と比較する。ケースはシナリオに変換して `ScenarioRun`（CLI の `--scenario` と同じランナー）で実行する。`initial` / `expected` のキーは `"x,y"`（ルート）か `"<インスタンスパス>:x,y"`、`events` はシナリオの `events`（docs/spec/scenario.md）、`seed` は rand_in のシード（ファイルとケースの両方に書ける。省略時 0）。ケースの `components` は回路の components を上書きする（`merge_case_components`）。`check.json` の `tick_duration_ms`（ファイルとケースの両方に書ける。省略時 0）は 1 tick ごとに進める経過時間（ミリ秒）で、tick `k` の開始時の経過時間は `k × tick_duration_ms` になる（clock のテスト用）。ケースが入力コンポーネント（generator・ボタン・rand_in・clock）を持つときは、置き換えたボタンを指すコンソールボタンの参照が壊れないよう、回路の `consoles` を空にして構築する（そのケースの `events` はコンソールを指せない）
  - `type: scenario`: `resources/tests/scenario/**`（`scenario.json`）を `circuit.json` に与え、出力（JSON Lines）を `expected.jsonl` と行ごとに比較する。`expected_error.json`（`code`・`error_contains`）を置くと、シナリオのエラーを検証する。マニフェストの `circuit` で、回路を別のディレクトリの `circuit.json` から読める（複製しないため）
  - `simulation/example/{calculator,life_game}` と `scenario/{calculator_keys,life_glider}` は `tools/samples/generate.py` の生成物（[tools/samples/README.md](../tools/samples/README.md)）。直接編集せず、スクリプトを直して作り直す
  - `type: parse_error`: `resources/tests/parse_error/**`（`circuit.json` と `expected.json`）で、エラーコード（`code`）・サブ回路パス（`sub_circuit_path`）と、メッセージの部分一致（`error_contains`）を検証する。`pos` / `console_name` / `console_component_index` はキーがあれば検証する（`null` なら `null` であること）
  - simulation 型・scenario 型の回路は、未知のフィールドが `check.json` の `unknown_fields`（省略時は空。scenario 型は常に空）と一致することも確かめる（simulation 型のテスト名は `<name>::circuit_json_unknown_fields`）
  - 実行ロジックは `tests/support/test_helpers.rs`（`tests/` 直下に置くと、空のテストターゲットとしても扱われるため）
- 外部リソースへのアクセスやファイル作成を伴うテストは必ずモックを使用する
- Mock ライブラリによるメソッド差し替えは禁止。スタブ・依存性注入を使う
