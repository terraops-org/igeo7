// Smoke-gate the wasm bindings against the IGEO7 anchor.
const w = require("../igeo7-z7-wasm/pkg-node/igeo7_z7_wasm.js");

const id = w.zoneFromGeo(38.7223, -9.1393, 5);
console.log("zoneFromGeo(Lisbon, res5) =", id);
if (id !== "0064156") throw new Error(`anchor mismatch: got ${id}, want 0064156`);

const v = w.vertices(id);
console.log("vertices length =", v.length, "(expect 12)");
if (v.length !== 12) throw new Error(`expected 12 vertex numbers, got ${v.length}`);
if (![...v].every(Number.isFinite)) throw new Error("non-finite vertex coordinate");

const nb = w.neighbors(id);
console.log("neighbors =", nb.length, nb);
if (nb.length !== 6) throw new Error(`expected 6 neighbours, got ${nb.length}`);

const cells = w.cellsInBbox(38.5, -9.6, 39.0, -9.0, 7);
console.log("cellsInBbox(Lisbon box, res7) =", cells.length, "cells");
if (cells.length === 0) throw new Error("cellsInBbox returned no cells");

const base = w.cellsAtRes(0);
console.log("cellsAtRes(0) =", base.length, "cells; all pentagons:", base.every((id) => w.isPentagon(id)));
if (base.length !== 12) throw new Error(`expected 12 base cells, got ${base.length}`);
if (!base.every((id) => w.isPentagon(id))) throw new Error("res-0 base cells should all be pentagons");
const r1 = w.cellsAtRes(1);
console.log("cellsAtRes(1) =", r1.length, "cells (expect 72)");
if (r1.length !== 72) throw new Error(`expected 72 res-1 cells, got ${r1.length}`);

const lis = w.zoneFromGeo(38.7223, -9.1393, 5);
console.log("zoneFromGeo round-trip:", lis);
if (lis !== id) throw new Error(`zoneFromGeo res5 Lisbon should equal anchor, got ${lis}`);

const hex = w.hexId(id);
console.log("hexId(anchor) =", hex);
if (hex !== "0x0D0DDFFFFFFFFFFF") throw new Error(`hexId mismatch: got ${hex}`);
if (w.zoneFromHex(hex) !== id) throw new Error("zoneFromHex(hexId) should round-trip to anchor");
if (w.zoneFromText("0064156") !== id) throw new Error("zoneFromText should normalise to anchor");
const a = w.area(id);
console.log("area(anchor) m² =", a);
if (Math.abs(a - 2529055353.92) > 1.0) throw new Error(`area mismatch: got ${a}`);

console.log("SMOKE OK");
