import { initDggs, globalCellIds, bboxCellIds, cellsGeoJSONFromIds, neighborsOf, cellInfo } from "../demo/dggs.js";

const RES_MAX = 9;
const CELL_CAP = 4000;

// Camera height (m above ellipsoid) -> resolution. ~1.6e7 m ≈ whole globe.
// Logarithmic; tune the 1.2 factor live in the browser.
function resForHeight(h) {
  const r = Math.round(Math.log2(1.6e7 / Math.max(h, 1)) * 1.2);
  return Math.max(0, Math.min(RES_MAX, r));
}

const CELL_FILL = Cesium.Color.fromCssColorString("#3b82f6").withAlpha(0.35);
const CELL_LINE = Cesium.Color.fromCssColorString("#60a5fa");
const HL_FILL = Cesium.Color.fromCssColorString("#f97316").withAlpha(0.55);
const HL_LINE = Cesium.Color.fromCssColorString("#fdba74");

// Float the grid a touch above the ellipsoid (no terrain in this demo) so polygons
// win the depth test against the globe surface instead of z-fighting and vanishing.
// perPositionHeight:false keeps them tessellated along the curve at constant height.
const CELL_HEIGHT = 3000;
const HL_HEIGHT = 6000;

// Big low-res cells have ~180°-long edges that Cesium can't triangulate as a bare
// 5/6-gon. Interpolate points along each edge so the polygon fills and follows the
// curve. Steps scale down with resolution (small cells need few; the cell cap keeps
// the total bounded).
function stepsForRes(res) {
  return res <= 1 ? 24 : res <= 3 ? 8 : 3;
}

// ring: closed [[lon,lat],...] -> flat [lon,lat,...] (open) with each edge densified.
function densifyFlat(ring, steps) {
  const flat = [];
  for (let i = 0; i < ring.length - 1; i++) {
    const a = ring[i];
    const b = ring[i + 1];
    for (let s = 0; s < steps; s++) {
      const t = s / steps;
      flat.push(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
    }
  }
  return flat;
}

await initDggs();

const viewer = new Cesium.Viewer("cesium", {
  baseLayer: Cesium.ImageryLayer.fromProviderAsync(
    Cesium.TileMapServiceImageryProvider.fromUrl(Cesium.buildModuleUrl("Assets/Textures/NaturalEarthII")),
  ),
  baseLayerPicker: false,
  geocoder: false,
  timeline: false,
  animation: false,
  infoBox: false,
  sceneModePicker: false,
  navigationHelpButton: false,
  homeButton: false,
  fullscreenButton: false,
});

window.viewer = viewer; // debug handle

// Direct polygon entities (a CustomDataSource) render reliably on both real GPUs and
// software WebGL — unlike GeoJsonDataSource polygons on this path, which didn't draw.
const cellsDS = new Cesium.CustomDataSource("cells");
const hlDS = new Cesium.CustomDataSource("hl");
viewer.dataSources.add(cellsDS);
viewer.dataSources.add(hlDS);

// Replace the contents of `target` with one densified polygon entity per cell id.
function buildCells(target, ids, steps, fill, line, height) {
  target.entities.removeAll();
  const fc = cellsGeoJSONFromIds(ids, { antimeridianShift: false });
  for (const f of fc.features) {
    const flat = densifyFlat(f.geometry.coordinates[0], steps);
    target.entities.add({
      properties: { id: f.id },
      polygon: {
        hierarchy: Cesium.Cartesian3.fromDegreesArray(flat),
        material: fill,
        height,
        perPositionHeight: false,
        outline: true,
        outlineColor: line,
      },
    });
  }
}

function doRender() {
  const readout = document.getElementById("readout");
  const h = viewer.camera.positionCartographic.height;
  let res = resForHeight(h);
  const rect = viewer.camera.computeViewRectangle();
  const global = !rect || rect.width > Math.PI || rect.west > rect.east;

  try {
    let ids;
    if (global) {
      ids = globalCellIds(res);
      while (ids.length > CELL_CAP && res > 0) ids = globalCellIds(--res);
      readout.textContent = `global · res ${res} · ${ids.length} cells · ${Math.round(h / 1000)} km`;
    } else {
      const d = Cesium.Math.toDegrees;
      const minLat = Math.max(-85, d(rect.south));
      const maxLat = Math.min(85, d(rect.north));
      res = Math.max(1, res);
      ids = bboxCellIds(minLat, d(rect.west), maxLat, d(rect.east), res);
      while (ids.length > CELL_CAP && res > 1) ids = bboxCellIds(minLat, d(rect.west), maxLat, d(rect.east), --res);
      readout.textContent = `view · res ${res} · ${ids.length} cells · ${Math.round(h / 1000)} km`;
    }
    buildCells(cellsDS, ids, stepsForRes(res), CELL_FILL, CELL_LINE, CELL_HEIGHT);
    hlDS.entities.removeAll();
  } catch (e) {
    cellsDS.entities.removeAll();
    readout.textContent = "no cells here (" + e.message + ")";
  }
}

let timer = null;
function scheduleRender() {
  clearTimeout(timer);
  timer = setTimeout(doRender, 150);
}

viewer.camera.moveEnd.addEventListener(scheduleRender);
doRender(); // initial (whole globe -> res 0 pentagons)

// Click-inspect: pick a cell entity, show its info, highlight its neighbours.
viewer.screenSpaceEventHandler.setInputAction((movement) => {
  const picked = viewer.scene.pick(movement.position);
  const info = document.getElementById("info");
  if (Cesium.defined(picked) && picked.id && picked.id.properties && picked.id.properties.id) {
    const id = picked.id.properties.id.getValue();
    const meta = cellInfo(id);
    const nb = neighborsOf(id);
    info.style.display = "block";
    info.innerHTML = `<b>Z7 ${id}</b><br>res ${meta.resolution}${meta.pentagon ? " · pentagon" : ""}<br>${nb.length} neighbours`;
    buildCells(hlDS, nb, stepsForRes(meta.resolution), HL_FILL, HL_LINE, HL_HEIGHT);
  } else {
    info.style.display = "none";
    hlDS.entities.removeAll();
  }
}, Cesium.ScreenSpaceEventType.LEFT_CLICK);
