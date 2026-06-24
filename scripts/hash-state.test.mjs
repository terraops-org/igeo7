import assert from "assert";
import { readHash, writeHash } from "../demo3/hash-state.js";

// Stub window AFTER importing (module reads window only at call time)
global.window = {
  location: { hash: "" },
  history: { replaceState(_s, _t, url) { global.window.location.hash = url.replace(/^[^#]*/, ""); } },
};

// --- readHash ---

// null cases
global.window.location.hash = "";
assert.strictEqual(readHash(), null, "empty hash -> null");

global.window.location.hash = "#";
assert.strictEqual(readHash(), null, "bare # -> null");

global.window.location.hash = "#z7:";
assert.strictEqual(readHash(), null, "z7 prefix with empty payload -> null");

global.window.location.hash = "#somethingelse";
assert.strictEqual(readHash(), null, "unknown prefix -> null");

// {id} format: z7 text id (e.g. 0064156)
global.window.location.hash = "#z7:0064156";
assert.deepStrictEqual(readHash(), { id: "0064156" }, "text id");

// {id} format: short base id
global.window.location.hash = "#z7:00";
assert.deepStrictEqual(readHash(), { id: "00" }, "base id");

// {hex} format: full 64-bit hex with 0x prefix
global.window.location.hash = "#z7:0x0D0DDFFFFFFFFFFF";
assert.deepStrictEqual(readHash(), { hex: "0x0D0DDFFFFFFFFFFF" }, "0x hex");

// {hex} format: 16-char bare hex (no 0x prefix)
global.window.location.hash = "#z7:0D0DDFFFFFFFFFFF";
assert.deepStrictEqual(readHash(), { hex: "0D0DDFFFFFFFFFFF" }, "bare 16-char hex");

// {lat,lon,res} format: @lat,lon,res
global.window.location.hash = "#z7:@38.7223,-9.1393,5";
const geo = readHash();
assert.ok(geo !== null, "geo format is non-null");
assert.ok(Math.abs(geo.lat - 38.7223) < 1e-6, "geo lat");
assert.ok(Math.abs(geo.lon - (-9.1393)) < 1e-6, "geo lon");
assert.strictEqual(geo.res, 5, "geo res");

// invalid geo (bad numbers)
global.window.location.hash = "#z7:@abc,def,5";
assert.strictEqual(readHash(), null, "invalid geo -> null");

// --- writeHash + round-trip ---
writeHash("0064156");
assert.strictEqual(global.window.location.hash, "#z7:0064156", "writeHash sets hash");

// round-trip: writeHash then readHash
writeHash("00");
assert.deepStrictEqual(readHash(), { id: "00" }, "round-trip base id");

writeHash("0064156");
assert.deepStrictEqual(readHash(), { id: "0064156" }, "round-trip text id");

console.log("hash-state OK");
