import { initDggs, cellsGeoJSON, cellsGeoJSONFromIds, neighborsOf, cellInfo } from "./dggs.js";

const RES_MIN = 1,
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

  // cells_in_bbox does not support antimeridian-crossing / global views (documented).
  if (maxLon - minLon > 180 || minLon < -180 || maxLon > 180) {
    map.getSource("cells").setData(EMPTY);
    readout.textContent = "zoom in — view too wide for cell fill";
    return;
  }

  try {
    let res = resForZoom(map.getZoom());
    let fc;
    while (true) {
      fc = cellsGeoJSON(minLat, minLon, maxLat, maxLon, res); // back off res if over the cap
      if (fc.features.length <= CELL_CAP || res <= RES_MIN) break;
      res--;
    }
    map.getSource("cells").setData(fc);
    readout.textContent = `res ${res} · ${fc.features.length} cells · zoom ${map.getZoom().toFixed(1)}`;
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
