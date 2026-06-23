import { initDggs, globalCellIds, bboxCellIds, cellsGeoJSONFromIds, neighborsOf, cellInfo } from "../demo/dggs.js";

const RES_MAX = 9;
const CELL_CAP = 4000;

// Camera height (m above ellipsoid) -> resolution. ~1.6e7 m ≈ whole globe.
// Logarithmic; tune the 1.2 factor live in the browser.
function resForHeight(h) {
  const r = Math.round(Math.log2(1.6e7 / Math.max(h, 1)) * 1.2);
  return Math.max(0, Math.min(RES_MAX, r));
}

const CELL_FILL = Cesium.Color.fromCssColorString("#3b82f6").withAlpha(0.12);
const CELL_LINE = Cesium.Color.fromCssColorString("#3b82f6");
const HL_FILL = Cesium.Color.fromCssColorString("#f97316").withAlpha(0.5);
const HL_LINE = Cesium.Color.fromCssColorString("#f97316");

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

let cellsDS = null;
let hlDS = null;

async function setCells(fc) {
  const ds = await Cesium.GeoJsonDataSource.load(fc, {
    fill: CELL_FILL,
    stroke: CELL_LINE,
    strokeWidth: 1,
    clampToGround: false,
  });
  if (cellsDS) viewer.dataSources.remove(cellsDS, true);
  cellsDS = ds;
  viewer.dataSources.add(ds);
}

function clearHighlight() {
  if (hlDS) {
    viewer.dataSources.remove(hlDS, true);
    hlDS = null;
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
    setCells(cellsGeoJSONFromIds(ids, { antimeridianShift: false }));
    clearHighlight();
  } catch (e) {
    if (cellsDS) {
      viewer.dataSources.remove(cellsDS, true);
      cellsDS = null;
    }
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

// Click-inspect.
viewer.screenSpaceEventHandler.setInputAction((movement) => {
  const picked = viewer.scene.pick(movement.position);
  const info = document.getElementById("info");
  if (Cesium.defined(picked) && picked.id && picked.id.properties && picked.id.properties.id) {
    const id = picked.id.properties.id.getValue();
    const meta = cellInfo(id);
    const nb = neighborsOf(id);
    info.style.display = "block";
    info.innerHTML = `<b>Z7 ${id}</b><br>res ${meta.resolution}${meta.pentagon ? " · pentagon" : ""}<br>${nb.length} neighbours`;
    Cesium.GeoJsonDataSource.load(cellsGeoJSONFromIds(nb, { antimeridianShift: false }), {
      fill: HL_FILL,
      stroke: HL_LINE,
      strokeWidth: 2,
      clampToGround: false,
    }).then((ds) => {
      clearHighlight();
      hlDS = ds;
      viewer.dataSources.add(ds);
    });
  } else {
    info.style.display = "none";
    clearHighlight();
  }
}, Cesium.ScreenSpaceEventType.LEFT_CLICK);
