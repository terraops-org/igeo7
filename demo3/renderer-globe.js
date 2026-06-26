import { globalCellIds, bboxCellIds, cellsGeoJSONFromIds, neighborsOf, centroidOf, isPentagon } from "../demo/dggs.js";
import { createPMTilesImagery } from "./pmtiles-imagery.js";

const CELL_CAP = 4000;
const PENT = { fill: Cesium.Color.fromCssColorString("#f97316").withAlpha(0.4), line: Cesium.Color.fromCssColorString("#fb923c"), width: 4 };
const HEX = { fill: Cesium.Color.fromCssColorString("#3b82f6").withAlpha(0.14), line: Cesium.Color.fromCssColorString("#93c5fd"), width: 1.5 };
const SEL = { fill: Cesium.Color.fromCssColorString("#f97316").withAlpha(0.6), line: Cesium.Color.fromCssColorString("#fdba74"), width: 5 };
const NBR = { fill: Cesium.Color.fromCssColorString("#facc15").withAlpha(0.45), line: Cesium.Color.fromCssColorString("#fde047"), width: 3 };
const CHILD = { fill: Cesium.Color.fromCssColorString("#22c55e").withAlpha(0.5), line: Cesium.Color.fromCssColorString("#86efac"), width: 3 };
const CELL_HEIGHT = 3000;
const SEL_HEIGHT = 7000;
const toDeg = Cesium.Math.toDegrees;

function stepsForRes(res) {
  return res <= 1 ? 24 : res <= 3 ? 8 : 3;
}
function heightForRes(res) {
  return 1.6e7 / Math.pow(2, res / 1.2);
}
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
function fanInstance(id, flat, height, color) {
  const n = flat.length / 2;
  const c = centroidOf(id);
  const pos = [];
  const cc = Cesium.Cartesian3.fromDegrees(c[1], c[0], height);
  pos.push(cc.x, cc.y, cc.z);
  for (let i = 0; i < n; i++) {
    const p = Cesium.Cartesian3.fromDegrees(flat[2 * i], flat[2 * i + 1], height);
    pos.push(p.x, p.y, p.z);
  }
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
    attributes: { position: new Cesium.GeometryAttribute({ componentDatatype: Cesium.ComponentDatatype.DOUBLE, componentsPerAttribute: 3, values: new Float64Array(pos) }) },
    indices: new Uint16Array(indices),
    primitiveType: Cesium.PrimitiveType.TRIANGLES,
    boundingSphere: Cesium.BoundingSphere.fromVertices(pos),
  });
  return new Cesium.GeometryInstance({ geometry, attributes: { color: Cesium.ColorGeometryInstanceAttribute.fromColor(color) }, id });
}

export function createGlobeRenderer(containerId) {
  let res = 0;
  let pickCb = null;
  let statsCb = null;
  let selectedId = null;
  let visible = false;

  function emitStats(scope, r, cells) {
    if (!visible || !statsCb) return;
    const km = Math.round(viewer.camera.positionCartographic.height / 1000);
    statsCb({ scope, res: r, cells, detailKey: "alt", detailVal: `${km.toLocaleString()} km` });
  }

  // Tiled satellite basemap (z/x/y pyramid) — sharp at every zoom, unlike the
  // old single 8k image. Sentinel-2 cloudless (EOX), CC-BY-4.0.
  //   window.BASEMAP_PMTILES_URL → self-hosted PMTiles on S3 (range requests)
  //   else falls back to EOX's public WMTS.
  const S2_CREDIT = "Sentinel-2 cloudless 2020 by EOX IT Services GmbH (Contains modified Copernicus Sentinel data 2020)";
  const pmtilesUrl = typeof window !== "undefined" && window.BASEMAP_PMTILES_URL;
  let imageryProvider;
  if (pmtilesUrl) {
    imageryProvider = createPMTilesImagery(pmtilesUrl, { maximumLevel: 12, credit: S2_CREDIT });
  } else {
    imageryProvider = new Cesium.UrlTemplateImageryProvider({
      url:
        (typeof window !== "undefined" && window.BASEMAP_TILE_URL) ||
        "https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless-2020_3857/default/g/{z}/{y}/{x}.jpg",
      maximumLevel: 14,
      credit: S2_CREDIT,
    });
  }
  const baseLayer = new Cesium.ImageryLayer(imageryProvider);

  const viewer = new Cesium.Viewer(containerId, {
    baseLayer,
    baseLayerPicker: false, geocoder: false, timeline: false, animation: false, infoBox: false,
    sceneModePicker: false, navigationHelpButton: false, homeButton: false, fullscreenButton: false,
  });

  // Higher-res star backdrop (NASA Deep Star Map 2020, public domain).
  viewer.scene.skyBox = new Cesium.SkyBox({
    sources: {
      positiveX: "/assets/skybox/px.png",
      negativeX: "/assets/skybox/nx.png",
      positiveY: "/assets/skybox/py.png",
      negativeY: "/assets/skybox/ny.png",
      positiveZ: "/assets/skybox/pz.png",
      negativeZ: "/assets/skybox/nz.png",
    },
  });

  window.globeViewer = viewer; // debug handle

  const cellsDS = new Cesium.CustomDataSource("cells");
  const selDS = new Cesium.CustomDataSource("sel");
  const childDS = new Cesium.CustomDataSource("child");
  viewer.dataSources.add(cellsDS);
  viewer.dataSources.add(selDS);
  viewer.dataSources.add(childDS);
  let cellsPrim = null;
  let selPrim = null;
  let childPrim = null;

  function buildLayer(ds, prevPrim, ids, steps, height, styleFor) {
    ds.entities.removeAll();
    const fc = cellsGeoJSONFromIds(ids, { antimeridianShift: false });
    const instances = [];
    for (const f of fc.features) {
      const st = styleFor(f.id);
      const flat = densifyGeodesic(f.geometry.coordinates[0], steps);
      instances.push(fanInstance(f.id, flat, height, st.fill));
      const loop = [];
      for (let i = 0; i < flat.length; i += 2) loop.push(flat[i], flat[i + 1], height);
      loop.push(flat[0], flat[1], height);
      ds.entities.add({ properties: { id: f.id }, polyline: { positions: Cesium.Cartesian3.fromDegreesArrayHeights(loop), width: st.width, material: st.line, arcType: Cesium.ArcType.GEODESIC } });
    }
    if (prevPrim) viewer.scene.primitives.remove(prevPrim);
    if (!instances.length) return null;
    return viewer.scene.primitives.add(new Cesium.Primitive({ geometryInstances: instances, appearance: new Cesium.PerInstanceColorAppearance({ flat: true, translucent: true }), asynchronous: false }));
  }

  function draw() {
    const rect = viewer.camera.computeViewRectangle();
    const global = !rect || rect.width > Math.PI || rect.west > rect.east;
    let r = res;
    try {
      let ids;
      if (global) {
        ids = globalCellIds(r);
        while (ids.length > CELL_CAP && r > 0) ids = globalCellIds(--r);
      } else {
        const minLat = Math.max(-85, toDeg(rect.south));
        const maxLat = Math.min(85, toDeg(rect.north));
        ids = bboxCellIds(minLat, toDeg(rect.west), maxLat, toDeg(rect.east), r);
        while (ids.length > CELL_CAP && r > 0) ids = bboxCellIds(minLat, toDeg(rect.west), maxLat, toDeg(rect.east), --r);
      }
      cellsPrim = buildLayer(cellsDS, cellsPrim, ids, stepsForRes(r), CELL_HEIGHT, (id) => (isPentagon(id) ? PENT : HEX));
      emitStats(global ? "global" : "view", r, ids.length);
    } catch (_) {
      cellsPrim = buildLayer(cellsDS, cellsPrim, [], 1, CELL_HEIGHT, () => HEX);
      emitStats(global ? "global" : "view", r, 0);
    }
  }

  let timer = null;
  viewer.camera.moveEnd.addEventListener(() => {
    clearTimeout(timer);
    timer = setTimeout(draw, 150);
  });

  viewer.screenSpaceEventHandler.setInputAction((m) => {
    const picked = viewer.scene.pick(m.position);
    let id = null;
    if (Cesium.defined(picked) && picked.id) {
      if (typeof picked.id === "string") id = picked.id;
      else if (picked.id.properties && picked.id.properties.id) id = picked.id.properties.id.getValue();
    }
    if (id && pickCb) pickCb(id);
  }, Cesium.ScreenSpaceEventType.LEFT_CLICK);

  return {
    setVisible(v) {
      visible = v;
      document.getElementById(containerId).style.display = v ? "block" : "none";
      if (v) {
        viewer.resize();
        draw();
        if (selectedId) this.selectCell(selectedId, false);
      }
    },
    setResolution(r) {
      res = r;
      draw();
    },
    selectCell(id, fly) {
      selectedId = id;
      // One tracked layer for the selection: the cell (SEL style) + its neighbours (NBR).
      const ids = [id, ...neighborsOf(id)];
      selPrim = buildLayer(selDS, selPrim, ids, stepsForRes(res), SEL_HEIGHT, (x) => (x === id ? SEL : NBR));
      this.clearChildren();
      if (fly) {
        const c = centroidOf(id);
        viewer.camera.flyTo({ destination: Cesium.Cartesian3.fromDegrees(c[1], c[0], heightForRes(res)) });
      }
    },
    showChildren(ids) {
      // Children are one resolution finer; densify + lift accordingly.
      childPrim = buildLayer(childDS, childPrim, ids, stepsForRes(res + 1), SEL_HEIGHT - 1500, () => CHILD);
    },
    clearChildren() {
      childDS.entities.removeAll();
      if (childPrim) {
        viewer.scene.primitives.remove(childPrim);
        childPrim = null;
      }
    },
    clearSelection() {
      selectedId = null;
      selDS.entities.removeAll();
      if (selPrim) {
        viewer.scene.primitives.remove(selPrim);
        selPrim = null;
      }
      this.clearChildren();
    },
    onPick(cb) {
      pickCb = cb;
    },
    onStats(cb) {
      statsCb = cb;
    },
  };
}
