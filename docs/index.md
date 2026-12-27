# LGCELL2 ドキュメント

LGCELL2 は、論理回路をグリッドベースの有向グラフとしてモデリングし、ステップ単位でシミュレーションを実行する回路エディタ／シミュレータです。

## 基本コンセプト

- **セル（Cell）**: グリッド座標 `(x, y)` 上に配置される計算単位。`bool` 値（0 / 1）を保持します。
- **ワイヤ（Wire）**: セル間を結ぶ有向辺。**Positive**（そのまま伝搬）と **Negative**（反転伝搬）の 2 種類の極性があります。
- **回路（Circuit）**: セルとワイヤの集合で構成される有向グラフ。

## 回路の動作原理

全セルの初期値は 0 です。

### セル値の合成

1 つのセルに複数の入力ワイヤが接続される場合、全伝搬値の **OR（最大値）** を取ります。

- 入力ワイヤなし → 前 tick の値を保持（ただし外部駆動セルを除く）
- Positive ワイヤ → 入力元の値をそのまま伝搬
- Negative ワイヤ → 入力元の値を反転して伝搬
- 複数ワイヤ → 全伝搬値の OR

**外部駆動セル**: 値が回路のワイヤではなく外部から与えられるセルです。

- 入力コンポーネント（generator・ボタン・rand_in・clock）の target は外部駆動セルです。各 tick の処理開始時に、コンポーネントが値を書き込みます。target に入力ワイヤは接続できません（[制約](spec/circuit-json.md#入出力コンポーネント)）

サブ回路のモジュールの出力ポートと定義の入力ポートは、展開後は普通のセルです（[sub-circuit.md の「インライン展開との等価性」](spec/sub-circuit.md#インライン展開との等価性)）。

### 万能性

Negative ワイヤを 2 本束ねることで NAND ゲートを構成できます。NAND は万能ゲートであるため、あらゆる論理関数の実現が可能です。

### 伝搬遅延

ワイヤの遅延はセル座標の辞書順 `(x, y)` で自動的に決まります。`src` は入力元、`dst` は出力先のセルです（回路 JSON では `s` / `d` と書きます）。

| 条件 | 遅延 | 説明 |
|------|------|------|
| `dst >= src`（辞書順） | 即時 | 同一 tick 内で伝搬 |
| `dst < src`（辞書順） | 1 tick | 前 tick の値を使用 |

組合せ回路はワイヤを辞書順で前方に配置すれば 1 tick で結果が確定します。逆方向のワイヤには自動的に 1 tick の遅延が入り、順序回路（フリップフロップ等）を構成できます。

意図しない遅延に気づくには、遅延するワイヤを CLI の `--inspect`（[cli.md](cli.md#診断モード)）で一覧するか、ワイヤに `expect_delayed`（[circuit-json.md](spec/circuit-json.md#wire-オブジェクト)）を書いて、座標で決まる遅延と違えばエラーにします。

### tick の数え方

| 用語 | 意味 | 使われる場所 |
|---|---|---|
| tick 番号 | 実行する（した）tick の 0 始まりの番号。最初の tick は tick 0 | JSON 出力の `ticks[].tick`（CLI 通常モード、WASM の `simulate`）、generator の `pattern[t]`、tester の `expected[t]` |
| 完了 tick 数 | 完了した tick の数。初期状態は 0、tick 0 の完了後は 1 | View モードのステータスバー、WASM の `run()` の戻り値・`currentTick` |

完了 tick 数が n のとき、次に実行する tick の番号は n です。

1 秒あたりの tick の数は決まっていません（環境・回路の大きさ・GUI の設定で変わります）。実時間に合わせて動く clock（[circuit-json.md](spec/circuit-json.md#clock)）は、tick とは別の**経過時間**で動きます。経過時間はシミュレータを動かす側（GUI の `advanceTime`、CLI のビューモード、シナリオの `tick_duration_ms`）が進め、CLI の通常モードと WASM の `simulate` では進みません。

## 使い方

| ドキュメント | 内容 |
|---|---|
| [cli.md](cli.md) | コマンドラインの使い方（通常モード・シナリオモード） |
| [view-mode.md](view-mode.md) | ビューモード（`--view`）の使い方 |
| [wasm-build.md](wasm-build.md) | WASM のビルドとテスト |
| [tools/samples/README.md](../tools/samples/README.md) | 大規模サンプル（電卓・ライフゲーム）の生成と実行 |

## 仕様ドキュメント

| ドキュメント | 内容 |
|---|---|
| [spec/circuit-json.md](spec/circuit-json.md) | 回路 JSON ファイルの仕様 |
| [spec/sub-circuit.md](spec/sub-circuit.md) | サブ回路（再利用可能な回路テンプレート）の仕様 |
| [spec/scenario.md](spec/scenario.md) | シナリオ（`--scenario`。操作の列・期待値・観測）と、その出力の仕様 |
| [spec/wasm-api.md](spec/wasm-api.md) | WASM API（`simulate`、`WasmSimulator`、入出力の型、エラー）の仕様 |
