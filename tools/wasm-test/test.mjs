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
    wires: [{ src: [0, 0], dst: [1, 0], kind: "positive" }],
  });

  const result = simulate(circuit, 3n);
  const parsed = JSON.parse(result);

  assert.ok(Array.isArray(parsed.ticks), "ticks is array");
  assert.equal(parsed.ticks.length, 3, "3 ticks");
  console.log("PASS: simulate (BigInt)");
}

// simulate_n は削除された（tick を表す値は bigint に統一）
{
  assert.equal(bg.simulate_n, undefined, "simulate_n should not be exported");
  console.log("PASS: simulate_n is not exported");
}

// WasmSimulator の tick は bigint
{
  const circuit = JSON.stringify({
    wires: [{ src: [0, 0], dst: [1, 0], kind: "positive" }],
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
  // assert.fail を try/catch で囲むと AssertionError も握りつぶされ、例外が出なくても
  // 成功していたため、assert.throws で検証する。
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
    wires: [{ src: [0, 0], dst: [1, 0], kind: "unknown" }],
  });

  assert.throws(
    () => simulate(circuit, 1n),
    (e) => {
      assert.equal(e.code, "invalid-wire-kind");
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
    subs: {
      bad: {
        wires: [{ src: [0, 0], dst: [0, 0], kind: "positive" }],
        sub_input: [],
        sub_output: [],
      },
    },
  });

  try {
    simulate(circuit, 1n);
    assert.fail("should throw on self-loop in sub-circuit");
  } catch (e) {
    if (e instanceof assert.AssertionError) throw e;
    assert.equal(e.code, "self-loop");
    assert.deepEqual(e.sub_circuit_path, ["bad"]);
    assert.deepEqual(e.pos, [0, 0]);
  }

  console.log("PASS: sub-circuit error info");
}

// WasmSimulator.fromJson: 構造化されたエラー
{
  try {
    WasmSimulator.fromJson(JSON.stringify({ wires: [{ src: [0, 0], dst: [1, 0], kind: "foo" }] }));
    assert.fail("should throw on invalid wire kind");
  } catch (e) {
    if (e instanceof assert.AssertionError) throw e;
    assert.ok(e instanceof Error, "thrown value is an Error");
    assert.equal(typeof e.stack, "string");
    assert.equal(e.code, "invalid-wire-kind");
  }

  console.log("PASS: fromJson error info");
}

// WasmSimulator.setCell: 存在しないセル
{
  const sim = WasmSimulator.fromJson(
    JSON.stringify({ wires: [{ src: [0, 0], dst: [1, 0], kind: "positive" }] }),
  );
  try {
    sim.setCell(99, 99, true);
    assert.fail("should throw on unknown cell");
  } catch (e) {
    if (e instanceof assert.AssertionError) throw e;
    assert.equal(e.code, "unknown-cell");
    assert.deepEqual(e.pos, [99, 99]);
  }

  console.log("PASS: setCell error info");
}

console.log("All WASM tests passed.");
