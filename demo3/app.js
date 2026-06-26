import { initDggs, zoneFromGeo, zoneFromText, zoneFromHex, cellInfo, neighborsOf, childrenOf, centroidOf, hexId, areaOf } from "../demo/dggs.js";
import { createGlobeRenderer } from "./renderer-globe.js";
import { createFlatRenderer } from "./renderer-flat.js";
import { createAddressBar } from "./address-bar.js";
import { readHash, writeHash } from "./hash-state.js";

const PRESETS = [
  ["Lisbon", 38.7223, -9.1393, "Reference city — pydggal validation anchor"],
  ["Reykjavík", 64.1466, -21.9426, "North Atlantic — near ISEA face edges"],
  ["Tokyo", 35.6762, 139.6503, "East Asia — western Pacific reference"],
  ["Mumbai", 19.076, 72.8777, "South Asia — Indian Ocean quadrant"],
  ["New York", 40.7128, -74.006, "North America — western mid-latitude"],
  ["Rio de Janeiro", -22.9068, -43.1729, "South America — southern hemisphere"],
  ["Honolulu", 21.3069, -157.8583, "Mid-Pacific — crosses face interruptions"],
  ["Nairobi", -1.2921, 36.8219, "Equator + prime meridian — equatorial Africa"],
  ["Cairo", 30.0444, 31.2357, "North Africa / Middle East"],
  ["Cape Town", -33.9249, 18.4241, "Southern hemisphere — Africa"],
  ["Auckland", -36.8509, 174.7645, "South Pacific — near antimeridian"],
  ["Suva", -18.1416, 178.4419, "Antimeridian test — lon ≈ +178"],
  ["Nuku'alofa", -21.1789, -175.1982, "Antimeridian test — lon ≈ −175"],
  ["North Pole", 90, 0, "Polar pentagon — icosahedron vertex"],
  ["South Pole", -90, 0, "Polar pentagon — icosahedron vertex"],
];

await initDggs();

const state = { res: 0, selectedId: null, mode: "globe", childrenShown: false };
const globe = createGlobeRenderer("globe");
const flat = createFlatRenderer("flat");
const active = () => (state.mode === "globe" ? globe : flat);
const addressBar = createAddressBar("addrbar", { onNavigate: (id) => select(id, false) });

// Live telemetry readout — fed by whichever renderer is visible.
function updateReadout(s) {
  const f = (k, v, cls = "") =>
    `<span class="telem"><span class="telem-k">${k}</span><span class="telem-v ${cls}">${v}</span></span>`;
  document.getElementById("readout").innerHTML =
    `<span class="live"></span>` +
    f("scope", s.scope, "mode") +
    f("res", s.res) +
    f("cells", s.cells.toLocaleString()) +
    f(s.detailKey, s.detailVal);
}
globe.onStats(updateReadout);
flat.onStats(updateReadout);

function fmtArea(m2) {
  return m2 > 1e6 ? `${(m2 / 1e6).toFixed(2)} km²` : `${m2.toFixed(0)} m²`;
}

function showPanel(id) {
  const info = cellInfo(id);
  const c = centroidOf(id);
  document.getElementById("panel").style.display = "block";
  document.getElementById("p-id").textContent = id;
  document.getElementById("p-res").textContent = info.resolution;
  document.getElementById("p-hex").textContent = hexId(id);
  document.getElementById("p-base").textContent = id.slice(0, 2);
  document.getElementById("p-dirs").textContent = id.length > 2 ? id.slice(2).split("").join(", ") : "—";
  const t = document.getElementById("p-type");
  t.textContent = info.pentagon ? "Pentagon" : "Hexagon";
  t.className = "v " + (info.pentagon ? "pent" : "hex");
  document.getElementById("p-nbr").textContent = neighborsOf(id).length;
  document.getElementById("p-area").textContent = fmtArea(areaOf(id));
  document.getElementById("p-centroid").textContent = `${c[0].toFixed(3)}, ${c[1].toFixed(3)}`;
}

// Reset the children toggle whenever the selection changes (selectCell already
// cleared the rendered children layer).
function resetChildrenButton(id) {
  state.childrenShown = false;
  const btn = document.getElementById("kids-btn");
  btn.disabled = false;
  btn.textContent = `Show ${childrenOf(id).length}`;
}

function select(id, fly) {
  state.selectedId = id;
  state.res = cellInfo(id).resolution;
  const resEl = document.getElementById("res");
  resEl.value = state.res;
  document.getElementById("res-val").textContent = state.res;
  active().setResolution(state.res);
  active().selectCell(id, fly);
  showPanel(id);
  resetChildrenButton(id);
  addressBar.update(id);
  writeHash(id);
  const c = centroidOf(id);
  document.getElementById("lat").value = c[0].toFixed(4);
  document.getElementById("lon").value = c[1].toFixed(4);
}

// Toggle the 7 (or 6 for pentagons) children of the selected cell on the map.
document.getElementById("kids-btn").addEventListener("click", () => {
  if (!state.selectedId) return;
  const btn = document.getElementById("kids-btn");
  if (state.childrenShown) {
    active().clearChildren();
    state.childrenShown = false;
    btn.textContent = `Show ${childrenOf(state.selectedId).length}`;
  } else {
    const kids = childrenOf(state.selectedId);
    active().showChildren(kids);
    state.childrenShown = true;
    btn.textContent = `Hide ${kids.length}`;
  }
});

globe.onPick((id) => select(id, false));
flat.onPick((id) => select(id, false));

// Mode toggle
function setMode(mode) {
  state.mode = mode;
  document.getElementById("mode-globe").classList.toggle("on", mode === "globe");
  document.getElementById("mode-flat").classList.toggle("on", mode === "flat");
  globe.setVisible(mode === "globe");
  flat.setVisible(mode === "flat");
  active().setResolution(state.res);
  if (state.selectedId) {
    active().selectCell(state.selectedId, false);
    if (state.childrenShown) active().showChildren(childrenOf(state.selectedId));
  }
  document.getElementById("hint").innerHTML =
    (mode === "globe" ? "Drag to orbit · scroll to zoom · " : "Drag to pan · scroll to zoom · ") +
    "<b>click a cell</b>";
}
document.getElementById("mode-globe").addEventListener("click", () => setMode("globe"));
document.getElementById("mode-flat").addEventListener("click", () => setMode("flat"));

// Resolution slider
const resEl = document.getElementById("res");
resEl.addEventListener("input", () => {
  state.res = +resEl.value;
  document.getElementById("res-val").textContent = state.res;
  active().setResolution(state.res);
  if (state.selectedId) {
    try {
      const reId = zoneFromGeo(centroidOf(state.selectedId)[0], centroidOf(state.selectedId)[1], state.res);
      select(reId, false);
    } catch (_) {}
  }
});

// Go
function go() {
  const lat = parseFloat(document.getElementById("lat").value);
  const lon = parseFloat(document.getElementById("lon").value);
  if (Number.isNaN(lat) || Number.isNaN(lon)) return;
  try {
    select(zoneFromGeo(lat, lon, state.res), true);
  } catch (_) {
    /* out-of-range res or singularity — ignore */
  }
}
document.getElementById("go").addEventListener("click", go);

// Cell-ID go
function goCell() {
  const input = document.getElementById("cellid");
  const raw = input.value.trim();
  if (!raw) return;
  try {
    const id = /^0x/i.test(raw) || /^[0-9a-f]{16}$/i.test(raw) ? zoneFromHex(raw) : zoneFromText(raw);
    select(id, true);
  } catch (_) {
    input.classList.add("bad");
    setTimeout(() => input.classList.remove("bad"), 1200);
  }
}
document.getElementById("cellid-go").addEventListener("click", goCell);
document.getElementById("cellid").addEventListener("keydown", (e) => { if (e.key === "Enter") goCell(); });

// Presets
const presetsEl = document.getElementById("presets");
for (const [name, lat, lon, desc] of PRESETS) {
  const b = document.createElement("button");
  b.textContent = name;
  b.title = desc;
  b.addEventListener("click", () => {
    document.getElementById("lat").value = lat;
    document.getElementById("lon").value = lon;
    go();
  });
  presetsEl.appendChild(b);
}

// Start on the globe
setMode("globe");

// Restore selection from URL hash on load
(function initFromHash() {
  const h = readHash();
  if (!h) return;
  try {
    if (h.id) select(zoneFromText(h.id), true);
    else if (h.hex) select(zoneFromHex(h.hex), true);
    else if (h.lat !== undefined) {
      state.res = h.res;
      document.getElementById("res").value = h.res;
      document.getElementById("res-val").textContent = h.res;
      select(zoneFromGeo(h.lat, h.lon, h.res), true);
    }
  } catch (_) {}
})();
