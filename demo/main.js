import { initDggs, cellsGeoJSON, cellsGeoJSONFromIds, globalCellIds, neighborsOf, cellInfo } from "./dggs.js";

const RES_MIN = 0,
  RES_MAX = 9,
  CELL_CAP = 4000;

// aperture-7 (~sqrt7 finer per res) vs zoom (2x per level) => ~1.5 zoom levels per res step.
function resForZoom(zoom) {
  return Math.max(RES_MIN, Math.min(RES_MAX, Math.round(zoom / 1.5)));
}

const EMPTY = { type: "FeatureCollection", features: [] };

const map = new maplibregl.Map({
  container: "map",
  style: "https://demotiles.maplibre.org/style.json",
  center: [-9.14, 38.72], // Lisbon [lon, lat]
  zoom: 9,
});

map.on("load", async () => {
  await initDggs();
  map.addSource("cells", { type: "geojson", data: EMPTY });
  map.addSource("hl", { type: "geojson", data: EMPTY });
  map.addLayer({ id: "cells-fill", type: "fill", source: "cells", paint: { "fill-color": "#3b82f6", "fill-opacity": 0.08 } });
  map.addLayer({ id: "cells-line", type: "line", source: "cells", paint: { "line-color": "#3b82f6", "line-width": 1 } });
  map.addLayer({ id: "hl-fill", type: "fill", source: "hl", paint: { "fill-color": "#f97316", "fill-opacity": 0.4 } });
  render();
  map.on("moveend", render);
  map.on("click", "cells-fill", onClick);
  map.on("mouseenter", "cells-fill", () => (map.getCanvas().style.cursor = "pointer"));
  map.on("mouseleave", "cells-fill", () => (map.getCanvas().style.cursor = ""));

  // Flat (mercator) <-> 3D globe toggle. Sources/layers persist across the switch.
  let globe = false;
  const btn = document.getElementById("proj");
  btn.addEventListener("click", () => {
    globe = !globe;
    map.setProjection({ type: globe ? "globe" : "mercator" });
    btn.textContent = globe ? "🗺 Flat" : "🌐 Globe";
    render();
  });
});

let timer = null;
function render() {
  clearTimeout(timer);
  timer = setTimeout(doRender, 150); // debounce moveend
}

function doRender() {
  const b = map.getBounds();
  const minLat = Math.max(-85, b.getSouth());
  const maxLat = Math.min(85, b.getNorth());
  const minLon = b.getWest();
  const maxLon = b.getEast();
  const readout = document.getElementById("readout");
  const zoom = map.getZoom();

  try {
    // Wide / global view: cells_in_bbox can't cross the antimeridian or cover a
    // pole, so render the whole-globe cover at this resolution instead (res 0 = the
    // 12 base pentagons). Narrow view: viewport-local cells via the bbox.
    const global = maxLon - minLon > 180 || minLon < -180 || maxLon > 180;
    let res = resForZoom(zoom);
    let fc;
    if (global) {
      let ids = globalCellIds(res);
      while (ids.length > CELL_CAP && res > RES_MIN) ids = globalCellIds(--res);
      fc = cellsGeoJSONFromIds(ids);
      readout.textContent = `global · res ${res} · ${fc.features.length} cells · zoom ${zoom.toFixed(1)}`;
    } else {
      res = Math.max(1, res); // viewport bbox is meaningless below res 1
      while (true) {
        fc = cellsGeoJSON(minLat, minLon, maxLat, maxLon, res); // back off res if over the cap
        if (fc.features.length <= CELL_CAP || res <= 1) break;
        res--;
      }
      map.getSource("hl").setData(EMPTY); // clear stale highlight when panning
      readout.textContent = `res ${res} · ${fc.features.length} cells · zoom ${zoom.toFixed(1)}`;
    }
    map.getSource("cells").setData(fc);
  } catch (e) {
    map.getSource("cells").setData(EMPTY);
    readout.textContent = "no cells here (" + e.message + ")";
  }
}

function onClick(e) {
  const f = e.features && e.features[0];
  if (!f) return;
  const id = f.properties.id;
  const info = cellInfo(id);
  const nb = neighborsOf(id);
  map.getSource("hl").setData(cellsGeoJSONFromIds(nb));
  new maplibregl.Popup()
    .setLngLat(e.lngLat)
    .setHTML(`<b>Z7 ${id}</b><br>res ${info.resolution}${info.pentagon ? " · pentagon" : ""}<br>${nb.length} neighbours`)
    .addTo(map);
}
