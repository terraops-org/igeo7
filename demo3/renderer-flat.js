import { globalCellIds, bboxCellIds, cellsGeoJSONFromIds, neighborsOf, centroidOf } from "../demo/dggs.js";
// Children are drawn green to read as a one-level-finer drill-down, distinct
// from the yellow neighbour ring and the orange selection.

const CELL_CAP = 4000;
const EMPTY = { type: "FeatureCollection", features: [] };

// res -> flat-map zoom (inverse of the demos' resForZoom ≈ round(zoom/1.5)).
function zoomForRes(res) {
  return Math.min(16, 1.5 * res + 1.5);
}

export function createFlatRenderer(containerId) {
  let res = 0;
  let pickCb = null;
  let statsCb = null;
  let selectedId = null;
  let visible = false;

  function emitStats(scope, r, cells) {
    if (!visible || !statsCb) return;
    statsCb({ scope, res: r, cells, detailKey: "zoom", detailVal: `z${map.getZoom().toFixed(1)}` });
  }

  const map = new maplibregl.Map({
    container: containerId,
    style: "https://demotiles.maplibre.org/style.json",
    center: [-9.14, 38.72],
    zoom: 2,
  });
  window.flatMapDbg = map; // debug handle (mirrors globe's window.globeViewer)

  map.on("load", () => {
    map.addSource("cells", { type: "geojson", data: EMPTY });
    map.addSource("sel", { type: "geojson", data: EMPTY });
    map.addSource("nbr", { type: "geojson", data: EMPTY });
    map.addSource("child", { type: "geojson", data: EMPTY });
    map.addLayer({ id: "cells-fill", type: "fill", source: "cells", paint: { "fill-color": "#3b82f6", "fill-opacity": 0.1 } });
    map.addLayer({ id: "cells-line", type: "line", source: "cells", paint: { "line-color": "#93c5fd", "line-width": 1 } });
    map.addLayer({ id: "nbr-fill", type: "fill", source: "nbr", paint: { "fill-color": "#facc15", "fill-opacity": 0.35 } });
    map.addLayer({ id: "child-fill", type: "fill", source: "child", paint: { "fill-color": "#22c55e", "fill-opacity": 0.4 } });
    map.addLayer({ id: "child-line", type: "line", source: "child", paint: { "line-color": "#86efac", "line-width": 2 } });
    map.addLayer({ id: "sel-fill", type: "fill", source: "sel", paint: { "fill-color": "#f97316", "fill-opacity": 0.55 } });
    map.addLayer({ id: "sel-line", type: "line", source: "sel", paint: { "line-color": "#fb923c", "line-width": 2.5 } });
    map.on("moveend", draw);
    map.on("click", "cells-fill", (e) => {
      const f = e.features && e.features[0];
      if (f && pickCb) pickCb(f.properties.id);
    });
    map.on("mouseenter", "cells-fill", () => (map.getCanvas().style.cursor = "pointer"));
    map.on("mouseleave", "cells-fill", () => (map.getCanvas().style.cursor = ""));
    if (visible) draw();
  });

  function draw() {
    if (!map.isStyleLoaded() || !map.getSource("cells")) return;
    const b = map.getBounds();
    const minLat = Math.max(-85, b.getSouth());
    const maxLat = Math.min(85, b.getNorth());
    const minLon = b.getWest();
    const maxLon = b.getEast();
    let r = res;
    const global = maxLon - minLon > 180 || minLon < -180 || maxLon > 180;
    try {
      let ids;
      if (global) {
        ids = globalCellIds(r);
        while (ids.length > CELL_CAP && r > 0) ids = globalCellIds(--r);
      } else {
        r = Math.max(0, r);
        ids = bboxCellIds(minLat, minLon, maxLat, maxLon, r);
        while (ids.length > CELL_CAP && r > 0) ids = bboxCellIds(minLat, minLon, maxLat, maxLon, --r);
      }
      map.getSource("cells").setData(cellsGeoJSONFromIds(ids)); // shift defaults true (flat)
      emitStats(global ? "global" : "view", r, ids.length);
    } catch (_) {
      map.getSource("cells").setData(EMPTY);
      emitStats(global ? "global" : "view", r, 0);
    }
  }

  return {
    setVisible(v) {
      visible = v;
      document.getElementById(containerId).style.display = v ? "block" : "none";
      if (v) {
        map.resize();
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
      map.getSource("sel") && map.getSource("sel").setData(cellsGeoJSONFromIds([id]));
      map.getSource("nbr") && map.getSource("nbr").setData(cellsGeoJSONFromIds(neighborsOf(id)));
      map.getSource("child") && map.getSource("child").setData(EMPTY);
      if (fly) {
        const c = centroidOf(id); // [lat, lon]
        map.flyTo({ center: [c[1], c[0]], zoom: zoomForRes(res) });
      }
    },
    showChildren(ids) {
      map.getSource("child") && map.getSource("child").setData(cellsGeoJSONFromIds(ids));
    },
    clearChildren() {
      map.getSource("child") && map.getSource("child").setData(EMPTY);
    },
    clearSelection() {
      selectedId = null;
      map.getSource("sel") && map.getSource("sel").setData(EMPTY);
      map.getSource("nbr") && map.getSource("nbr").setData(EMPTY);
      map.getSource("child") && map.getSource("child").setData(EMPTY);
    },
    onPick(cb) {
      pickCb = cb;
    },
    onStats(cb) {
      statsCb = cb;
    },
  };
}
