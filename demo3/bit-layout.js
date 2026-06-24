// Decompose a Z7 hex index into labelled bit segments, mirroring src/bits.rs.
// Format: bits 63-60 base cell (4 bits); bits 59-0 twenty direction digits of
// 3 bits each (level k at shift 60-3k); unused digit = 0b111 (7).
export function getBitLayout(hexId) {
  const bits = BigInt(hexId);
  const base = Number((bits >> 60n) & 0xfn);
  const segments = [{ label: "base", value: base, bits: base.toString(2).padStart(4, "0"), type: "base" }];
  let level = 0;
  let ended = false;
  for (let k = 1; k <= 20; k++) {
    const d = Number((bits >> BigInt(60 - 3 * k)) & 0x7n);
    const isPad = d === 7;
    if (isPad) ended = true;
    else if (!ended) level = k;
    segments.push({
      label: isPad ? "" : `d${k}`,
      value: d,
      bits: d.toString(2).padStart(3, "0"),
      type: isPad ? "padding" : "direction",
    });
  }
  return { base, level, segments };
}
