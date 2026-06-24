// Parse / write the URL hash. Formats: #z7:0064156, #z7:0x…, bare #0064156,
// bare #<16 hex>, #lat,lon,res.
export function readHash() {
  const h = (typeof window !== "undefined" ? window.location.hash : "").replace(/^#/, "").trim();
  if (!h) return null;
  const body = h.replace(/^z7:/i, "");
  if (/^0x[0-9a-f]+$/i.test(body) || /^[0-9a-f]{16}$/i.test(body)) return { hex: body };
  if (/^\d{2,}$/.test(body)) return { id: body };
  const m = body.split(",");
  if (m.length === 3 && m.every((x) => x.trim() !== "" && !Number.isNaN(Number(x)))) {
    return { lat: Number(m[0]), lon: Number(m[1]), res: Number(m[2]) };
  }
  return null;
}

export function writeHash(id) {
  if (typeof window !== "undefined") window.history.replaceState(null, "", `#z7:${id}`);
}
