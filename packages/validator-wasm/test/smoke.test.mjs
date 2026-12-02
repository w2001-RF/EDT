// Loads the built WebAssembly module in Node and checks one violation.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import init, { validate, validator_version } from "../pkg/edt_validator_wasm.js";

test("validator runs in WebAssembly", async () => {
  await init({ module_or_path: await readFile(new URL("../pkg/edt_validator_wasm_bg.wasm", import.meta.url)) });
  assert.match(validator_version(), /^\d+\.\d+\.\d+$/);
  const instance = {
    teachers: [], rooms: [], classes: [], subjects: [], constraints: [],
    lessons: [{ id: 1, class: 1, subject: 1, teacher: 1, duration: 1 }],
  };
  assert.deepEqual(JSON.parse(validate(JSON.stringify(instance), '{"placements":[]}')), [
    { type: "NotPlaced", lesson: 1 },
  ]);
});
