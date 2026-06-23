import { initDggs, globalCellIds, bboxCellIds, cellsGeoJSONFromIds, neighborsOf, cellInfo, isPentagon } from "../demo/dggs.js";

const RES_MAX = 9;
const CELL_CAP = 4000;

// Camera height (m above ellipsoid) -> resolution. ~1.6e7 m ≈ whole globe.
// Logarithmic; tune the 1.2 factor live in the browser.
function resForHeight(h) {
  const r = Math.round(Math.log2(1.6e7 / Math.max(h, 1)) * 1.2);
  return Math.max(0, Math.min(RES_MAX, r));
}

// Pentagons (the 12 special ISEA cells) stand out: orange, thick edge.
// Hexagons: cool blue, thin edge. Highlighted neighbours: yellow.
const PENT = { fill: Cesium.Color.fromCssColorString("#f97316").withAlpha(0.35), line: Cesium.Color.fromCssColorString("#fb923c"), width: 4 };
const HEX = { fill: Cesium.Color.fromCssColorString("#3b82f6").withAlpha(0.12), line: Cesium.Color.fromCssColorString("#93c5fd"), width: 1.5 };
const HL = { fill: Cesium.Color.fromCssColorString("#facc15").withAlpha(0.45), line: Cesium.Color.fromCssColorString("#fde047"), width: 4 };

// Float the grid above the ellipsoid (no terrain) so it wins the depth test instead
// of z-fighting and vanishing. perPositionHeight:false keeps polygons on the curve.
const CELL_HEIGHT = 3000;
const HL_HEIGHT = 6000;

function stepsForRes(res) {
  return res <= 1 ? 24 : res <= 3 ? 8 : 3;
}

// Densify a closed [lon,lat] ring along GEODESICS (great circles) -> open flat
// [lon,lat,...]. Geodesic (not lon/lat-linear) edges arc correctly over the poles
// (filling the polar cap) and take the short way across the antimeridian.
const toDeg = Cesium.Math.toDegrees;
function densifyGeodesic(ring, steps) {
  const flat = [];
  for (let i = 0; i < ring.length - 1; i++) {
    const ga = Cesium.Cartographic.fromDegrees(ring[i][0], ring[i][1]);
    const gb = Cesium.Cartographic.fromDegrees(ring[i + 1][0], ring[i + 1][1]);
    const geo = new Cesium.EllipsoidGeodesic(ga, gb);
    for (let s = 0; s < steps; s++) {
      const c = geo.interpolateUsingFraction(s / steps);
      flat.push(toDeg(c.longitude), toDeg(c.latitude));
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

// Direct polygon+polyline entities (CustomDataSource) render reliably on real GPUs and
// software WebGL — unlike GeoJsonDataSource polygons on this path.
const cellsDS = new Cesium.CustomDataSource("cells");
const hlDS = new Cesium.CustomDataSource("hl");
viewer.dataSources.add(cellsDS);
viewer.dataSources.add(hlDS);

// Replace `target` with a fill polygon + a thick boundary polyline per cell id.
function buildCells(target, ids, steps, height, styleFor) {
  target.entities.removeAll();
  const fc = cellsGeoJSONFromIds(ids, { antimeridianShift: false });
  for (const f of fc.features) {
    const st = styleFor(f.id);
    const flat = densifyGeodesic(f.geometry.coordinates[0], steps);
    target.entities.add({
      properties: { id: f.id },
      polygon: {
        hierarchy: Cesium.Cartesian3.fromDegreesArray(flat),
        material: st.fill,
        height,
        perPositionHeight: false,
        arcType: Cesium.ArcType.GEODESIC,
      },
    });
    const loop = [];
    for (let i = 0; i < flat.length; i += 2) loop.push(flat[i], flat[i + 1], height);
    loop.push(flat[0], flat[1], height); // close the ring
    target.entities.add({
      properties: { id: f.id },
      polyline: {
        positions: Cesium.Cartesian3.fromDegreesArrayHeights(loop),
        width: st.width,
        material: st.line,
        arcType: Cesium.ArcType.GEODESIC,
      },
    });
  }
}

const cellStyle = (id) => (isPentagon(id) ? PENT : HEX);
const hlStyle = () => HL;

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
    buildCells(cellsDS, ids, stepsForRes(res), CELL_HEIGHT, cellStyle);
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

// Click-inspect: pick a cell, show its info, highlight its neighbours.
viewer.screenSpaceEventHandler.setInputAction((movement) => {
  const picked = viewer.scene.pick(movement.position);
  const info = document.getElementById("info");
  if (Cesium.defined(picked) && picked.id && picked.id.properties && picked.id.properties.id) {
    const id = picked.id.properties.id.getValue();
    const meta = cellInfo(id);
    const nb = neighborsOf(id);
    info.style.display = "block";
    info.innerHTML = `<b>Z7 ${id}</b><br>res ${meta.resolution}${meta.pentagon ? " · pentagon" : ""}<br>${nb.length} neighbours`;
    buildCells(hlDS, nb, stepsForRes(meta.resolution), HL_HEIGHT, hlStyle);
  } else {
    info.style.display = "none";
    hlDS.entities.removeAll();
  }
}, Cesium.ScreenSpaceEventType.LEFT_CLICK);
