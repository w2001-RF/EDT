// Hard-constraint validator compiled from Rust (crates/edt-validator-wasm):
// the browser checks a move with exactly the same code as the server.
import init, { validate as wasmValidate, validator_version } from "../pkg/edt_validator_wasm.js";

let ready: Promise<unknown> | null = null;

/** Loads the WebAssembly module once. Call before `validate`. */
export async function loadValidator(): Promise<string> {
  ready ??= init();
  await ready;
  return validator_version();
}

/**
 * Returns the hard-constraint violations of `timetable` (empty = valid).
 * Arguments are the objects returned by the API (`Instance`, `Timetable`).
 */
export function validate<V = unknown>(instance: unknown, timetable: unknown): V[] {
  return JSON.parse(wasmValidate(JSON.stringify(instance), JSON.stringify(timetable))) as V[];
}
