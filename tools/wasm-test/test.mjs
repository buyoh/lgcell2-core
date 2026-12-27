import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));
const pkgDir = join(__dirname, "../../pkg");

const wasmPath = join(pkgDir, "lgcell2_core_bg.wasm");
const wasmBytes = await readFile(wasmPath);

const bg = await import("../../pkg/lgcell2_core_bg.js");

const wasmModule = await WebAssembly.compile(wasmBytes);
const imports = { "./lgcell2_core_bg.js": bg };
const wasmInstance = await WebAssembly.instantiate(wasmModule, imports);

bg.__wbg_set_wasm(wasmInstance.exports);

if (wasmInstance.exports.__wbindgen_start) {
  wasmInstance.exports.__wbindgen_start();
}

const { simulate, WasmSimulator } = bg;

// simulate (BigInt)
{
  const circuit = JSON.stringify({
    wires: [{ s: [0, 0], d: [1, 0], k: "p" }],
  });

  const result = simulate(circuit, 3n);
  const parsed = JSON.parse(result);

  assert.ok(Array.isArray(parsed.ticks), "ticks is array");
  assert.equal(parsed.ticks.length, 3, "3 ticks");
  console.log("PASS: simulate (BigInt)");
}

// WasmSimulator の tick は bigint
{
  const circuit = JSON.stringify({
    wires: [{ s: [0, 0], d: [1, 0], k: "p" }],
  });
  const sim = WasmSimulator.fromJson(circuit);

  const result = sim.run(3n);
  assert.equal(typeof result.tick, "bigint", "WasmTickResult.tick is bigint");
  assert.equal(typeof sim.currentTick, "bigint", "currentTick is bigint");
  assert.equal(result.tick, 3n, "tick is 3n after run(3n)");
  assert.equal(result.tick, sim.currentTick, "tick equals currentTick");

  // number を渡すと TypeError（webui の追従漏れを検出できる）
  assert.throws(() => sim.run(3), TypeError, "run(number) should throw TypeError");
  assert.equal(sim.currentTick, 3n, "currentTick unchanged after rejected run");

  sim.free();
  console.log("PASS: WasmSimulator tick is bigint");
}

{
  assert.throws(
    () => simulate("invalid json", 1n),
    (e) => {
      assert.ok(e instanceof Error, "thrown value is an Error");
      assert.equal(e.code, "json");
      assert.equal(typeof e.message, "string");
      assert.equal(e.line, 1);
      assert.equal(typeof e.column, "number");
      assert.deepEqual(e.sub_circuit_path, []);
      assert.equal(e.pos, null);
      return true;
    },
    "should throw on invalid json",
  );

  console.log("PASS: invalid json error");
}

{
  const circuit = JSON.stringify({
    wires: [{ s: [0, 0], d: [1, 0], k: "unknown" }],
  });

  assert.throws(
    () => simulate(circuit, 1n),
    (e) => {
      // スキーマ v2 では k は enum で、未知の値は serde のエラー（コード json）
      assert.equal(e.code, "json");
      assert.equal(e.line, 1);
      return true;
    },
    "should throw on invalid wire kind",
  );

  console.log("PASS: invalid wire kind error");
}

// サブ回路内のエラー: code は内側、定義名は sub_circuit_path、pos は定義内の座標
{
  const circuit = JSON.stringify({
    wires: [],
    defs: {
      bad: {
        wires: [{ s: [0, 0], d: [0, 0], k: "p" }],
        in: [],
        out: [],
      },
    },
  });

  assert.throws(
    () => simulate(circuit, 1n),
    (e) => {
      assert.equal(e.code, "self-loop");
      assert.deepEqual(e.sub_circuit_path, ["bad"]);
      assert.deepEqual(e.pos, [0, 0]);
      return true;
    },
    "should throw on self-loop in sub-circuit",
  );

  console.log("PASS: sub-circuit error info");
}

// WasmSimulator.fromJson: 構造化されたエラー
{
  assert.throws(
    () => WasmSimulator.fromJson(JSON.stringify({ wires: [{ s: [0, 0], d: [1, 0], k: "foo" }] })),
    (e) => {
      assert.ok(e instanceof Error, "thrown value is an Error");
      assert.equal(typeof e.stack, "string");
      assert.equal(e.code, "json");
      return true;
    },
    "should throw on invalid wire kind",
  );

  console.log("PASS: fromJson error info");
}

// WasmSimulator.setCell: 存在しないセル
{
  const sim = WasmSimulator.fromJson(
    JSON.stringify({ wires: [{ s: [0, 0], d: [1, 0], k: "p" }] }),
  );
  assert.throws(
    () => sim.setCell(99, 99, true),
    (e) => {
      assert.equal(e.code, "unknown-cell");
      assert.deepEqual(e.pos, [99, 99]);
      return true;
    },
    "should throw on unknown cell",
  );
  sim.free();

  console.log("PASS: setCell error info");
}

// 整数でない・i32 の範囲外の座標: 書き込みは invalid-coordinate、読み取りは undefined
// （以前は ToInt32 で変換され、2**32 や 0.5 が黙ってセル (0, 0) に当たっていた）
{
  const sim = WasmSimulator.fromJson(
    JSON.stringify({
      wires: [{ s: [0, 0], d: [1, 0], k: "p" }],
      components: [{ type: "toggle_btn", target: [0, 0] }],
    }),
  );
  const isInvalidCoordinate = (e) => {
    assert.ok(e instanceof Error, "thrown value is an Error");
    assert.equal(e.code, "invalid-coordinate");
    assert.equal(e.pos, null);
    return true;
  };
  for (const value of [2 ** 32, -(2 ** 32), 2 ** 31, 0.5, NaN, Infinity, undefined]) {
    for (const [x, y] of [[value, 0], [0, value]]) {
      assert.throws(() => sim.setCell(x, y, true), isInvalidCoordinate, `setCell(${x}, ${y})`);
      assert.throws(
        () => sim.setInteractiveInput("", x, y, true),
        isInvalidCoordinate,
        `setInteractiveInput(${x}, ${y})`,
      );
      assert.equal(sim.getCell(x, y), undefined, `getCell(${x}, ${y})`);
      assert.equal(sim.getInstanceCell("", x, y), undefined, `getInstanceCell(${x}, ${y})`);
    }
  }
  assert.equal(sim.getCell(0, 0), false, "cell unchanged after rejected setCell");
  assert.equal(sim.getInteractiveInputs()[0].value, false, "button unchanged after rejection");
  // 座標が不正でも、パスの誤りは unknown-instance のまま
  assert.throws(
    () => sim.getInstanceCell("none", 2 ** 32, 0),
    (e) => {
      assert.equal(e.code, "unknown-instance");
      return true;
    },
  );
  // 書き込みは、パスの誤り・tick の途中より先に座標を判定する
  assert.throws(() => sim.setInteractiveInput("none", 0.5, 0, true), isInvalidCoordinate);
  sim.runSteps(1);
  assert.equal(sim.isUpdating, true, "in the middle of a tick");
  assert.throws(() => sim.setCell(0.5, 0, true), isInvalidCoordinate);
  sim.free();
  console.log("PASS: invalid coordinates");
}

// 型付きコンストラクタ: fromJson と同じ形のオブジェクト（CircuitJson）を受け取る
const inverterCircuit = {
  wires: [{ s: [0, 0], d: [2, 0], k: "p" }],
  components: [
    { type: "generator", target: [0, 0], pattern: "01", loop: true },
    { type: "tester", target: [3, 0], expected: "10", loop: true },
  ],
  modules: [{ def: "inverter", in: [[2, 0]], out: [[3, 0]] }],
  defs: {
    inverter: {
      wires: [{ s: [0, 0], d: [1, 0], k: "n" }],
      in: [[0, 0]],
      out: [[1, 0]],
    },
  },
};

{
  const typed = new WasmSimulator(inverterCircuit);
  const fromJson = WasmSimulator.fromJson(JSON.stringify(inverterCircuit));
  for (let i = 0; i < 4; i++) {
    assert.deepEqual(typed.run(1n), fromJson.run(1n), `tick ${i}: typed input equals fromJson`);
  }
  // tick 3 の入力は 1 なので、インバータの出力は 0
  assert.equal(typed.getCell(3, 0), false, "inverter output at tick 3");
  typed.free();
  fromJson.free();
  console.log("PASS: typed constructor equals fromJson");
}

// 型付きコンストラクタ: 変換の失敗もコード付きの構造化エラーになる
{
  assert.throws(
    () => new WasmSimulator({ wires: [], subs: {} }),
    (e) => {
      assert.ok(e instanceof Error, "thrown value is an Error");
      assert.equal(e.code, "json");
      assert.match(e.message, /legacy schema field 'subs'/);
      assert.equal(e.line, null);
      assert.equal(e.column, null);
      return true;
    },
    "legacy field in typed input",
  );
  // 旧 WASM 型付き入力（WasmCircuitInput）の形も黙って受け付けない
  assert.throws(
    () => new WasmSimulator({ wires: [], generators: [{ target: [0, 0], pattern: "1" }] }),
    (e) => {
      assert.equal(e.code, "json");
      assert.match(e.message, /legacy schema field 'generators'/);
      return true;
    },
    "legacy WasmCircuitInput shape",
  );
  assert.throws(
    () => new WasmSimulator({ wires: [], modules: [{ def: "missing", in: [[0, 0]], out: [[1, 0]] }] }),
    (e) => {
      assert.equal(e.code, "sub-circuit-not-found");
      return true;
    },
    "unknown definition in typed input",
  );
  console.log("PASS: typed constructor error info");
}

// getCellPositions / getValues: 型付き配列で、getState と同じ順・同じ値
{
  const sim = new WasmSimulator(inverterCircuit);
  const positions = sim.getCellPositions();
  assert.ok(positions instanceof Int32Array, "getCellPositions returns Int32Array");
  // ルートのセル (0,0), (2,0), (3,0)。内部セルは含まない
  assert.deepEqual(Array.from(positions), [0, 0, 2, 0, 3, 0]);

  sim.run(2n);
  const values = sim.getValues();
  assert.ok(values instanceof Uint8Array, "getValues returns Uint8Array");
  const state = sim.getState();
  assert.deepEqual(Array.from(values), state.map((c) => (c.value ? 1 : 0)));
  assert.deepEqual(
    state.map((c) => [c.x, c.y]),
    [[0, 0], [2, 0], [3, 0]],
    "getState has the same order as getCellPositions",
  );
  sim.free();
  console.log("PASS: getCellPositions / getValues");
}

// limits: 引き下げだけができる。省略時と DEFAULT 超えはビルド定数の上限
{
  const text = JSON.stringify(inverterCircuit);
  WasmSimulator.fromJson(text).free();
  WasmSimulator.fromJson(text, undefined).free();
  WasmSimulator.fromJson(text, { cells: 1e15, depth: 1000 }).free();
  new WasmSimulator(inverterCircuit, {}).free();

  for (const build of [
    () => WasmSimulator.fromJson(text, { cells: 2 }),
    () => new WasmSimulator(inverterCircuit, { cells: 2 }),
  ]) {
    assert.throws(build, (e) => {
      assert.equal(e.code, "expansion-limit-exceeded");
      return true;
    });
  }
  assert.throws(
    () => WasmSimulator.fromJson(text, { depth: 0 }),
    (e) => {
      assert.equal(e.code, "nesting-depth-limit-exceeded");
      assert.deepEqual(e.sub_circuit_path, ["inverter"]);
      return true;
    },
  );
  assert.throws(
    () => WasmSimulator.fromJson(text, { cells: -1 }),
    (e) => {
      assert.equal(e.code, "json");
      return true;
    },
    "invalid limits value",
  );
  console.log("PASS: expansion limits");
}

// clock: advanceTime / elapsedTime と、advanceTime の不正な値
{
  const sim = WasmSimulator.fromJson(
    JSON.stringify({
      wires: [],
      components: [{ type: "clock", target: [0, 0], interval: "1" }],
    }),
  );
  assert.equal(sim.elapsedTime, 0, "elapsedTime is 0 initially");
  sim.run(1n);
  assert.equal(sim.getCell(0, 0), false, "clock starts false");
  sim.advanceTime(1000);
  assert.equal(sim.elapsedTime, 1000, "elapsedTime is the sum of advances");
  sim.run(1n);
  assert.equal(sim.getCell(0, 0), true, "clock flips after 1 second");
  for (const value of [-1, NaN, Infinity]) {
    assert.throws(
      () => sim.advanceTime(value),
      (e) => {
        assert.equal(e.code, "invalid-time-advance");
        return true;
      },
      `advanceTime(${value}) should throw`,
    );
  }
  assert.equal(sim.elapsedTime, 1000, "elapsedTime unchanged after rejected advance");
  sim.free();
  console.log("PASS: clock advanceTime");
}

// getConsoles: button の light（参照先の種類を解決する。省略したときはキーがない）
{
  const button = { type: "button", pos: [0, 0], size: [1, 1], target: [0, 0] };
  const sim = new WasmSimulator({
    wires: [{ s: [0, 0], d: [1, 0], k: "p", expect_delayed: false }],
    components: [
      { type: "toggle_btn", target: [0, 0] },
      { type: "cell_light", target: [1, 0] },
    ],
    consoles: [
      { name: "c", viewport: [4, 4], components: [{ ...button, light: { target: [1, 0] } }, button] },
    ],
  });
  const [lit, plain] = sim.getConsoles()[0].components;
  assert.deepEqual(lit.light, { instance: "", target: [1, 0], kind: "cell_light" });
  assert.equal("light" in plain, false, "light is absent when omitted");
  sim.free();
  console.log("PASS: getConsoles button light");
}

// getConsoles: light の shape（省略と null は circle に正規化し、常にキーがある）
{
  const light = { type: "light", pos: [0, 0], size: [1, 1], target: [1, 0] };
  const sim = new WasmSimulator({
    wires: [{ s: [0, 0], d: [1, 0], k: "p" }],
    components: [{ type: "cell_light", target: [1, 0] }],
    consoles: [
      { name: "c", viewport: [4, 4], components: [light, { ...light, shape: null }, { ...light, shape: "rect" }] },
    ],
  });
  const shapes = sim.getConsoles()[0].components.map((c) => c.shape);
  assert.deepEqual(shapes, ["circle", "circle", "rect"]);
  sim.free();
  console.log("PASS: getConsoles light shape");
}

console.log("All WASM tests passed.");
