# 回路 JSON ファイル仕様

回路を定義する JSON ファイルのフォーマットを規定します。回路 JSON のスキーマ・制約・エラーの正本はこのドキュメントです。

## 概要

回路 JSON（スキーマ v2）は、ワイヤ・コンポーネント（generator / tester / ボタン / rand_in / clock / cell_light / cell_color3_light）・モジュール・定義と、省略可能なコンソール（GUI 向けの操作画面）で構成されます。WASM の型付きコンストラクタ（`new WasmSimulator(input)`）も、同じ形の JS オブジェクトを受け取ります（[wasm-api.md](wasm-api.md)）。

セルは明示的に定義しません。次の座標から自動的に登録されます。

- ワイヤの端点（`s` / `d`）
- コンポーネントの `target`（tester の `instance` を指定したものを除く。cell_color3_light は 3 つの端子）
- モジュールのポート（`modules[].in` / `out`）
- 定義の中では、定義のポート（`defs.<name>.in` / `out`）と、定義の中のコンポーネントの `target`（cell_color3_light は 3 つの端子）

サブ回路の概念と動作は [sub-circuit.md](sub-circuit.md) を参照してください。

### 用語

| 概念 | 呼び方 | 回路 JSON | Rust の型 |
|---|---|---|---|
| 再利用できる回路テンプレート | **定義**（サブ回路定義） | `defs.<name>` | `SubCircuitDef` |
| 定義を親回路に配置したもの | **モジュール**（インスタンス） | `modules[]` | `ModuleInstance` |
| 定義側のポート（定義のローカル座標） | **定義ポート** | `defs.<name>.in` / `out` | `SubCircuitDef::input()` / `output()` |
| 親側のポート（親回路の座標） | **モジュールポート** | `modules[].in` / `out` | `ModuleInstance::input()` / `output()` |
| generator / tester / ボタン / rand_in / clock / cell_light / cell_color3_light | **コンポーネント** | `components[]` | `Input` / `Output` |
| toggle_btn / pulse_btn / push_btn | **ボタン**（UI コンポーネント） | `components[]`、`defs.<name>.components[]` | `Input::Button` |
| rand_in | **ランダム入力**（UI コンポーネント） | `components[]`、`defs.<name>.components[]` | `Input::Random` |
| clock | **クロック**（UI コンポーネント） | `components[]`、`defs.<name>.components[]` | `Input::Clock` |
| cell_light | **ライト**（UI コンポーネント） | `components[]`、`defs.<name>.components[]` | `Output::CellLight` |
| cell_color3_light | **カラーライト**（UI コンポーネント） | `components[]`、`defs.<name>.components[]` | `Output::CellColor3Light` |
| cell_light / cell_color3_light | **表示コンポーネント** | `components[]`、`defs.<name>.components[]` | `Output::CellLight` / `Output::CellColor3Light` |
| GUI 向けの操作画面 | **コンソール** | ルートの `consoles[]` | `ConsoleLayout`（一覧は `Circuit::consoles()`） |
| コンソールの識別子 | **コンソール名** | `consoles[].name` | `ConsoleName` |
| コンソールの表示名 | **タイトル** | `consoles[].title` | `ConsoleLayout::title()` |
| コンソールの基準サイズ | **ビューポート** | `consoles[].viewport` | `ConsoleSize` |
| コンソールの部品（button / light / window） | **コンソール部品** | `consoles[].components[]` | `ConsoleComponent` |
| コンソールライトの形（円 / 長方形） | **形** | `consoles[].components[].shape`（`light` のみ） | `ConsoleLightShape` |

コンソールの中のものは、回路の `components` と区別して「コンソール部品」と呼びます。コンソールの `button` を「コンソールボタン」、回路のボタン（`toggle_btn` など）を「ボタン」と呼び分けます。

エラーコードは互換性の対象なので、v1 の名前のまま残っています。`sub-input-*` / `sub-output-*` の `sub-input` / `sub-output` は、定義ポート（`defs.<name>.in` / `out`）を指します。`sub-circuit-not-found` の `sub-circuit` は定義を指します。

## スキーマ

### ルートオブジェクト

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `wires` | `Wire[]` | はい | ワイヤ定義の配列 |
| `components` | `Component[]` | いいえ | コンポーネント（generator / tester / ボタン / rand_in / clock / cell_light / cell_color3_light）の配列。既定値 `[]` |
| `modules` | `Module[]` | いいえ | モジュールの配列。既定値 `[]` |
| `defs` | `{ [name: string]: Def }` | いいえ | 定義のマップ（キー: 定義名）。既定値 `{}`。キーの重複はエラー |
| `consoles` | `Console[]` | いいえ | コンソール（[Console オブジェクト](#console-オブジェクト)）の配列。既定値 `[]`（コンソールなし）。配列の順が GUI の表示順（タブの順など）。`null` は `json` エラー |

### Wire オブジェクト

ワイヤは数が多いので、フィールド名と極性の値を 1 文字にしています（`s` = source、`d` = destination、`k` = kind）。

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `s` | `[i32, i32]` | はい | 入力元セルの座標 `[x, y]` |
| `d` | `[i32, i32]` | はい | 出力先セルの座標 `[x, y]` |
| `k` | `string` | はい | ワイヤの極性。`"p"`（positive）または `"n"`（negative）。[k の値](#k-の値)を参照 |
| `expect_delayed` | `bool` | いいえ | このワイヤの遅延の有無の宣言。座標で決まる遅延（`d < s` なら 1 tick 遅延。[index.md](../index.md#伝搬遅延)）と違えばエラー（`wire-delay-mismatch`）。省略すると検証しない |

- `expect_delayed` は確認のための宣言で、シミュレーションの結果は変えません。即時のつもりのワイヤに `"expect_delayed": false` を書いておくと、配置を変えて逆向きになったときにエラーで分かります。帰還のワイヤには `true` を書けます
- 遅延するワイヤの一覧は、CLI の `--inspect`（[cli.md](../cli.md#診断モード)）で得られます

### Component オブジェクト

`type` で種類を区別します。

#### generator

```json
{ "type": "generator", "target": [0, 0], "pattern": "0110", "loop": false }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `type` | `string` | はい | `"generator"` |
| `target` | `[i32, i32]` | はい | 値を書き込むセル |
| `pattern` | `string` | はい | `0` / `1` の並び。1 文字目が tick 0 の値 |
| `loop` | `bool` | いいえ | 既定値 `false` |

挙動:

- tick `t` の処理開始時に、target のセルへ `pattern[t]` を書き込みます（`loop: true` のときは `pattern[t mod len]`）
- `loop: false` で `t ≥ len` のときは、パターンの最後の値を出し続けます
- target は外部駆動セルです（[index.md](../index.md#セル値の合成)）

#### tester

```json
{ "type": "tester", "target": [3, 0], "expected": "01x0", "loop": false }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `type` | `string` | はい | `"tester"` |
| `target` | `[i32, i32]` | はい | 検証するセル。`instance` を指定したときは、そのインスタンスの定義のローカル座標 |
| `expected` | `string` | はい | `0` / `1` / `x` の並び。`x` は「その tick は検証しない」 |
| `loop` | `bool` | いいえ | 既定値 `false` |
| `instance` | `string` | いいえ | 検証するセルがあるインスタンスのパス（[sub-circuit.md の「インスタンス名とインスタンスパス」](sub-circuit.md#インスタンス名とインスタンスパス)）。省略・空文字列ならルート回路 |

挙動:

- tick `t` の完了時点の target の値を `expected[t]` と比較します（`loop: true` のときは `expected[t mod len]`）
- `loop: false` で `t ≥ len` のときは検証しません
- 検証は、CLI の `--verify`（[cli.md](../cli.md)）とシナリオモード（[scenario.md](scenario.md)）、ライブラリ API の `Simulator::run_with_verification`、`resources/tests` のテストハーネスが行います。それ以外の CLI の実行と WASM の出力には、検証結果は**含まれません**

#### toggle_btn / pulse_btn / push_btn（ボタン）

```json
{ "type": "toggle_btn", "target": [0, 0] }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `type` | `string` | はい | `"toggle_btn"` / `"pulse_btn"` / `"push_btn"` |
| `target` | `[i32, i32]` | はい | 値を書き込むセル |

GUI から操作する入力コンポーネントです。値は WASM API の `setInteractiveInput` で設定します（[wasm-api.md](wasm-api.md)）。

| `type` | 挙動 |
|---|---|
| `toggle_btn` | 押す度に値が切り替わる。反転は GUI 側で行い、コアは設定された値を保持する |
| `pulse_btn` | 設定された `true` を次の 1 tick だけ出力し、その後 `false` に戻る |
| `push_btn` | 設定された値を、変えるまで出力する（押している間だけ `true`） |

挙動:

- 既定値は `false` です。CLI（`lgcell2`）の通常モードはボタンを操作しないので、`false` のままです。操作するには、シナリオモード（[scenario.md](scenario.md)）の `press` / `release` / `set_button` を使います
- 設定した値は、次の tick の処理開始時に target のセルへ書き込まれます（tick の途中に設定した場合も次の tick から）。tick を挟まずに `true` → `false` と設定した場合、押下は反映されません
- target は外部駆動セルです（generator と同じ制約）
- 定義（`defs.<name>.components`）の中にも置けます（インスタンスごとに実体化されます）

#### rand_in

```json
{ "type": "rand_in", "target": [0, 0] }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `type` | `string` | はい | `"rand_in"` |
| `target` | `[i32, i32]` | はい | 値を書き込むセル |

挙動:

- tick ごとに `true` / `false` を等確率（1/2）で、tick の処理開始時に target のセルへ書き込みます
- 値は、シミュレータのシード（回路 JSON には書きません。既定値 `0`。WASM API の `setRandomSeed` で変えます。[wasm-api.md](wasm-api.md)）と、コンポーネントの位置（インスタンスパスとローカル座標）と、tick 番号だけで決まります。同じシード・同じ回路なら、何度実行しても、どの環境でも同じ値になります。rand_in を動かす・モジュールの名前を変えると値の系列が変わります。値を決めるアルゴリズムはバージョン間で変わることがあります
- 定義の中の rand_in は、インスタンスごとに別の系列になります
- CLI（`lgcell2`）は既定のシードで動きます。通常モードの `--seed`（[cli.md](../cli.md)）とシナリオの `seed`（[scenario.md](scenario.md)）で変えられます。シナリオの `force` で、値を固定することもできます
- target は外部駆動セルです（generator・ボタンと同じ制約）。`setCell` で設定した値は、次の tick の処理開始時に上書きされます
- 定義（`defs.<name>.components`）の中にも置けます（インスタンスごとに実体化されます）。定義の `in` / `out` のセルには置けません

#### clock

```json
{ "type": "clock", "target": [0, 0], "interval": "1/2" }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `type` | `string` | はい | `"clock"` |
| `target` | `[i32, i32]` | はい | 値を書き込むセル |
| `interval` | `string` | はい | 切り替わり（値の反転）の間隔（秒）。下の 8 種類のどれか |

| `interval` | 間隔 | 1 秒あたりの切り替わり | 周期（`false` → `true` → `false`） |
|---|---|---|---|
| `"10"` | 10 秒 | 0.1 回 | 20 秒 |
| `"5"` | 5 秒 | 0.2 回 | 10 秒 |
| `"2"` | 2 秒 | 0.5 回 | 4 秒 |
| `"1"` | 1 秒 | 1 回 | 2 秒 |
| `"1/2"` | 0.5 秒 | 2 回 | 1 秒 |
| `"1/10"` | 0.1 秒 | 10 回 | 0.2 秒 |
| `"1/30"` | 約 33.3ms | 30 回 | 約 66.7ms |
| `"1/60"` | 約 16.7ms | 60 回 | 約 33.3ms |

挙動:

- 値はシミュレータの**経過時間**で決まります。経過時間は tick とは別に、シミュレータを動かす側（GUI・CLI のビューモード）が実時間に合わせて進めます（WASM API の `advanceTime`。[wasm-api.md](wasm-api.md#経過時間と-clock)）。1 秒あたりの tick の数は決まっていません
- 初期値は `false` です。経過時間が間隔の境界（間隔の整数倍）を過ぎた後の tick の処理開始時に、値を反転して target のセルへ書き込みます
- 前の tick の開始から間隔以上の時間が経っていれば、その tick で必ず反転します。tick が間隔より遅い環境では、毎 tick 反転します（最速）。例: 1 tick に約 1/40 秒かかる環境で `"1/60"` を置くと、約 1/40 秒ごとに反転します
- 経過時間が同じ tick の間では、反転は 1 回までです（1 回 `advanceTime` した後に何 tick 進めても、反転は 1 回）
- 反転の回数の合計は、過ぎた境界の数を超えません（間隔より速くはなりません）。tick の時刻の小さなゆらぎで境界を 2 つ過ぎたときは、1 回分を次に時間が進んだ tick に持ち越します。時間が大きく飛んだとき（境界を 4 つ以上過ぎたとき）は、反転は 1 回だけで、残りの境界は捨てます
- 同じ間隔の clock は、置いた場所（インスタンスの中を含む）によらず同じ値になります
- 経過時間を進めない実行（CLI の通常モード、WASM の `simulate`）では、`false` のままです。シナリオモードでは `tick_duration_ms`（[scenario.md](scenario.md#ルート)）で進めます
- target は外部駆動セルです（generator・ボタン・rand_in と同じ制約）。`setCell` で設定した値は、次の tick の処理開始時に上書きされます
- 定義（`defs.<name>.components`）の中にも置けます（インスタンスごとに実体化されます）。定義の `in` / `out` のセルには置けません

#### cell_light

```json
{ "type": "cell_light", "target": [1, 0] }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `type` | `string` | はい | `"cell_light"` |
| `target` | `[i32, i32]` | はい | 表示するセル |

挙動:

- target のセルが `true` のとき点灯する、GUI 向けの表示の指定です。シミュレーションの結果とテスター検証には影響しません
- `instance` は書けません（書くと `json` エラー。ボタン・rand_in・clock・cell_color3_light も同じ）。インスタンスの中のセルを表示するには、定義の `components` に置きます

#### cell_color3_light

```json
{ "type": "cell_color3_light", "target": [4, 0] }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `type` | `string` | はい | `"cell_color3_light"` |
| `target` | `[i32, i32]` | はい | 左上のマスの座標（R 端子） |

2×2 のマスを占め、3 つの端子セル（R・G・B）の値を 8 色の 1 つとして表示します。端子の配置は固定です。

```text
         x      x+1
  y    [ R ]  [ G ]
  y+1  [ B ]  [   ]   ← 端子のないマス（セルを置けない）
```

| 端子 | 座標 | ビット |
|---|---|---|
| R | `(x, y)` | 4 |
| G | `(x+1, y)` | 2 |
| B | `(x, y+1)` | 1 |

挙動:

- 色の番号は `R*4 + G*2 + B` です。推奨の表示色は 0 黒、1 青、2 緑、3 シアン、4 赤、5 マゼンタ、6 黄、7 白です。表示は GUI が決め、コアは色を計算しません
- 3 つの端子は回路のセルになります（なければ作られます）。端子は値を読むだけで、ワイヤの入出力・入力コンポーネント・定義ポートの制約は受けません
- 右下のマスには、セルがあってはいけません（ワイヤの端・モジュールのポート・入力コンポーネント・ルートの tester や cell_light の target・ほかの cell_color3_light の端子を含む）
- `target` の x または y が `2147483647`（`i32::MAX`）のときはエラーです（右・下のマスの座標が作れないため）
- シミュレーションの結果とテスター検証には影響しません
- `instance` は書けません（書くと `json` エラー）。インスタンスの中に置くには、定義の `components` に置きます

### Module オブジェクト

定義を親回路に配置したもの（モジュール）です。

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `name` | `string` | いいえ | インスタンス名。同じ本体（ルート、または 1 つの定義）の中で一意で、空でなく `/` を含まない。インスタンスパスで内部セルを観測・指定するために使う（[sub-circuit.md](sub-circuit.md#インスタンス名とインスタンスパス)） |
| `def` | `string` | はい | 参照する定義名（`defs` のキー） |
| `in` | `[i32, i32][]` | はい | モジュールの入力ポート（親回路の座標） |
| `out` | `[i32, i32][]` | はい | モジュールの出力ポート（親回路の座標） |

### Def オブジェクト（`defs.<name>`）

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `wires` | `Wire[]` | はい | 定義の中のワイヤ |
| `in` | `[i32, i32][]` | はい | 定義の入力ポート（定義のローカル座標） |
| `out` | `[i32, i32][]` | はい | 定義の出力ポート（定義のローカル座標） |
| `modules` | `Module[]` | いいえ | ネストしたモジュール。既定値 `[]` |
| `components` | `DefComponent[]` | いいえ | 定義の中の UI コンポーネント（`toggle_btn` / `pulse_btn` / `push_btn` / `rand_in` / `clock` / `cell_light` / `cell_color3_light`）。既定値 `[]`。インスタンスごとに実体化される（[sub-circuit.md の「定義の中の UI コンポーネント」](sub-circuit.md#定義の中の-ui-コンポーネント)） |

定義は generator / tester を持てません（`components` に書くと `json` エラー）。定義の中に UI コンポーネントがあるなら、その定義を使うモジュールと、その祖先のモジュールすべてに `name` が必要です。

### Console オブジェクト

GUI 向けの操作画面（コンソール）です。グリッドとは別の実数の座標系に、回路のボタン・表示コンポーネントを大きく操作・表示する部品と、回路の領域を映す部品を置きます。1 つの回路に 0 個以上のコンソールを置け、GUI は用途ごとの画面（入力パネル・状態表示など）を切り替えて表示できます。コアは配置を検証して保持し、WASM API の `getConsoles` で返すだけです（[wasm-api.md](wasm-api.md#コンソールの描画と操作)）。描画と操作は GUI が行います。

```json
{
  "wires": [
    { "s": [0, 0], "d": [1, 0], "k": "n" },
    { "s": [1, 0], "d": [2, 0], "k": "p" }
  ],
  "components": [
    { "type": "toggle_btn", "target": [0, 0] },
    { "type": "push_btn", "target": [0, 2] },
    { "type": "cell_light", "target": [2, 0] }
  ],
  "consoles": [
    {
      "name": "input",
      "title": "入力パネル",
      "viewport": [16, 9],
      "components": [
        { "type": "button", "pos": [1, 1], "size": [3, 2], "target": [0, 0], "label": "A" },
        { "type": "button", "pos": [1, 4], "size": [3, 2], "target": [0, 2], "label": "B" },
        { "type": "light", "pos": [5, 1], "size": [1.5, 1.5], "target": [2, 0] },
        { "type": "light", "pos": [5, 4], "size": [3, 0.5], "target": [2, 0], "shape": "rect" }
      ]
    },
    {
      "name": "overview",
      "viewport": [8, 8],
      "components": [
        { "type": "window", "pos": [0, 0], "size": [8, 8], "region": { "min": [0, 0], "max": [3, 3] } }
      ]
    }
  ]
}
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `name` | `string` | はい | コンソール名（識別子）。空でない文字列で、回路の中で一意。文字の種類は制限しない |
| `title` | `string` | いいえ | 表示用の名前。省略・`null` はタイトルなし。値は検証しない（空文字列も受け付ける） |
| `viewport` | `[number, number]` | はい | 基準サイズ `[幅, 高さ]`。どちらも正の有限の実数 |
| `components` | `ConsoleComponent[]` | いいえ | コンソール部品の配列。既定値 `[]`。配列の順が描画順（後ろが上）。部品の添字（エラーの `#<index>`）はコンソールごとに 0 から数える |

- 原点 `(0, 0)` はビューポートの左上で、x は右、y は下に増えます（グリッドと同じ向き）。単位は抽象的な長さで、画面のピクセルではありません。JSON の整数（`16`）も実数として受け付けます
- シミュレーションの結果とテスター検証には影響しません。CLI（`lgcell2`）は検証だけを行い、表示しません
- `name` はそのままの文字列で比較します。大文字・小文字を区別し、前後の空白の除去や Unicode の正規化はしません（`"A"` と `"a"` は別の名前、空白だけの `" "` は空でないので受け付けます）
- GUI がコンソールを保存・指定する（URL・設定など）ときは `name` を使います。`title` は表示だけに使います。コアは `title` を補いません（`getConsoles` は回路 JSON のとおりに返します）
- 回路に 0 個以上置けます。定義（`defs.<name>`）には置けません（`consoles` を書いても[未知のフィールド](#未知のフィールド)として無視されます）。ルートの `console`（単数）も未知のフィールドとして無視されます

#### ConsoleComponent オブジェクト（共通）

`type` で種類を区別します。

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `type` | `string` | はい | `"button"` / `"light"` / `"window"` |
| `pos` | `[number, number]` | はい | 部品の左上の位置 `[x, y]`。有限の実数で、0 以上 |
| `size` | `[number, number]` | はい | 部品の大きさ `[幅, 高さ]`。正の有限の実数 |
| `label` | `string` | いいえ | 部品に添える表示用の文字列。既定値なし（表示しない）。表示位置・書式は GUI が決める |

- 部品はビューポートの中に収めます（`0 ≤ x`、`x + 幅 ≤ ビューポートの幅`。y も同様）。実数の和の丸め誤差（例: `0.1 + 0.2 > 0.3`）で、ちょうど端に置いた部品をエラーにしないよう、軸ごとの許容誤差 ε（x はビューポートの幅 × `1e-9`、y は高さ × `1e-9`）まで端を超えてよいです
- 部品どうしは重なってよいです

#### button

```json
{ "type": "button", "pos": [1, 1], "size": [3, 2], "target": [0, 0], "instance": "panel" }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `target` | `[i32, i32]` | はい | 操作するボタン（`toggle_btn` / `pulse_btn` / `push_btn`）の target |
| `instance` | `string` | いいえ | ボタンのあるインスタンスのパス（例: `"adder0/ha1"`）。省略・空文字列ならルート回路で、指定すると `target` はそのインスタンスの定義のローカル座標（tester の `instance` と同じ） |
| `light` | `{ target: [i32, i32], instance?: string }` | いいえ | ボタンの表示に使う表示コンポーネント。指し方と制約は [light](#light) の `target`・`instance` と同じ。省略すると、操作するボタンのセルの値で表示する |

- （`instance`, `target`）は回路のボタンを指します。ルートなら `components` のボタン、インスタンスならその定義の `components` のボタンです。generator・rand_in・clock・ボタンのないセルは指せません
- 同じボタンを複数のコンソールボタンが指してよいです
- `light` は、押したときの値ではなく回路の状態で光るボタン（選択中のモードのキーなど）に使います。表示だけに使い、操作は `target` のボタンへ伝えます。`light` の `instance` は、ボタンの `instance` を引き継ぎません（省略するとルート回路）

  ```json
  { "type": "button", "pos": [1, 4], "size": [3, 2], "instance": "panel", "target": [0, 1],
    "light": { "instance": "panel", "target": [3, 1] } }
  ```

#### light

```json
{ "type": "light", "pos": [5, 1], "size": [1.5, 1.5], "target": [2, 0] }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `target` | `[i32, i32]` | はい | 表示する `cell_light` の target、または `cell_color3_light` の左上（R 端子） |
| `instance` | `string` | いいえ | 表示コンポーネントのあるインスタンスのパス。button と同じ |
| `shape` | `string` | いいえ | ライトの形。`"circle"`（円）/ `"rect"`（長方形）。省略・`null` は `"circle"`。ほかの値は `json` エラー。描画だけに使い、検証とシミュレーションに影響しない |

- （`instance`, `target`）は回路の表示コンポーネント（cell_light・cell_color3_light）を指します。ルートなら `components` の、インスタンスならその定義の `components` の表示コンポーネントです。cell_color3_light は左上（R 端子）で指します（G・B 端子では指せません）。表示コンポーネントのないセル（tester だけがあるセルを含む）は指せません
- 同じ表示コンポーネントを複数のコンソールライトが指してよいです
- `shape` は `light` だけが持ちます。`button` と、button の `light` オブジェクトに書いても、ほかの未知のフィールドと同じく無視されます

#### window

```json
{ "type": "window", "pos": [8, 0], "size": [8, 9], "region": { "min": [0, 0], "max": [3, 3] } }
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `region` | `{ min: [i32, i32], max: [i32, i32] }` | はい | 映すルート回路の矩形領域（`min`・`max` を含む、セル単位）。`min.x ≤ max.x` かつ `min.y ≤ max.y` |

- 領域はルート回路の座標で書きます。インスタンスの中は映せません。`instance` を書くと `json` エラーです（インスタンスの中を映すつもりの指定で、黙ってルートの領域を映さないため）
- 領域にセルがなくてもよいです（空の領域を映す）

#### GUI の描画と操作の規則

コアは検証と配置の提供だけを行います。GUI は一度に 1 つ（または複数）のコンソールを表示し、タイトル（ないか空なら `name`）で切り替えられるようにします。最初に表示するのは配列の先頭を推奨します（コアは既定のコンソールを定めません）。各コンソールは次の規則で描画・操作します（使う WASM API は [wasm-api.md](wasm-api.md#コンソールの描画と操作)）。

1. **拡大縮小**: 表示領域の大きさを `(W, H)` とすると、倍率 `s = min(W / 幅, H / 高さ)` でビューポートを一様に拡大縮小し、中央に置きます（縦横比を保つ）
2. **重なり**: `components` の順に描画し、後の部品を上に描きます。クリックは、クリックした位置を含む `button` のうち最も上（配列の後ろ）のものに届きます。`light` と `window` はクリックを受けず、下の部品へ透過します
3. **button**:
   - 色は、`light` があれば、参照する表示コンポーネントの表示（下の light と同じ）で決めます。なければ、参照するボタンの target のセルの値（直近に完了した tick の値）で決め、`true` と `false` で色を変えます
   - 押す・離すの操作は、参照するボタンへ伝えます。種類ごとの挙動はグリッドの上のボタンと同じです（toggle: 押す度に現在の値を反転して設定、pulse: 押したとき `true` を設定、push: 押したとき `true`・離したとき `false` を設定）
   - 値は次の tick の開始時に書き込まれるので、セルの値が変わるのは次の tick の完了後です
4. **light**: 部品の矩形の中に、`shape` の形で描きます。`circle` は矩形に内接する円（中心は矩形の中心、直径は `min(幅, 高さ)`）、`rect` は矩形そのものです。どちらも見た目のために内側へ余白をとってよいです。点灯・色の決め方は形によりません。参照先が cell_light なら、target のセルの値が `true` のとき点灯します。cell_color3_light なら、グリッドの上と同じく 3 つの端子（R・G・B）のセルの値から色を決めます
5. **window**: `region` の範囲のグリッド（セル・ワイヤ・UI コンポーネント）を、部品の矩形に縦横比を保って収まるよう拡大縮小し、中央に置いて描きます。1 セルの大きさは `min(幅 / 列数, 高さ / 行数)`（列数 = `max.x − min.x + 1`、行数も同様）です。ウィンドウの中での操作は定めません（表示のみ）

### k の値

| 値 | 説明 |
|---|---|
| `"p"` | positive。入力元の値をそのまま伝搬する |
| `"n"` | negative。入力元の値を反転して伝搬する |

### 未知のフィールド

- すべてのオブジェクトで、表にないフィールドは無視されます（エラーになりません）。ただし、次の「旧スキーマのフィールド」は例外です
- **注意**: フィールド名を打ち間違えた場合も無視されます。省略可能なフィールド（`components`、`loop` など）を打ち間違えると、既定値が使われ、エラーにならないまま意図と違う動作になります。CLI は未知のフィールドごとに標準エラーへ警告を出し、`--strict` を指定するとエラーにします（[cli.md](../cli.md#未知のフィールドの警告)）
- 以前は定義（`defs.<name>`）の `components` は無視されていましたが、UI コンポーネントを置く場所になりました。generator / tester を書くとエラーになります

### 旧スキーマ（v1）のフィールド

旧スキーマの JSON を黙って空の回路として受け付けないよう、次のフィールドはエラー（コード `json`）にします。値が `null` でもエラーです。必須フィールドの欠落（`` missing field `def` `` など）より先に報告されます。

| 場所 | 旧フィールド | 代わりのフィールド |
|---|---|---|
| ルート | `input`、`output` | `components` |
| ルート | `subs` | `defs` |
| ルート | `generators`、`testers`（さらに古い回路 JSON と、旧 WASM 型付き入力） | `components` |
| ルート | `sub_circuits`（旧 WASM 型付き入力） | `defs` |
| `modules[]` | `type`、`sub_circuit` | `def` |
| `modules[]` | `input`、`output` | `in`、`out` |
| `defs.<name>` | `sub_input`、`sub_output` | `in`、`out` |

メッセージは `legacy schema field '<旧名>' is not supported; use '<新名>'` で、serde_json が行・列番号を付けます。

#### v1 からの移行

| v1 | v2 |
|---|---|
| ルートの `input: [...]`、`output: [...]` | `components: [...]`（2 つの配列を連結する。要素の形は変わらない） |
| `subs` | `defs` |
| `modules[].type` | 削除 |
| `modules[].sub_circuit` | `modules[].def` |
| `modules[].input` / `output` | `modules[].in` / `out` |
| `subs.<name>.sub_input` / `sub_output` | `defs.<name>.in` / `out` |
| WASM: `new WasmSimulator({ wires, generators, modules, sub_circuits })` | `new WasmSimulator(circuitJson)`（`fromJson` と同じ形のオブジェクト。`generators` は `components` に `type: "generator"` を付けて入れる） |

## 制約とエラー

回路 JSON は以下の制約を満たす必要があります。違反した場合はエラーになります。

- **コード**は、エラーを判別するための安定した文字列です（kebab-case）。互換性の対象で、variant 名やメッセージが変わっても変えません。Rust では `code()`、CLI では `error[<code>]`（[cli.md](../cli.md#エラー)）、WASM では throw される値の `code` プロパティ（[wasm-api.md](wasm-api.md#エラー)）で得られます
- **エラー種別**は Rust の variant 名です（`ParseError::` / `CircuitError::` / `FormatError::` を省略）。コードと違い、互換性の対象ではありません
- **メッセージ形式**の `<pos>` は `(x, y)` 形式の座標、`<name>` などはその他の可変部分です
- `defs.<name>` の中で見つかったエラーは、`CircularDependency` と JSON の構文・スキーマエラー（`Json`）を除き、すべて `InSubCircuit { name, source }` に包まれ、メッセージの先頭に `in sub-circuit '<name>': ` が付きます。表のエラー種別は、包まれる前（`source` 側）の種別です。Rust からは `ParseError::innermost()` で取り出せます。コードも内側のエラーのものになり、定義名は構造化されたエラー情報の `sub_circuit_path` に入ります

### 構造化されたエラー情報

Rust の `ParseError::info()` / `SimulationError::info()` は、次の情報（`ErrorInfo`）を返します。CLI の `--error-format json` の出力と、WASM で throw される値も同じフィールドを持ちます。

| フィールド | 型 | 説明 |
|---|---|---|
| `code` | 文字列 | コード（下表） |
| `message` | 文字列 | メッセージ（`Display` と同じ。文言は互換性の対象外） |
| `sub_circuit_path` | 文字列の配列 | エラーが見つかった定義名を外側から並べたもの。トップレベルなら空配列 |
| `pos` | `[x, y]` または `null` | 関係するセル。下表のメッセージ形式に `<pos>` を含むエラーで設定され、ワイヤのエラーは、ワイヤの `s`（入力元）です。`sub_circuit_path` が空でなければ、最も内側の定義の座標系の値です。ただし、インスタンスの定義のローカル座標（メッセージで `local target` と書くもの、` in instance "<path>"` を伴うもの）は入れません（`null`）。モジュールのエラーでは[モジュールの位置](#モジュールの位置)です |
| `line` / `column` | 数値または `null` | `json` エラーの位置（serde_json の値）。`line` は 1 始まりの行、`column` は行頭からの**バイト数**で、ファイル末尾のエラーでは 0 になることがあります。JSON 文字列を入力したときだけ設定され、WASM の型付きコンストラクタ（JS オブジェクトの入力）では `null` です |
| `console_name` | 文字列または `null` | 関係するコンソールの名前。[コンソール](#コンソール)の幾何・参照のエラー（メッセージに `console "<name>"` を含むもの）と `duplicate-console-name`（重複した名前）で設定されます。`invalid-console-name` とほかのエラーでは `null` です |
| `console_component_index` | 数値または `null` | 関係するコンソール部品の添字（そのコンソールの `components` の 0 始まり）。コンソールの部品のエラー（メッセージに `#<index>` を含むもの）だけで設定されます。ほかのエラー（`invalid-console-viewport` を含む）では `null` です |
| `scenario_location` | 文字列または `null` | シナリオ（[scenario.md](scenario.md)）の中のエラーの場所（例: `events[3]`）。シナリオのエラーだけで設定され、WASM では常に `null` です |

#### モジュールの位置

モジュールのエラー（`sub-circuit-not-found`・`sub-input-count-mismatch`・`sub-output-count-mismatch`・`invalid-module-name`・`duplicate-module-name`・`module-output-before-input`・`module-port-empty`・`unnamed-instance-with-ui-component`）の `pos` とメッセージの `<pos>` は、モジュールの最初の出力ポート（`out[0]`）、`out` が空なら最初の入力ポート（`in[0]`）です（両方空なら `pos` は `null` で、メッセージに位置を書きません）。出力ポートは本体の中で一意なので（入力ポートは共有できる）、`pos` のセルを出力ポートに持つモジュールを引けば、通常はモジュールを一意に特定できます。ただし、出力ポートの重複（`duplicate-module-output`）より先に報告されるエラー（このモジュールのエラーはすべて先に報告されます）では、同じ出力ポートのモジュールがほかにもありうるので、一意とは限りません。`out` が空で `in[0]` を使う場合も、入力ポートを共有するモジュールがありうるので一意とは限りません。メッセージの `<def>` はモジュールが参照する定義名です。

シミュレーション中のエラーとして、存在しないセルを指定した場合の `unknown-cell`（`SimulationError::UnknownCell`。`pos` はそのセル）と、tick の途中（更新中）にセルの値を設定した場合の `set-cell-while-updating`（`SimulationError::SetCellWhileUpdating`。`pos` はそのセル）、WASM の `simulate` で出力が大きすぎる場合の `output-limit-exceeded`（`SimulationError::OutputLimitExceeded`。[wasm-api.md](wasm-api.md)）、インスタンスのセルの読み取り（`getInstanceCell`）やボタンの操作（`setInteractiveInput`）でパスがどのインスタンスも指さない場合の `unknown-instance`（`SimulationError::UnknownInstance`）、ボタンの操作で指したセルがボタンでない場合の `not-interactive-input`（`SimulationError::NotInteractiveInput`。`pos` は、パスが空（ルート）のときだけそのセルで、インスタンスの中を指したときはローカル座標なので `null`）、WASM の `advanceTime` に負・`NaN`・無限大・大きすぎる値を渡した場合の `invalid-time-advance`（`SimulationError::InvalidTimeAdvance`。`pos` は `null`）、WASM の `setCell` / `setInteractiveInput` の座標が32ビット整数でない場合の `invalid-coordinate`（`SimulationError::InvalidCoordinate`。`pos` は `null`）、`runSteps` のステップ数が 0〜2^32−1 の整数でない場合の `invalid-max-steps`（`SimulationError::InvalidMaxSteps`）があります。

### JSON の構文・スキーマ

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| JSON として不正、必須フィールド（`modules[].def` など）の欠落、型の不一致 | `json` | `Json` | serde_json のメッセージ |
| `components[].type` が未知の値、または `type` がない | `json` | `Json` | `` unknown variant `<type>`, expected ... `` / `` missing field `type` `` |
| `defs.<name>.components[].type` が UI コンポーネント以外（generator / tester を含む） | `json` | `Json` | `` unknown variant `<type>`, expected ... `` |
| ボタン・`rand_in`・`clock`・`cell_light`・`cell_color3_light` に `instance` がある | `json` | `Json` | `UI components (buttons, rand_in, clock, cell_light, cell_color3_light) do not support 'instance'; place them in the definition's components instead` |
| `consoles[].components[].type` が `button` / `light` / `window` 以外、または `consoles[].viewport` / `consoles[].name` がない、`consoles` が `null` | `json` | `Json` | `` unknown variant `<type>`, expected ... `` / `` missing field `viewport` `` / `` missing field `name` `` / `invalid type: null, ...` |
| コンソールの `window` に `instance` がある | `json` | `Json` | `console window does not support 'instance'; the region always refers to the root circuit` |
| コンソールの `light` の `shape` が `circle` / `rect` 以外（数値も含む） | `json` | `Json` | `` unknown variant `<value>`, expected `circle` or `rect` `` / `invalid type: ...` |
| `clock` の `interval` がない、または 8 種類の文字列以外（数値の `1` も含む） | `json` | `Json` | `` missing field `interval` `` / `` unknown variant `<value>`, expected one of ... `` / `invalid type: ...` |
| `k` が `p` / `n` 以外 | `json` | `Json` | `` unknown variant `<kind>`, expected `p` or `n` `` |
| 旧スキーマ（v1）のフィールドがある | `json` | `Json` | `legacy schema field '<旧名>' is not supported; use '<新名>'` |
| `defs` に同じ名前のキーが複数 | `json` | `Json` | `duplicate def name: <name>` |

serde_json が行・列番号をメッセージに付けます。未知のフィールドはエラーになりません（[未知のフィールド](#未知のフィールド)）。

### ワイヤ

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| `s` と `d` が同じ（self-loop） | `self-loop` | `SelfLoop` | `self-loop wire is not allowed: src=<pos>, dst=<pos>` |
| 同じ `(s, d)` のワイヤが複数（`k` を問わない） | `duplicate-wire` | `DuplicateWire` | `duplicate wire is not allowed: src=<pos>, dst=<pos>` |
| `expect_delayed` の宣言が、座標で決まる遅延と違う | `wire-delay-mismatch` | `WireDelayMismatch` | `wire is delayed by coordinates but declared "expect_delayed": false: src=<pos>, dst=<pos>`、`wire is not delayed by coordinates but declared "expect_delayed": true: src=<pos>, dst=<pos>` |

### 入出力コンポーネント

入力コンポーネント（generator・ボタン・rand_in・clock）と出力コンポーネント（tester・cell_light・cell_color3_light）の制約です。定義の中の UI コンポーネントは [定義の中の UI コンポーネント](#定義の中の-ui-コンポーネント) も参照してください。

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| 入力コンポーネント（generator・ボタン・rand_in・clock）の target に入力ワイヤがある | `input-target-has-incoming-wires` | `InputTargetHasIncomingWires` | `input target <pos> must not have incoming wires` |
| 入力コンポーネントの target の重複（generator・ボタン・rand_in・clock の組み合わせを含む） | `duplicate-input-target` | `DuplicateInputTarget` | `duplicate input target is not allowed: <pos>` |
| generator `pattern` が空 | `empty-generator-pattern` | `EmptyGeneratorPattern` | `generator pattern must not be empty: <pos>` |
| generator `pattern` に `0` / `1` 以外 | `invalid-pattern-char` | `InvalidPatternChar` | `invalid pattern character: '<c>' (expected '0' or '1') (generator at <pos>, index <i>)` |
| 同じ種類の出力コンポーネント（tester どうし、cell_light どうし、cell_color3_light どうし）の target の重複 | `duplicate-output-target` | `DuplicateOutputTarget` | `duplicate output target is not allowed: <pos>` |
| tester `expected` が空 | `empty-tester-pattern` | `EmptyTesterPattern` | `tester expected pattern must not be empty: <pos>`。`instance` が空でなければ末尾に ` in instance "<path>"` |
| tester `expected` に `0` / `1` / `x` 以外 | `invalid-expected-pattern-char` | `InvalidExpectedPatternChar` | `invalid expected pattern character: '<c>' (expected '0', '1', or 'x') (tester at <pos>, index <i>)`。`instance` が空でなければ `(tester with local target <pos> in instance "<path>", index <i>)` |
| tester `instance` がどのインスタンスも指さない（名前のないモジュールは指せない） | `instance-not-found` | `InstanceNotFound` | `unknown instance path: "<path>" (tester with local target <pos>)` |
| `instance` を指定した tester の、`instance` と `target` の組の重複 | `duplicate-instance-output-target` | `DuplicateInstanceOutputTarget` | `duplicate output target is not allowed: <pos> in instance "<path>"` |
| tester `instance` のインスタンスの定義に、`target` のセルがない | `instance-cell-not-found` | `InstanceCellNotFound` | `cell <pos> does not exist in instance "<path>"` |
| cell_color3_light の `target` の x または y が `2147483647`（`i32::MAX`） | `color-light-out-of-range` | `ColorLightOutOfRange` | `cell_color3_light at <pos> is out of range: its right and bottom cells must fit in i32` |
| 表示コンポーネント（cell_light・cell_color3_light）の占有マスが重なる（`<pos>` は重なったマス） | `display-footprint-overlap` | `DisplayFootprintOverlap` | `display components must not overlap: <pos>` |
| cell_color3_light の右下（端子のないマス）にセルがある（`<pos>` は右下のマス） | `color-light-blank-occupied` | `ColorLightBlankOccupied` | `cell <pos> must be empty because it is the blank cell of a cell_color3_light` |

出力コンポーネントの重複は種類ごとに判定します。tester と cell_light は同じセルに置けます（表示しながら検証できるように）。入力と出力は別なので、generator・ボタン・rand_in・clock のセルにも cell_light や cell_color3_light の端子を置けます。

表示コンポーネント（cell_light・cell_color3_light）どうしは、占有マス（cell_light は target の 1 マス、cell_color3_light は右下を含む 4 マス）が重なってはいけません（`display-footprint-overlap`。同じ種類で同じ target のときは `duplicate-output-target`）。tester は表示コンポーネントではないので、cell_color3_light の端子と同じセルに置けます。ただしルートの tester の target はセルになるので、右下のマスには置けません（`color-light-blank-occupied`）。`instance` を指定した tester はルートのマスを占めないので、この制約を受けません。右下のマスにほかの表示コンポーネントが重なる場合は、`color-light-blank-occupied` になります。

tester の重複は、`instance` と `target` の組で判定します。定義ポートのセルは親側のセルと同じセルですが、別の組（例: ルートの `(2, 0)` と、そこに入力ポートを置いたモジュールの中の `(0, 0)`）として書いた tester は重複とみなしません。

`instance` を指定した tester のエラーの `<pos>` は定義のローカル座標なので、構造化されたエラー情報の `pos` には入れません（`null`。[構造化されたエラー情報](#構造化されたエラー情報)）。`invalid-pattern-char` / `invalid-expected-pattern-char` の `<i>` は、パターン文字列の中の不正な文字の位置（0 始まり、文字単位）です。

### 定義の参照

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| `modules[].def` が `defs` にない | `sub-circuit-not-found` | `SubCircuitNotFound` | `definition not found: <name> (module at <pos>)`。`in` / `out` が両方空なら `definition not found: <name>` |
| `defs` 間の参照が循環する | `circular-dependency` | `CircularDependency` | `circular dependency detected in definitions: <a> -> <b> -> <a>` |
| `modules[].in` の要素数 ≠ 定義の `in` の要素数 | `sub-input-count-mismatch` | `SubInputCountMismatch` | `module input port count mismatch: definition has <n>, module has <m> (module of definition "<def>" at <pos>)` |
| `modules[].out` の要素数 ≠ 定義の `out` の要素数 | `sub-output-count-mismatch` | `SubOutputCountMismatch` | `module output port count mismatch: definition has <n>, module has <m> (module of definition "<def>" at <pos>)` |
| `modules[].name` が空、または `/` を含む | `invalid-module-name` | `InvalidModuleName` | `invalid module name "<name>": must be non-empty and must not contain '/' (module of definition "<def>" at <pos>)` |
| 同じ本体（ルート、または 1 つの定義）の中で `modules[].name` が重複する | `duplicate-module-name` | `DuplicateModuleName` | `duplicate module name: <name> (module of definition "<def>" at <pos>)`（重複した 2 つ目のモジュール） |

`modules[].def` を打ち間違えた場合（`dfe` など）は、必須フィールドの欠落（`json`）になります。循環エラーには、循環している経路だけが列挙されます。モジュールのエラーの `<pos>` は[モジュールの位置](#モジュールの位置)です（`sub-input-count-mismatch` / `sub-output-count-mismatch` で `in` / `out` が両方空なら、`at <pos>` を書かず `pos` は `null`）。

### ポート配置

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| `modules[].in` / `out`、`defs.<name>.in` / `out` のそれぞれが「全要素が同一 x、かつ配列順に y が 1 ずつ増加する」列でない（降順や重複も違反。空配列は違反しない） | `port-column-invalid` | `InvalidPortColumn` | `port column constraint violated at <pos>: ports must share same x and have y ascending by 1 in array order` |
| モジュールの `out` 列の x ≤ `in` 列の x | `module-output-before-input` | `ModuleOutputBeforeInput` | `module output column x (<out_x>) must be greater than module input column x (<in_x>) (module of definition "<def>" at <pos>)` |
| 定義の `in`・`out` がどちらも空でなく、`out` 列の x ≤ `in` 列の x | `sub-output-before-sub-input` | `SubOutputBeforeSubInput` | `definition output column x (<out_x>) must be greater than definition input column x (<in_x>)` |
| 定義の中のセル（定義自身のポート以外。ワイヤの端点と、定義の中に置いたモジュールのポートセルを含む）が、辞書順で「すべての `in` より後ろ、すべての `out` より前」にない（帯制約。ポート配列が空の側の境界は課さない） | `sub-cell-outside-band` | `SubCellOutsideBand` | `cell <pos> in definition must lie after all input ports and before all output ports (lexicographic order)` |

`InvalidPortColumn` の `<pos>` は、最初に規則を破ったポートです。`SubCellOutsideBand` の `<pos>` は、違反したセルのうち辞書順で最小のもの（定義のローカル座標）です。ポート列制約の理由（等価性のために必要な部分と、表現のための部分）は [sub-circuit.md の「ポート列制約の理由」](sub-circuit.md#ポート列制約の理由)、帯制約の理由は [sub-circuit.md の「帯制約」](sub-circuit.md#帯制約band-constraint) を参照してください。

### モジュールのポートセル

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| モジュール出力セルに入力ワイヤがある | `module-output-has-incoming-wires` | `ModuleOutputHasIncomingWires` | `module output <pos> must not have incoming wires` |
| モジュール出力セルが入力コンポーネント（generator・ボタン・rand_in・clock）の target と重なる | `module-output-is-input-target` | `ModuleOutputIsInputTarget` | `module output <pos> must not be an input component target` |
| モジュール出力セルが複数モジュール間で重複 | `duplicate-module-output` | `DuplicateModuleOutput` | `duplicate module output: <pos>` |
| 定義の `in` に定義の中から入力ワイヤがある | `sub-input-has-incoming-wires` | `SubInputHasIncomingWires` | `definition input port <pos> must not have incoming wires within the definition` |
| モジュールの `in` または `out` が空（ポート配列が空の定義をインスタンス化した）。定義だけなら空でもよい | `module-port-empty` | `ModulePortEmpty` | `module input and output ports must both be non-empty (module of definition "<def>" at <pos>)`。両方空なら `(module of definition "<def>")` で、`pos` は `null` |

ポートセルの重なりのうち、この表と帯制約（`sub-cell-outside-band`）に当たらないもの（モジュール入力の共有、モジュール出力を別のモジュールの入力にする連鎖など）は許可されます。許可・禁止の一覧は [sub-circuit.md の「ポートセルの重なり」](sub-circuit.md#ポートセルの重なり) を参照してください。

### 定義の中の UI コンポーネント

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| 定義の中のボタンが、定義の `in` / `out` のセルにある（cell_light・cell_color3_light の端子は置ける） | `button-on-def-port` | `ButtonOnDefPort` | `button <pos> must not be on a definition port` |
| 定義の中の rand_in が、定義の `in` / `out` のセルにある | `random-input-on-def-port` | `RandomInputOnDefPort` | `rand_in <pos> must not be on a definition port` |
| 定義の中の clock が、定義の `in` / `out` のセルにある | `clock-on-def-port` | `ClockOnDefPort` | `clock <pos> must not be on a definition port` |
| UI コンポーネントを（中のモジュールも含めて）持つ定義のモジュールに `name` がない | `unnamed-instance-with-ui-component` | `UnnamedInstanceWithUiComponent` | `module of definition "<def>" must have a name because the definition contains UI components (directly or in nested modules) (module at <pos>)` |

- 定義の中の UI コンポーネントにも、[入出力コンポーネント](#入出力コンポーネント) の制約（入力ワイヤ・重複・モジュールの出力ポート、表示コンポーネントの占有マス）が掛かります。`pos` は定義のローカル座標で、`sub_circuit_path` に定義名が入ります
- `unnamed-instance-with-ui-component` は、名前のないモジュールを置いた本体（ルート、または定義）で報告し、`pos` はそのモジュールの[位置](#モジュールの位置)（その本体の座標）です
- 定義の中の UI コンポーネントの target（cell_color3_light は 3 つの端子）は定義の本体のセルになるので、帯制約（`sub-cell-outside-band`）を受けます。例: cell_color3_light の G 端子 `(x+1, y)` が出力ポート以降の座標になるとエラーです

`WireSrcNotFound` / `WireDstNotFound` と `PortCellNotFound`（コード `port-cell-not-found`、定義ポートのセルが定義の本体にない）、`ComponentTargetNotFound`（コード `component-target-not-found`、定義の中の UI コンポーネントの target（cell_color3_light は端子）が定義の本体にない）は内部 API（`Circuit::from_parts`、`SubCircuitDef::new`、`SubCircuitDef::with_components` 等）専用です。回路 JSON ではセルがワイヤ端点とポートから推論されるため発生しません。

### 展開サイズの上限

サブ回路をすべてインライン展開した後の規模に上限があります。同じ定義を倍々に重ねると、小さな JSON から巨大な回路を作れるためです。

| 項目 | 上限 | 数え方 |
|---|---|---|
| 展開セル数 | 1,000,000 | 本体のセル数（モジュールのポートセルを含む）＋ 各モジュールの定義の展開セル数 − 定義のポート数（定義のポートはモジュールのポートと同じセル） |
| 展開後のワイヤ数 | 4,000,000 | 本体のワイヤ数 ＋ 各モジュールの定義の展開後のワイヤ数 |
| インスタンス数 | 1,000,000 | 各モジュールについて 1 ＋ その定義の中のインスタンス数 |
| ネストの深さ | 64 | モジュールを含まない本体は 0、含む本体は 1 ＋ 定義のネストの深さの最大 |

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| 展開セル数・ワイヤ数・インスタンス数のいずれかが上限を超える（cells → wires → instances の順に判定し、最初に超えた項目を報告） | `expansion-limit-exceeded` | `ExpansionLimitExceeded` | `expanded <kind> count <actual> exceeds limit <limit>`（`<kind>` は `cells` / `wires` / `instances`） |
| ネストの深さが上限を超える | `nesting-depth-limit-exceeded` | `NestingDepthLimitExceeded` | `module nesting depth exceeds limit <limit>` |

- 定義は、1 回インスタンス化したときの規模（展開セル数・ワイヤ数は定義の本体の値、インスタンス数と深さは定義自身の分の 1 を加えた値）で判定し、`sub_circuit_path` は定義名になります。ルートは本体の値で判定し、`sub_circuit_path` は空です
- 上限値はビルド時の定数です。WASM API からは、より小さい上限を指定できます（[wasm-api.md](wasm-api.md)）

### コンソール

[Console オブジェクト](#console-オブジェクト) の制約です。

| 制約 | コード | エラー種別 | メッセージ形式 |
|---|---|---|---|
| `name` が空文字列 | `invalid-console-name` | `InvalidConsoleName` | `invalid console name "": must be non-empty` |
| `name` が重複する（2 つ目の重複した名前で報告） | `duplicate-console-name` | `DuplicateConsoleName` | `duplicate console name: "<name>"` |
| `viewport` の幅・高さが有限の正の数でない | `invalid-console-viewport` | `InvalidConsoleViewport` | `console "<name>" viewport must have finite positive width and height` |
| 部品の `pos` が有限の 0 以上の数でない、または `size` が有限の正の数でない | `invalid-console-component-rect` | `InvalidConsoleComponentRect` | `console "<name>" component #<index> must have a finite non-negative pos and a finite positive size` |
| 部品がビューポートに収まらない（許容誤差 ε を超えてはみ出す） | `console-component-out-of-viewport` | `ConsoleComponentOutOfViewport` | `console "<name>" component #<index> must lie within the viewport` |
| `window` の `region` で `min.x > max.x` または `min.y > max.y` | `invalid-console-window-region` | `InvalidConsoleWindowRegion` | `console "<name>" window #<index> region min must not exceed max` |
| `button`（`light` の中を含む）/ `light` の `instance` がどのインスタンスも指さない（名前のないモジュール、空の要素を含むパス（`"/a"`、`"a//b"`）は指せない） | `instance-not-found` | `InstanceNotFound` | `unknown instance path: "<path>" (console "<name>" button #<index>)`。`light` なら `(console "<name>" light #<index>)`、`button` の `light` なら `(console "<name>" button #<index> light)` |
| `button` の（`instance`, `target`）が回路のボタンでない | `console-target-not-button` | `ConsoleTargetNotButton` | `console "<name>" button #<index> target <pos> is not a button`。`instance` が空でなければ末尾に ` in instance "<path>"` |
| `light` の（`instance`, `target`）が回路の cell_light・cell_color3_light（左上）でない | `console-target-not-light` | `ConsoleTargetNotLight` | `console "<name>" light #<index> target <pos> is not a cell_light or cell_color3_light`。`instance` が空でなければ末尾に ` in instance "<path>"` |
| `button` の `light` が回路の cell_light・cell_color3_light（左上）を指していない | `console-button-light-not-light` | `ConsoleButtonLightNotLight` | `console "<name>" button #<index> light target <pos> is not a cell_light or cell_color3_light`。`light` の `instance` が空でなければ末尾に ` in instance "<path>"` |

- `"<name>"` はコンソール名を、引用符で囲み制御文字・引用符をエスケープした形（Rust の文字列の Debug 表記）で書きます
- `<index>` はそのコンソールの `components` の添字（0 始まり。種類を問わない通し番号）です。構造化されたエラー情報では、`console_name` にコンソール名（`invalid-console-name` 以外）、`console_component_index` に `<index>`（`#<index>` を含むエラーだけ）が入ります
- `sub_circuit_path` は空配列です。`pos` は `console-target-not-button` / `console-target-not-light` / `console-button-light-not-light` で `instance` が空（ルート）のときだけ `<pos>` で、インスタンスの中を指したとき（`<pos>` は定義のローカル座標）とほかのコンソールのエラーでは `null` です
- `NaN`・`Infinity` は JSON には書けませんが、WASM の型付き入力（JS オブジェクト）では渡せます。どちらも有限でない数として上の表のエラーになります
- コンソールは回路を構築した後で検証します。報告順は「回路（ワイヤ・コンポーネント・モジュール・展開サイズの上限）→ 全コンソールの名前（配列の順に、空でないこと）→ 名前の一意性 → 全コンソールの幾何（コンソールの配列の順に、ビューポート → 部品ごとに配列の順で `pos` / `size`・収まり・`region`）→ 全コンソールの参照（コンソールの配列の順・部品の配列の順）」です。名前を幾何より先に検証するので、幾何・参照のエラーのコンソール名は必ず一意です。JSON の構文・スキーマのエラー（`json`）はこれらより先に報告されます

### 検証の規則

- `defs` のすべての定義を、参照されているかどうかに関わらず検証します。未使用の定義に誤りがあっても全体がエラーになります。展開サイズの上限も、未使用の定義に課します
- 複数の違反がある場合に、どのエラーが報告されるかは規定しません（最初に見つかった 1 つだけを返します）
- エラーメッセージの文言は互換性の対象外です。プログラムで判別する場合はコードを使ってください
- `resources/tests/parse_error/*/expected.json` には、`code`（必須）、`sub_circuit_path`（省略時は空配列）、`pos`（`[x, y]`。省略時は検証しない）、`error_contains`（メッセージの固定部分、または具体値を含む部分文字列）を書きます

## 例

### 最小の例

NOT ゲート（入力を反転する回路）:

```json
{
  "wires": [
    { "s": [0, 0], "d": [1, 0], "k": "n" }
  ]
}
```

セル `(0, 0)` の値を反転してセル `(1, 0)` に伝搬します。セル `(0, 0)` と `(1, 0)` はワイヤ端点から自動的に生成されます。

### NAND ゲートの例

```json
{
  "wires": [
    { "s": [0, 0], "d": [2, 0], "k": "n" },
    { "s": [1, 0], "d": [2, 0], "k": "n" }
  ]
}
```

セル `(0, 0)` と `(1, 0)` を入力、`(2, 0)` を出力とする NAND ゲートです。2 本の Negative ワイヤの伝搬値が OR 合成されることで NAND 演算を実現します。

### 半加算器の例

```json
{
  "wires": [
    { "s": [0, 0], "d": [1, 0], "k": "p" },
    { "s": [0, 1], "d": [1, 0], "k": "p" },
    { "s": [0, 0], "d": [1, 1], "k": "n" },
    { "s": [0, 1], "d": [1, 1], "k": "n" },
    { "s": [1, 0], "d": [2, 0], "k": "n" },
    { "s": [1, 1], "d": [2, 0], "k": "n" },
    { "s": [2, 0], "d": [3, 0], "k": "n" },
    { "s": [0, 0], "d": [2, 1], "k": "n" },
    { "s": [0, 1], "d": [2, 1], "k": "n" },
    { "s": [2, 1], "d": [3, 1], "k": "n" }
  ]
}
```

入力セル `(0, 0)` と `(0, 1)` から、和 `sum` をセル `(3, 0)` に、桁上げ `carry` をセル `(3, 1)` に出力する半加算器です。

### generator・tester の例

```json
{
  "wires": [
    { "s": [0, 0], "d": [1, 0], "k": "n" }
  ],
  "components": [
    { "type": "generator", "target": [0, 0], "pattern": "01" },
    { "type": "tester", "target": [1, 0], "expected": "10" }
  ]
}
```

NOT ゲートの入力に generator で `0, 1` を与え、出力が `1, 0` になることを tester で検証します。`loop` を省略しているので、tick 2 以降の入力は最後の値 `1` のままで、tester は検証しません。

### サブ回路を含む例

```json
{
  "wires": [
    { "s": [0, 0], "d": [2, 0], "k": "p" }
  ],
  "modules": [
    { "def": "inverter", "in": [[2, 0]], "out": [[3, 0]] }
  ],
  "defs": {
    "inverter": {
      "wires": [
        { "s": [0, 0], "d": [1, 0], "k": "n" }
      ],
      "in": [[0, 0]],
      "out": [[1, 0]]
    }
  }
}
```

その他の例は [sub-circuit.md](sub-circuit.md#使用例) を参照してください。

## シミュレーション出力

CLI の通常モード（[cli.md](../cli.md)）と、WASM の旧 API `simulate`（[wasm-api.md](wasm-api.md)）は、シミュレーション結果を次の JSON で返します。

```json
{ "ticks": [ { "tick": 0, "cells": { "0,0": 0, "1,0": 1 } } ] }
```

`ticks` 配列には、各 tick 完了時点の状態が格納されます。

| フィールド | 型 | 説明 |
|---|---|---|
| `tick` | `u64` | 完了した tick の tick 番号（0 始まり。[index.md](../index.md#tick-の数え方)） |
| `cells` | `object` | キーが `"x,y"`、値が `0` または `1` のセル状態 |

- 最初の tick 完了後の要素は `tick: 0` です
- `cells` にはルート回路の全セルが含まれます。モジュールの内部セル（定義の中のセル）は含まれません
- tester の検証結果は、CLI で `--verify` を指定したときだけ、ルートの `verification` に入ります（WASM の `simulate` の出力には含まれません）

```json
{
  "ticks": [ ... ],
  "verification": {
    "passed": false,
    "mismatches": [ { "instance": "", "target": [3, 0], "tick": 2, "expected": 1, "actual": 0 } ]
  }
}
```

| フィールド | 型 | 説明 |
|---|---|---|
| `passed` | `bool` | 不一致がなければ `true` |
| `mismatches` | `object[]` | 不一致の一覧。tick の順、同じ tick では tester の順（`components` の順） |
| `mismatches[].instance` / `target` | `string` / `[i32, i32]` | tester のインスタンスパス（ルートなら空文字列）と対象のセル |
| `mismatches[].tick` | `u64` | 不一致があった tick の tick 番号 |
| `mismatches[].expected` / `actual` | `0` / `1` | 期待値と実際の値 |

シナリオモードの出力の形式は [scenario.md](scenario.md#出力json-lines) を参照してください。
