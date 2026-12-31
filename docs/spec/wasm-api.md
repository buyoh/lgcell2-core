# WASM API

`lgcell2-core` を WASM（`wasm` feature）でビルドしたときに JavaScript から使える API の仕様です。ビルドとテストの方法は [wasm-build.md](../wasm-build.md) を参照してください。

`src/wasm_api/` で定義されます。TypeScript の型定義はビルド後の `pkg/lgcell2_core.d.ts` に出力されます。

- ステートレス API: `simulate`（`src/wasm_api/legacy.rs`）
- ステートフル API: `WasmSimulator`（`src/wasm_api/simulator.rs`、型は `src/wasm_api/types.rs`）

エラーはいずれも例外（`Error`）としてスローされます。

tick の値は、API によって意味が違います（用語は [index.md の「tick の数え方」](../index.md#tick-の数え方)）。

| 値 | 意味 |
|---|---|
| `simulate` の戻り値の `ticks[].tick` | tick 番号（0 始まり。その要素が表す tick） |
| `WasmSimulator.run()` の戻り値の `tick`、`currentTick` | 完了 tick 数（初期状態は 0、tick 0 の完了後は 1） |
| `simulate` の `ticks`、`run()` の `ticks` | 実行する tick の数 |

tick 番号・tick 数を表す値（`simulate` の `ticks`、`run` の `ticks`、`currentTick`、`WasmTickResult.tick`）はすべて `bigint` です（rand_in のシード（`setRandomSeed` / `getRandomSeed`）も `bigint` で、変換の規則は同じです）。`number` を渡すと `TypeError` になります（ただし文字列や真偽値は `BigInt` に変換されて受け付けられるため、主な防御は TypeScript の型定義です）。

## `simulate(circuit_json: string, ticks: bigint): string`

回路 JSON を受け取り、シミュレーション結果 JSON を返します。`ticks` は `BigInt` で渡します。

- `circuit_json` — 回路定義 JSON 文字列（[回路 JSON 仕様](circuit-json.md) 参照）
- `ticks` — シミュレーションする tick 数（`BigInt`）
- 戻り値 — シミュレーション結果 JSON 文字列
- 結果全体を文字列で返すため、出力 JSON が 256 MiB（268,435,456 バイト）を超える場合は例外（`output-limit-exceeded`）をスローします。明らかに超える tick 数は実行せずに拒否し、それ以外は書き出しながら数えて、超えた時点で止めます。出力 JSON は 1 tick あたり 50 バイト程度と、1 セルあたり 20 バイト程度です。大きな tick 数を実行する場合は `WasmSimulator` を使います
- rand_in のシードは既定値（`0`）です
- 経過時間を進めないので、clock は `false` のままです
- エラー時は例外をスローします

```javascript
const result = simulate(circuitJson, 3n);
const parsed = JSON.parse(result);
// parsed.ticks: Array — 各 tick のセル状態
// parsed.ticks[0].tick === 0
```

## `WasmSimulator`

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

// 毎フレームの描画には型付き配列を使う（セルの数だけ JS オブジェクトを作らない）
const positions = sim.getCellPositions(); // Int32Array [x0, y0, x1, y1, ...]。構築後に 1 回取得すればよい
const values = sim.getValues();           // Uint8Array [v0, v1, ...]（0 / 1）
sim.free();
```

### 構築

| API | 説明 |
|---|---|
| `new WasmSimulator(input: CircuitJson, limits?: WasmExpansionLimits)` | 回路 JSON と同じ形の JS オブジェクトから構築する |
| `WasmSimulator.fromJson(circuitJson: string, limits?: WasmExpansionLimits)` | 回路 JSON 文字列（[回路 JSON 仕様](circuit-json.md)）から構築する |

- 2 つの構築方法は、同じ DTO（`CircuitJson`）・同じ変換・同じエラーコードを使います。違いは入力の形と、`json` エラーの `line` / `column` が `fromJson` だけで設定されることです
- `limits` で展開サイズの上限（[回路 JSON 仕様の「展開サイズの上限」](circuit-json.md#展開サイズの上限)）を引き下げられます。`{ cells?: number, wires?: number, instances?: number, depth?: number }` で、省略した項目と、ビルド時の上限を超える値はビルド時の上限になります（引き上げはできません）。値は 0 以上の安全な整数（`Number.MAX_SAFE_INTEGER` 以下。`depth` は 2^32 未満）で指定します。負の数・小数・`Infinity` などは `json` エラーです

### 実行・状態

| API | 説明 |
|---|---|
| `run(ticks: bigint): WasmTickResult` | 指定 tick 数を実行し、最終状態を返す。`runSteps()` で tick の途中（`isUpdating`）なら、最初の 1 tick は残りのセルだけを処理して完了させる |
| `runSteps(maxSteps: number): WasmStepRunResult` | 最大 `maxSteps` セル分だけ処理を進める。1 ステップはサブ回路を展開した後のセル 1 個（モジュールの内部セルも 1 個ずつ数える）なので、1 回の呼び出しのコストは `maxSteps` に比例する。tick が完了した時点で止まり `completed: true` を返す。`maxSteps` が 0〜2^32−1 の整数でなければ例外（`invalid-max-steps`） |
| `currentTick: bigint`（読み取り専用） | 完了した tick 数 |
| `isUpdating: boolean`（読み取り専用） | tick の途中かどうか。`true` の間、`getState()` / `getValues()` / `getCell()` は前 tick の値を含む |
| `getState(): WasmCellState[]` | 全セルの状態を返す。呼ぶたびにセルの数だけ JS オブジェクトを作るので、毎フレーム取得する用途では `getValues()` を使う |
| `getCellPositions(): Int32Array` | ルート回路のセルの座標を `[x0, y0, x1, y1, ...]` で返す。順序は処理順（座標の辞書順）。回路は不変なので、構築後に 1 回取得すればよい |
| `getValues(): Uint8Array` | `getCellPositions()` と同じ順のセルの値（0 / 1）。`getState()` と同じく、直近に完了した tick の値 |
| `getCell(x: number, y: number): boolean \| undefined` | 指定セルの値を返す。セルがなければ `undefined`（[不正な座標](#座標の引数)も同じ） |
| `getInstanceCell(path: string, x: number, y: number): boolean \| undefined` | インスタンスパス（例: `"adder0/ha1"`。空文字列はルート。[sub-circuit.md](sub-circuit.md#インスタンス名とインスタンスパス)）が指すインスタンスの、定義のローカル座標のセルの値を返す。値は直近に完了した tick のもの。セルがなければ `undefined`（[不正な座標](#座標の引数)も同じ）、パスがどのインスタンスも指さないなら例外（`unknown-instance`） |
| `setCell(x: number, y: number, value: boolean): void` | 指定セルの値を設定する（入力注入用）。現在の値と前 tick の値の両方を設定する。ワイヤで駆動されるセルの値は次の tick で再計算されるが、そのセルを入力元とする遅延ワイヤは設定した値を読む（順序回路の初期状態に使える）。[不正な座標](#座標の引数)なら例外（`invalid-coordinate`）、存在しないセルなら例外（`unknown-cell`）、tick の途中（`isUpdating`）なら例外（`set-cell-while-updating`） |
| `setInteractiveInput(path: string, x: number, y: number, value: boolean): void` | インスタンスパス（空文字列はルート）の、定義のローカル座標のボタン（`toggle_btn` / `pulse_btn` / `push_btn`）の値を設定する。値は次の tick の開始時に対象セルへ書き込まれ、すぐには `getCell()` などに反映されない。tick の途中（`isUpdating`）でも呼べ、次の tick から効く。`pulse_btn` は書き込んだ 1 tick だけ `true` で、その後 `false` に戻る。`toggle_btn` の反転は呼び出し側で行う（現在の値は `getInteractiveInputs()`）。[不正な座標](#座標の引数)なら例外（`invalid-coordinate`）、パスがどのインスタンスも指さないなら例外（`unknown-instance`）、ボタンでないなら例外（`not-interactive-input`） |
| `getInteractiveInputs(): WasmInteractiveInput[]` | ボタンの一覧と現在の値（次の tick で書き込まれる値）。ルートのボタン（`components` の順）、続いて各インスタンスの定義のボタン（インスタンスパス、座標の順）。rand_in は操作できる入力ではないので含まない |
| `getOutputComponents(): WasmOutputComponent[]` | 出力コンポーネント（tester・cell_light・cell_color3_light）の一覧。ルートの出力（`components` の順）、続いて各インスタンスの定義の cell_light・cell_color3_light（2 種類を合わせて、インスタンスパス、座標の順）。cell_color3_light の `x`, `y` は左上（R 端子）。cell_light の点灯状態は `getCell()` / `getInstanceCell()` で読む。cell_color3_light の端子の値は `getCell(x, y)`（R）・`getCell(x+1, y)`（G）・`getCell(x, y+1)`（B）で読む（インスタンスの中は `getInstanceCell(instance, ...)`。定義ポートの端子は、同一視した親側のセルの値になる） |
| `getConsoles(): WasmConsole[]` | 回路のコンソール（[回路 JSON 仕様の「Console オブジェクト」](circuit-json.md#console-オブジェクト)）の配置を、回路 JSON の `consoles` の順で返す。コンソールがなければ空の配列。button・light には参照先の種類（`kind`）を解決して加える。回路は不変なので、構築後に 1 回取得すればよい（[コンソールの描画と操作](#コンソールの描画と操作)） |
| `setRandomSeed(seed: bigint): void` | rand_in のシードを設定する。次の tick の開始時から効く。tick の途中（`isUpdating`）でも呼べ、そのときも次の tick から効く（完了した tick の値は変わらない） |
| `getRandomSeed(): bigint` | rand_in の現在のシード（0〜2^64−1）。既定値は `0` |
| `advanceTime(ms: number): void` | 経過時間を `ms` ミリ秒進める（tick は進めない）。次の tick の開始時から clock の値に効く。tick の途中（`isUpdating`）でも呼べ、そのときも次の tick から効く。負・`NaN`・無限大・大きすぎる値は例外（`invalid-time-advance`。経過時間は変わらない） |
| `elapsedTime: number`（読み取り専用） | 経過時間（ミリ秒）。初期値は `0` |
| `free(): void` | wasm 側のメモリを解放する |

### 座標の引数

`getCell` / `getInstanceCell` / `setCell` / `setInteractiveInput` の `x` / `y` は、符号付き 32 bit 整数の範囲（−2^31〜2^31−1）の整数です。整数でない値（小数・`NaN`・無限大）と範囲外の値は不正な座標で、別のセルに読み替えることはありません。値を読む API は `undefined` を返し、値を設定する API は例外（`invalid-coordinate`）をスローします。JavaScript の数値への変換により `null` は 0 になります（`number` 以外の値の主な防御は TypeScript の型定義です）。

- `setCell` / `setInteractiveInput`: 例外（`invalid-coordinate`）。値は変わらない。ほかのエラー（`unknown-instance`、`set-cell-while-updating` など）より先に判定する
- `getCell` / `getInstanceCell`: `undefined`。`getInstanceCell` のパスがどのインスタンスも指さなければ、座標にかかわらず例外（`unknown-instance`）

### rand_in のシード

rand_in（[回路 JSON 仕様](circuit-json.md#rand_in)）の値は、シード・回路の中の位置・tick 番号だけで決まります。シードは回路 JSON には書かず、シミュレータが持ちます（既定値 `0`）。

- 同じシード・同じ回路なら、何度実行しても同じ値になります。値を決めるアルゴリズムはバージョン間で変わることがあります
- `seed` の変換は `run(ticks)` と同じです（`number` は `TypeError`、文字列などは `BigInt` に変換されます）。負の値・2^64 以上の値は 2^64 で割った余りになります。`getRandomSeed()` は符号なし（0〜2^64−1）で返します
- 実行ごとに違う系列にするなら、構築直後にランダムなシードを設定します。同じ結果を再現するなら、同じシードを設定します

```javascript
const sim = WasmSimulator.fromJson(json);
const [hi, lo] = crypto.getRandomValues(new Uint32Array(2));
sim.setRandomSeed((BigInt(hi) << 32n) | BigInt(lo));
```

### 経過時間と clock

clock（[回路 JSON 仕様](circuit-json.md#clock)）の値は、シミュレータの経過時間で決まります。経過時間は tick とは別で、コアは 1 秒あたりの tick の数を決めません。GUI が実時間に合わせて `advanceTime` で進めます。

- フレームごとに、前のフレームからの実時間（`performance.now()` の差分）を `advanceTime` に渡してから、そのフレームの tick を進めます
- 1 回の `advanceTime` の後の tick はすべて同じ経過時間を見ます。clock の反転は `advanceTime` の呼び出しごとに 1 回までなので、1 フレームに多数の tick を進めると、速い clock（`"1/60"` など）の反転はフレームの頻度までになります（30fps なら 1 秒に 30 回）
- 1 フレームに 1 tick しか進まない（tick が遅い）環境では、間隔がフレームより短い clock は毎 tick 反転します
- 一時停止中は `advanceTime` を呼びません。呼ぶと、再開後に clock が反転します（過ぎた境界が 2〜3 つなら、再開後の tick と次に時間が進んだ tick で 2 回反転して値が戻ります）

```javascript
const ticksPerFrame = 1n;          // run() の tick 数は bigint
let last = performance.now();
function frame(now) {
  if (!paused) {
    sim.advanceTime(now - last);   // 前のフレームからの実時間
    sim.run(ticksPerFrame);
  }
  last = now;                      // 一時停止中の時間は進めない
  requestAnimationFrame(frame);
}
```

### コンソールの描画と操作

コンソールを操作する専用の API はありません。GUI は `getConsoles()` で全コンソールの配置を取得し、`title`（ないか空なら `name`）で切り替えて表示します（最初に表示するのは配列の先頭を推奨）。コンソールを保存・指定するときは `name` を使います。各コンソールの配置を、[回路 JSON 仕様の「GUI の描画と操作の規則」](circuit-json.md#gui-の描画と操作の規則) に従って描画し、部品の参照先（`instance`, `target`）で既存の API を呼びます。

- 拡大縮小: 表示領域 `(W, H)` に対して倍率 `s = min(W / viewport[0], H / viewport[1])` で一様に拡大縮小し、中央に置く
- 重なり: `components` の順に描画し（後ろが上）、クリックは位置を含む button のうち最も後ろのものに届く（light・window は透過する）

| 部品 | 使う API |
|---|---|
| button の色（`light` があるとき） | `light` の `kind` に応じて、下の light と同じ |
| button の色（`light` がないとき） | 参照するボタンの target のセルを `getCell(x, y)`（`instance` が空）/ `getInstanceCell(instance, x, y)` で読む |
| button の操作 | `setInteractiveInput(instance, x, y, value)`。押したときの挙動は `kind` で決める（toggle の反転には `getInteractiveInputs()` の現在の値を使う） |
| light の点灯（`kind: "cell_light"`） | target のセルを `getCell` / `getInstanceCell` で読む |
| light の色（`kind: "cell_color3_light"`） | target を左上（R 端子）として、3 つの端子のセル `(x, y)`・`(x+1, y)`・`(x, y+1)` を `getCell` / `getInstanceCell` で読む（グリッドの上の cell_color3_light と同じ） |
| window の描画 | `getCellPositions()` / `getValues()`（ルート回路）と、GUI が保持している回路 JSON（ワイヤ・コンポーネント） |

### 入力型

回路 JSON（[スキーマ v2](circuit-json.md#スキーマ)）と同じ形です。TS の型名は JS のオブジェクトを表します（JSON 文字列ではありません）。

| 型 | フィールド |
|---|---|
| `CircuitJson` | `wires: WireJson[]`、`components?: ComponentJson[]`、`modules?: ModuleJson[]`、`defs?: Record<string, DefJson>`、`consoles?: ConsoleJson[]`。旧スキーマのフィールド（`input` / `output` / `subs` / `generators` / `testers` / `sub_circuits`）は `never` で、値が `undefined` でもキーがあればエラーになる |
| `WireJson` | `s: [number, number]`、`d: [number, number]`、`k: WireKindJson`（`"p" \| "n"`）、`expect_delayed?: boolean` |
| `ComponentJson` | `{ type: "generator"; target: [number, number]; pattern: string; loop?: boolean }`、`{ type: "tester"; target: [number, number]; expected: string; loop?: boolean; instance?: string }`、`{ type: "toggle_btn" \| "pulse_btn" \| "push_btn"; target: [number, number] }`、`{ type: "rand_in"; target: [number, number] }`、`{ type: "clock"; target: [number, number]; interval: ClockIntervalJson }`、`{ type: "cell_light"; target: [number, number] }`、`{ type: "cell_color3_light"; target: [number, number] }` のいずれか |
| `DefComponentJson` | `{ type: "toggle_btn" \| "pulse_btn" \| "push_btn"; target: [number, number] }`、`{ type: "rand_in"; target: [number, number] }`、`{ type: "clock"; target: [number, number]; interval: ClockIntervalJson }`、`{ type: "cell_light"; target: [number, number] }`、`{ type: "cell_color3_light"; target: [number, number] }` のいずれか |
| `ClockIntervalJson` | `"10" \| "5" \| "2" \| "1" \| "1/2" \| "1/10" \| "1/30" \| "1/60"` |
| `ModuleJson` | `name?: string`、`def: string`、`in: [number, number][]`、`out: [number, number][]` |
| `DefJson` | `wires: WireJson[]`、`in: [number, number][]`、`out: [number, number][]`、`modules?: ModuleJson[]`、`components?: DefComponentJson[]` |
| `ConsoleJson` | `name: string`、`title?: string`、`viewport: [number, number]`、`components?: ConsoleComponentJson[]` |
| `ConsoleComponentJson` | `{ type: "button"; pos: [number, number]; size: [number, number]; label?: string; target: [number, number]; instance?: string; light?: ConsoleLightRefJson }`、`{ type: "light"; pos: [number, number]; size: [number, number]; label?: string; target: [number, number]; instance?: string; shape?: ConsoleLightShapeJson }`、`{ type: "window"; pos: [number, number]; size: [number, number]; label?: string; region: ConsoleRegionJson; instance?: never }` のいずれか。window の `instance` は書くとエラー（`json`） |
| `ConsoleLightShapeJson` | `"circle" \| "rect"`（light の形。省略・`null` は `"circle"`） |
| `ConsoleLightRefJson` | `target: [number, number]`、`instance?: string` |
| `ConsoleRegionJson` | `min: [number, number]`、`max: [number, number]` |
| `WasmExpansionLimits` | `cells?: number`、`wires?: number`、`instances?: number`、`depth?: number` |

tester（`type: "tester"`）も指定できますが、検証結果は WASM の出力に含まれません。

### 戻り値型

| 型 | フィールド |
|---|---|
| `WasmTickResult` | `tick: bigint`（完了 tick 数。`currentTick` と同じ）、`cells: WasmCellState[]` |
| `WasmStepRunResult` | `steps_executed: number`、`ticks_completed: number`（0 または 1）、`completed: boolean` |
| `WasmCellState` | `x: number`、`y: number`、`value: boolean` |
| `WasmInteractiveInput` | `instance: string`（インスタンスパス。空文字列はルート）、`x: number`、`y: number`（定義のローカル座標）、`kind: "toggle_btn" \| "pulse_btn" \| "push_btn"`、`value: boolean`（次の tick で書き込まれる値。`pulse_btn` は tick の完了後 `false`） |
| `WasmOutputComponent` | `instance: string`、`x: number`、`y: number`（cell_color3_light は左上 = R 端子）、`kind: WasmOutputKind` |
| `WasmOutputKind` | `"tester" \| "cell_light" \| "cell_color3_light"` |
| `WasmConsole` | `name: string`（コンソール名。回路の中で一意）、`title?: string`（回路 JSON で省略・`null` のときはキーがない）、`viewport: [number, number]`、`components: WasmConsoleComponent[]`（回路 JSON の `consoles[].components` の順。描画順で、後ろが上） |
| `WasmConsoleComponent` | `{ type: "button"; pos; size; label?; instance: string; target: [number, number]; kind: "toggle_btn" \| "pulse_btn" \| "push_btn"; light?: WasmConsoleLightRef }`、`{ type: "light"; pos; size; label?; instance: string; target: [number, number]; kind: WasmOutputKind; shape: "circle" \| "rect" }`、`{ type: "window"; pos; size; label?; region: WasmConsoleRegion }` のいずれか。`pos` / `size` は `[number, number]`、`label` と button の `light` は回路 JSON で省略したときはキーがない。`instance` は省略を空文字列（ルート）に、light の `shape` は省略・`null` を `"circle"` に正規化する（常にキーがある）。`target` は定義のローカル座標。light の `kind` は `"cell_light"` または `"cell_color3_light"`（`"tester"` にはならない。cell_color3_light の `target` は左上 = R 端子） |
| `WasmConsoleLightRef` | `instance: string`、`target: [number, number]`、`kind: WasmOutputKind`（light の `instance` / `target` / `kind` と同じ） |
| `WasmConsoleRegion` | `min: [number, number]`、`max: [number, number]`（含む-含む、ルート回路の座標） |

## エラー

`simulate`、`WasmSimulator` の `constructor` / `fromJson()` / `runSteps()` / `setCell()` / `getInstanceCell()` / `setInteractiveInput()` / `advanceTime()` は、失敗すると `Error` インスタンスを throw します。`message` に加えて、[構造化されたエラー情報](circuit-json.md#構造化されたエラー情報) と同じプロパティを持ちます。TypeScript では、生成される `.d.ts` がエクスポートする `WasmErrorInfo` を使い、`Error & WasmErrorInfo` として扱えます。

```typescript
// 生成される WasmErrorInfo
interface WasmErrorInfo {
  code: string;                    // 安定したエラーコード（例: "self-loop"）
  message: string;                 // 文言は互換性の対象外
  sub_circuit_path: string[];      // 定義名（外側から）
  pos: [number, number] | null;    // 関係するセル（サブ回路内なら定義内の座標）
  line: number | null;             // JSON エラーの行（1 始まり）。JSON 文字列の入力のときだけ
  column: number | null;           // 行頭からのバイト数（EOF では 0 もありうる）
  console_name: string | null;     // 関係するコンソールの名前
  console_component_index: number | null; // 関係するコンソール部品の添字（consoles[].components の 0 始まり）
  scenario_location: string | null; // CLI のシナリオのエラー用。WASM では常に null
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

コードの一覧は [spec/circuit-json.md の「制約とエラー」](circuit-json.md#制約とエラー) を参照してください。ほかに、シミュレーション出力 JSON の生成失敗（`output`）、`setCell()` / `setInteractiveInput()` に整数でない・32 bit 整数の範囲外の座標を渡した場合（`invalid-coordinate`。`pos` は `null`）、`setCell()` で存在しないセルを指定した場合（`unknown-cell`）、tick の途中に `setCell()` を呼んだ場合（`set-cell-while-updating`）、`simulate` の出力が大きすぎる場合（`output-limit-exceeded`）、`getInstanceCell()` / `setInteractiveInput()` のパスがどのインスタンスも指さない場合（`unknown-instance`）、`setInteractiveInput()` で指したセルがボタンでない場合（`not-interactive-input`。`pos` はパスが空のときだけ設定され、インスタンスの中を指したときは `null`）、`advanceTime()` に負・`NaN`・無限大・大きすぎる値を渡した場合（`invalid-time-advance`）、`runSteps()` のステップ数が正しくない場合（`invalid-max-steps`）があります。

型付きコンストラクタ（`new WasmSimulator(input)`）で、`input` が型定義に合わない（必須フィールドの欠落など）場合も、コード `json` のエラーになります（`line` / `column` は `null`）。
