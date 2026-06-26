// The single seam to the IGEO7/Z7 WASM engine. Swapping engines = editing this file only.
import init, * as wasm from "../igeo7-z7-wasm/pkg/igeo7_z7_wasm.js";

let ready = false;
export async function initDggs() {
  if (!ready) {
    await init();
    ready = true;
  }
}

// wasm.vertices(id) -> Float64Array [lat,lon,...]; return a closed [lon,lat] ring.
// antimeridianShift: MapLibre (flat) wants negative lons shifted +360 when a cell
// spans the seam; Cesium (geodesic) wants raw [-180,180] — pass false. null if degenerate.
function cellRing(id, antimeridianShift) {
  const v = wasm.vertices(id);
  const n = v.length / 2;
  const pts = [];
  for (let i = 0; i < n; i++) {
    const lat = v[2 * i];
    const lon = v[2 * i + 1];
    // Drop degenerate (0,0) placeholder vertices the engine emits for a few cells
    // (a real cell vertex never lands exactly on Null Island). See KNOWN-ISSUES.
    if ((lat === 0 && lon === 0) || !Number.isFinite(lat) || !Number.isFinite(lon)) continue;
    pts.push([lon, lat]);
  }
  if (pts.length < 3) return null;
  if (antimeridianShift) {
    const lons = pts.map((p) => p[0]);
    if (Math.max(...lons) - Math.min(...lons) > 180) {
      for (const p of pts) if (p[0] < 0) p[0] += 360; // keep ring contiguous across ±180
    }
  }
  pts.push([pts[0][0], pts[0][1]]); // close ring
  return pts;
}

export function cellsGeoJSONFromIds(ids, { antimeridianShift = true } = {}) {
  const features = [];
  for (const id of ids) {
    const ring = cellRing(id, antimeridianShift);
    if (ring) {
      features.push({
        type: "Feature",
        id,
        properties: { id },
        geometry: { type: "Polygon", coordinates: [ring] },
      });
    }
  }
  return { type: "FeatureCollection", features };
}

export function cellsGeoJSON(minLat, minLon, maxLat, maxLon, res) {
  return cellsGeoJSONFromIds(wasm.cellsInBbox(minLat, minLon, maxLat, maxLon, res));
}

// Global cover: every cell on the globe at `res` (res 0 = 12 pentagons).
export function globalCellIds(res) {
  return wasm.cellsAtRes(res);
}

// Raw id list for a bbox (parallel to globalCellIds) — lets a renderer build its own geometry.
export function bboxCellIds(minLat, minLon, maxLat, maxLon, res) {
  return wasm.cellsInBbox(minLat, minLon, maxLat, maxLon, res);
}

export function neighborsOf(id) {
  return wasm.neighbors(id);
}

// The 7 children (6 for pentagons) of this cell, one resolution finer.
export function childrenOf(id) {
  return wasm.children(id);
}

// The parent cell one resolution coarser, or null at resolution 0.
export function parentOf(id) {
  return wasm.parent(id) ?? null;
}

export function isPentagon(id) {
  return wasm.isPentagon(id);
}

// [lat, lon] of the cell centroid.
export function centroidOf(id) {
  const c = wasm.centroid(id);
  return [c[0], c[1]];
}

// lat/lon (degrees) + resolution -> Z7 text id of the containing cell.
export function zoneFromGeo(lat, lon, res) {
  return wasm.zoneFromGeo(lat, lon, res);
}

export function cellInfo(id) {
  return { id, resolution: wasm.resolution(id), pentagon: wasm.isPentagon(id) };
}

export function hexId(id) {
  return wasm.hexId(id);
}
export function zoneFromText(text) {
  return wasm.zoneFromText(text);
}
export function zoneFromHex(hex) {
  return wasm.zoneFromHex(hex);
}
export function areaOf(id) {
  return wasm.area(id);
}
