/**
 * hash-state.js — URL hash router for the Z7 explorer.
 *
 * Supported hash formats:
 *   #z7:0064156          -> { id: "0064156" }   (Z7 text id)
 *   #z7:0x0D0DDFFF...    -> { hex: "0x..." }    (64-bit hex with 0x prefix)
 *   #z7:0D0DDFFF...      -> { hex: "0D0D..." }  (16-char bare hex)
 *   #z7:@38.72,-9.14,5   -> { lat, lon, res }   (geo coordinates + resolution)
 *   anything else        -> null
 */

const PREFIX = "z7:";

/**
 * Parse the current URL hash.
 * Reads window.location.hash at call time (not at import time).
 * @returns {{ id: string } | { hex: string } | { lat: number, lon: number, res: number } | null}
 */
export function readHash() {
  const raw = window.location.hash;
  if (!raw || raw === "#") return null;

  // Strip leading '#'
  const fragment = raw.slice(1);
  if (!fragment.startsWith(PREFIX)) return null;

  const payload = fragment.slice(PREFIX.length);
  if (!payload) return null;

  // Geo format: @lat,lon,res
  if (payload.startsWith("@")) {
    const parts = payload.slice(1).split(",");
    if (parts.length !== 3) return null;
    const lat = parseFloat(parts[0]);
    const lon = parseFloat(parts[1]);
    const res = parseInt(parts[2], 10);
    if (Number.isNaN(lat) || Number.isNaN(lon) || Number.isNaN(res)) return null;
    return { lat, lon, res };
  }

  // Hex format: 0x prefix OR exactly 16 hex chars
  if (/^0x/i.test(payload) || /^[0-9a-f]{16}$/i.test(payload)) {
    return { hex: payload };
  }

  // Text id format: Z7 cell id (alphanumeric, 2+ chars)
  if (/^[0-9][0-9a-f]*$/.test(payload)) {
    return { id: payload };
  }

  return null;
}

/**
 * Write a Z7 text cell id to the URL hash using history.replaceState.
 * @param {string} id - Z7 text cell id (e.g. "0064156")
 */
export function writeHash(id) {
  window.history.replaceState(null, "", "#" + PREFIX + id);
}
