import assert from "assert";
import { readHash, writeHash } from "../demo3/hash-state.js";
// jsdom-free: stub a minimal location for the module (read at call time).
global.window = { location: { hash: "" }, history: { replaceState: () => {} } };

global.window.location.hash = "#z7:0064156";
assert.deepStrictEqual(readHash(), { id: "0064156" });
global.window.location.hash = "#z7:0x0D0DDFFFFFFFFFFF";
assert.deepStrictEqual(readHash(), { hex: "0x0D0DDFFFFFFFFFFF" });
global.window.location.hash = "#38.7223,-9.1393,5";
assert.deepStrictEqual(readHash(), { lat: 38.7223, lon: -9.1393, res: 5 });
global.window.location.hash = "#0064156";
assert.deepStrictEqual(readHash(), { id: "0064156" });
global.window.location.hash = "";
assert.strictEqual(readHash(), null);
console.log("hash-state OK");
