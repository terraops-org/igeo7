//! Thin wasm-bindgen boundary over the pure-std `igeo7` lib.
//! Z7 text ids are the JS-facing handle; geometry returns flat Float64Array
//! ([lat, lon, ...]) which the JS seam reshapes.

use igeo7::{igeo7, Zone};
use wasm_bindgen::prelude::*;

fn zone(id: &str) -> Result<Zone, JsError> {
    Zone::from_text(id).map_err(|e| JsError::new(&e.to_string()))
}

#[wasm_bindgen(js_name = zoneFromGeo)]
pub fn zone_from_geo(lat: f64, lon: f64, res: u8) -> Result<String, JsError> {
    igeo7()
        .zone_from_geo(lat, lon, res)
        .map(|z| z.text_id())
        .map_err(|e| JsError::new(&e.to_string()))
}

/// [lat, lon]
#[wasm_bindgen]
pub fn centroid(id: &str) -> Result<Vec<f64>, JsError> {
    let c = igeo7().centroid(zone(id)?);
    Ok(vec![c.lat, c.lon])
}

/// [lat, lon, lat, lon, ...] (6 pairs hexagon, 5 pentagon)
#[wasm_bindgen]
pub fn vertices(id: &str) -> Result<Vec<f64>, JsError> {
    let vs = igeo7().vertices(zone(id)?);
    let mut out = Vec::with_capacity(vs.len() * 2);
    for p in vs {
        out.push(p.lat);
        out.push(p.lon);
    }
    Ok(out)
}

#[wasm_bindgen]
pub fn neighbors(id: &str) -> Result<Vec<String>, JsError> {
    Ok(igeo7().neighbors(zone(id)?).into_iter().map(|z| z.text_id()).collect())
}

#[wasm_bindgen]
pub fn parent(id: &str) -> Result<Option<String>, JsError> {
    Ok(zone(id)?.parent().map(|p| p.text_id()))
}

#[wasm_bindgen]
pub fn children(id: &str) -> Result<Vec<String>, JsError> {
    Ok(zone(id)?.children().into_iter().map(|c| c.text_id()).collect())
}

#[wasm_bindgen]
pub fn resolution(id: &str) -> Result<u8, JsError> {
    Ok(zone(id)?.resolution())
}

#[wasm_bindgen(js_name = isPentagon)]
pub fn is_pentagon(id: &str) -> Result<bool, JsError> {
    Ok(zone(id)?.is_pentagon())
}

/// Every cell on the globe at `res`: the 12 icosahedron base cells (all pentagons
/// at res 0) descended `res` times via `children` (pentagon-omit handled). Used for
/// the global coarse-grid cover that `cells_in_bbox` cannot produce (no antimeridian
/// / pole support).
#[wasm_bindgen(js_name = cellsAtRes)]
pub fn cells_at_res(res: u8) -> Result<Vec<String>, JsError> {
    let mut level: Vec<Zone> = (0u8..12)
        .map(|b| Zone::from_text(&format!("{b:02}")))
        .collect::<Result<_, _>>()
        .map_err(|e| JsError::new(&e.to_string()))?;
    for _ in 0..res {
        let mut next = Vec::with_capacity(level.len() * 7);
        for z in &level {
            next.extend(z.children());
        }
        level = next;
    }
    Ok(level.into_iter().map(|z| z.text_id()).collect())
}

#[wasm_bindgen(js_name = cellsInBbox)]
pub fn cells_in_bbox(
    min_lat: f64,
    min_lon: f64,
    max_lat: f64,
    max_lon: f64,
    res: u8,
) -> Result<Vec<String>, JsError> {
    igeo7()
        .cells_in_bbox(min_lat, min_lon, max_lat, max_lon, res)
        .map(|cells| cells.into_iter().map(|z| z.text_id()).collect())
        .map_err(|e| JsError::new(&e.to_string()))
}

/// Canonical 64-bit Z7 index as "0x" + 16 uppercase hex digits.
#[wasm_bindgen(js_name = hexId)]
pub fn hex_id(id: &str) -> Result<String, JsError> {
    Ok(format!("0x{:016X}", zone(id)?.value()))
}

/// Validate/normalise an arbitrary text id -> canonical text id (errors if invalid).
#[wasm_bindgen(js_name = zoneFromText)]
pub fn zone_from_text(text: &str) -> Result<String, JsError> {
    Ok(zone(text)?.text_id())
}

/// Parse a hex index ("0x…" or bare hex) -> canonical text id.
#[wasm_bindgen(js_name = zoneFromHex)]
pub fn zone_from_hex(hex: &str) -> Result<String, JsError> {
    let h = hex.trim().trim_start_matches("0x").trim_start_matches("0X");
    let v = u64::from_str_radix(h, 16).map_err(|e| JsError::new(&e.to_string()))?;
    Zone::from_int(v).map(|z| z.text_id()).map_err(|e| JsError::new(&e.to_string()))
}

/// Approximate cell surface area in square metres.
#[wasm_bindgen]
pub fn area(id: &str) -> Result<f64, JsError> {
    Ok(zone(id)?.area())
}
