import assert from "assert";
import { getBitLayout } from "../demo3/bit-layout.js";

// Default index: base 0, all 20 digits unused -> res 0.
const def = getBitLayout("0x0FFFFFFFFFFFFFFF");
assert.strictEqual(def.base, 0);
assert.strictEqual(def.level, 0);
assert.strictEqual(def.segments.length, 21); // 1 base + 20 direction slots
assert.strictEqual(def.segments[0].type, "base");
assert.ok(def.segments.slice(1).every((s) => s.type === "padding"));

// Lisbon anchor 0064156 -> base 0, dirs [6,4,1,5,6], level 5.
const lis = getBitLayout("0x0D0DDFFFFFFFFFFF");
assert.strictEqual(lis.base, 0);
assert.strictEqual(lis.level, 5);
const dirs = lis.segments.slice(1, 6).map((s) => s.value);
assert.deepStrictEqual(dirs, [6, 4, 1, 5, 6]);
assert.strictEqual(lis.segments[1].label, "d1");
assert.strictEqual(lis.segments[1].bits, "110"); // 6 in 3 bits
assert.strictEqual(lis.segments[0].bits, "0000"); // base 0 in 4 bits
assert.ok(lis.segments.slice(6).every((s) => s.type === "padding"));

console.log("bit-layout OK");
