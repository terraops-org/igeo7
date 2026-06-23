// Validate the Cesium-facing (unshifted) ring geometry for the global base cells.
const w = require("../igeo7-z7-wasm/pkg-node/igeo7_z7_wasm.js");

function ring(id) {
  const v = w.vertices(id);
  const n = v.length / 2;
  const pts = [];
  for (let i = 0; i < n; i++) pts.push([v[2 * i + 1], v[2 * i]]); // [lon,lat]
  pts.push([pts[0][0], pts[0][1]]);
  return pts;
}

let checked = 0;
for (const id of [...w.cellsAtRes(0), ...w.cellsAtRes(1)]) {
  const r = ring(id);
  if (r.length < 4) throw new Error(`${id}: degenerate ring`);
  for (const [lo, la] of r) {
    if (!Number.isFinite(lo) || !Number.isFinite(la)) throw new Error(`${id}: non-finite`);
    if (lo < -180.0001 || lo > 180.0001) throw new Error(`${id}: lon ${lo} out of [-180,180]`);
    if (la < -90.0001 || la > 90.0001) throw new Error(`${id}: lat ${la} out of [-90,90]`);
  }
  checked++;
}
console.log(`RINGS OK — ${checked} base/res-1 rings well-formed, lon in [-180,180]`);
