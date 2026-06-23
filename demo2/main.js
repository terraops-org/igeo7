import {
  initDggs,
  globalCellIds,
  bboxCellIds,
  cellsGeoJSONFromIds,
  neighborsOf,
  cellInfo,
  isPentagon,
  centroidOf,
} from "../demo/dggs.js";

const RES_MAX = 9;
const CELL_CAP = 4000;

// Camera height (m above ellipsoid) -> resolution. ~1.6e7 m ≈ whole globe.
function resForHeight(h) {
  const r = Math.round(Math.log2(1.6e7 / Math.max(h, 1)) * 1.2);
  return Math.max(0, Math.min(RES_MAX, r));
}

// Pentagons (the 12 special ISEA cells): orange, thick edge. Hexagons: blue, thin.
// Highlighted neighbours: yellow.
const PENT = { fill: Cesium.Color.fromCssColorString("#f97316").withAlpha(0.4), line: Cesium.Color.fromCssColorString("#fb923c"), width: 4 };
const HEX = { fill: Cesium.Color.fromCssColorString("#3b82f6").withAlpha(0.14), line: Cesium.Color.fromCssColorString("#93c5fd"), width: 1.5 };
const HL = { fill: Cesium.Color.fromCssColorString("#facc15").withAlpha(0.5), line: Cesium.Color.fromCssColorString("#fde047"), width: 4 };

const CELL_HEIGHT = 3000;
const HL_HEIGHT = 6000;

function stepsForRes(res) {
  return res <= 1 ? 24 : res <= 3 ? 8 : 3;
}

// Densify a closed [lon,lat] ring along GEODESICS -> open flat [lon,lat,...]. Geodesic
// edges arc over the poles and take the short way across the antimeridian.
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

// Higher-res star backdrop (Solar System Scope 8k Milky Way, CC-BY 4.0) — 6 cube faces.
viewer.scene.skyBox = new Cesium.SkyBox({
  sources: {
    positiveX: "/assets/skybox/px.jpg",
    negativeX: "/assets/skybox/nx.jpg",
    positiveY: "/assets/skybox/py.jpg",
    negativeY: "/assets/skybox/ny.jpg",
    positiveZ: "/assets/skybox/pz.jpg",
    negativeZ: "/assets/skybox/nz.jpg",
  },
});

// Edges live as polylines in CustomDataSources; fills are a triangle-fan Primitive.
const cellsDS = new Cesium.CustomDataSource("cellEdges");
const hlDS = new Cesium.CustomDataSource("hlEdges");
viewer.dataSources.add(cellsDS);
viewer.dataSources.add(hlDS);
let cellsPrim = null;
let hlPrim = null;

// A triangle fan from the cell centroid to its densified boundary, built in 3D
// Cartesian space so there is NO lon/lat pole singularity — fills polar cells cleanly.
function fanInstance(id, flat, height, color) {
  const n = flat.length / 2;
  const c = centroidOf(id); // [lat, lon]
  const pos = [];
  const cc = Cesium.Cartesian3.fromDegrees(c[1], c[0], height);
  pos.push(cc.x, cc.y, cc.z);
  for (let i = 0; i < n; i++) {
    const p = Cesium.Cartesian3.fromDegrees(flat[2 * i], flat[2 * i + 1], height);
    pos.push(p.x, p.y, p.z);
  }
  // Wind every triangle outward (away from the globe centre) so none are back-face
  // culled — the cell ring direction varies, which otherwise drops e.g. the N pole.
  const c0 = new Cesium.Cartesian3(pos[0], pos[1], pos[2]);
  const p1 = new Cesium.Cartesian3(pos[3], pos[4], pos[5]);
  const p2 = new Cesium.Cartesian3(pos[6], pos[7], pos[8]);
  const e1 = Cesium.Cartesian3.subtract(p1, c0, new Cesium.Cartesian3());
  const e2 = Cesium.Cartesian3.subtract(p2, c0, new Cesium.Cartesian3());
  const nrm = Cesium.Cartesian3.cross(e1, e2, new Cesium.Cartesian3());
  const outward = Cesium.Cartesian3.dot(nrm, c0) > 0;
  const indices = [];
  for (let i = 0; i < n; i++) {
    const a = 1 + i;
    const b = 1 + ((i + 1) % n);
    if (outward) indices.push(0, a, b);
    else indices.push(0, b, a);
  }
  const geometry = new Cesium.Geometry({
    attributes: {
      position: new Cesium.GeometryAttribute({
        componentDatatype: Cesium.ComponentDatatype.DOUBLE,
        componentsPerAttribute: 3,
        values: new Float64Array(pos),
      }),
    },
    indices: new Uint16Array(indices),
    primitiveType: Cesium.PrimitiveType.TRIANGLES,
    boundingSphere: Cesium.BoundingSphere.fromVertices(pos),
  });
  return new Cesium.GeometryInstance({
    geometry,
    attributes: { color: Cesium.ColorGeometryInstanceAttribute.fromColor(color) },
    id,
  });
}

// Rebuild a layer: fan-fill Primitive + boundary polylines for the given cells.
function setLayer(which, ids, steps, height, styleFor) {
  const ds = which === "hl" ? hlDS : cellsDS;
  ds.entities.removeAll();
  const fc = cellsGeoJSONFromIds(ids, { antimeridianShift: false });
  const instances = [];
  for (const f of fc.features) {
    const st = styleFor(f.id);
    const flat = densifyGeodesic(f.geometry.coordinates[0], steps);
    instances.push(fanInstance(f.id, flat, height, st.fill));
    const loop = [];
    for (let i = 0; i < flat.length; i += 2) loop.push(flat[i], flat[i + 1], height);
    loop.push(flat[0], flat[1], height); // close
    ds.entities.add({
      properties: { id: f.id },
      polyline: {
        positions: Cesium.Cartesian3.fromDegreesArrayHeights(loop),
        width: st.width,
        material: st.line,
        arcType: Cesium.ArcType.GEODESIC,
      },
    });
  }
  const prev = which === "hl" ? hlPrim : cellsPrim;
  if (prev) viewer.scene.primitives.remove(prev);
  let next = null;
  if (instances.length) {
    next = viewer.scene.primitives.add(
      new Cesium.Primitive({
        geometryInstances: instances,
        appearance: new Cesium.PerInstanceColorAppearance({ flat: true, translucent: true }),
        asynchronous: false,
      }),
    );
  }
  if (which === "hl") hlPrim = next;
  else cellsPrim = next;
}

function clearHighlight() {
  hlDS.entities.removeAll();
  if (hlPrim) {
    viewer.scene.primitives.remove(hlPrim);
    hlPrim = null;
  }
}

const cellStyle = (id) => (isPentagon(id) ? PENT : HEX);
const hlStyle = () => HL;

function showReadout(mode, res, cells, km) {
  const f = (k, v, cls = "") => `<span class="telem"><span class="telem-k">${k}</span><span class="telem-v ${cls}">${v}</span></span>`;
  document.getElementById("readout").innerHTML =
    `<span class="live"></span>` + f("mode", mode, "mode") + f("res", res) + f("cells", cells) + f("alt", km + " km");
}

function doRender() {
  const h = viewer.camera.positionCartographic.height;
  let res = resForHeight(h);
  const rect = viewer.camera.computeViewRectangle();
  const global = !rect || rect.width > Math.PI || rect.west > rect.east;

  try {
    let ids;
    if (global) {
      ids = globalCellIds(res);
      while (ids.length > CELL_CAP && res > 0) ids = globalCellIds(--res);
      showReadout("global", res, ids.length, Math.round(h / 1000));
    } else {
      const d = Cesium.Math.toDegrees;
      const minLat = Math.max(-85, d(rect.south));
      const maxLat = Math.min(85, d(rect.north));
      res = Math.max(1, res);
      ids = bboxCellIds(minLat, d(rect.west), maxLat, d(rect.east), res);
      while (ids.length > CELL_CAP && res > 1) ids = bboxCellIds(minLat, d(rect.west), maxLat, d(rect.east), --res);
      showReadout("view", res, ids.length, Math.round(h / 1000));
    }
    setLayer("cells", ids, stepsForRes(res), CELL_HEIGHT, cellStyle);
    clearHighlight();
  } catch (e) {
    setLayer("cells", [], 1, CELL_HEIGHT, cellStyle);
    document.getElementById("readout").innerHTML =
      `<span class="live"></span><span class="telem"><span class="telem-k">status</span><span class="telem-v">zoom in for cells</span></span>`;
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
function idOfPick(picked) {
  if (!Cesium.defined(picked) || !picked.id) return null;
  if (typeof picked.id === "string") return picked.id; // fan-fill primitive instance
  if (picked.id.properties && picked.id.properties.id) return picked.id.properties.id.getValue(); // polyline entity
  return null;
}

viewer.screenSpaceEventHandler.setInputAction((movement) => {
  const id = idOfPick(viewer.scene.pick(movement.position));
  const info = document.getElementById("info");
  if (id) {
    const meta = cellInfo(id);
    const nb = neighborsOf(id);
    info.style.display = "block";
    info.innerHTML =
      `<div class="eyebrow">Cell</div>` +
      `<div class="z7id">${id}</div>` +
      `<div class="row"><span class="k">Resolution</span><span class="v">${meta.resolution}</span></div>` +
      `<div class="row"><span class="k">Type</span><span class="v type ${meta.pentagon ? "pent" : "hex"}">${meta.pentagon ? "Pentagon" : "Hexagon"}</span></div>` +
      `<div class="row"><span class="k">Neighbours</span><span class="v">${nb.length}</span></div>`;
    setLayer("hl", nb, stepsForRes(meta.resolution), HL_HEIGHT, hlStyle);
  } else {
    info.style.display = "none";
    clearHighlight();
  }
}, Cesium.ScreenSpaceEventType.LEFT_CLICK);
