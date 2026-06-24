//! The immutable Z7 cell value-object (port of the Python `zone.py`).

use std::collections::BTreeSet;
use std::fmt;

use crate::bits;
use crate::grid::igeo7;
use crate::types::{GeoPoint, Igeo7Error};

/// A pentagon omits one direction digit: 2 for north base cells (0-5), 5 for south (6-11).
fn pentagon_omit(base: u8) -> u8 {
    if base <= 5 {
        2
    } else {
        5
    }
}

/// An immutable Z7 cell, identified by its 64-bit index.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Zone(u64);

impl Zone {
    /// Build from base cell + direction steps (internal; steps come from quantize).
    pub(crate) fn from_steps(base: i64, dirs: &[i64]) -> Zone {
        let d: Vec<u8> = dirs.iter().map(|&x| x as u8).collect();
        Zone(bits::steps_to_cell(base as u8, &d))
    }

    pub fn value(self) -> u64 {
        self.0
    }

    pub fn text_id(self) -> String {
        let (base, dirs) = bits::cell_to_steps(self.0);
        let mut s = format!("{base:02}");
        for d in dirs {
            s.push((b'0' + d) as char);
        }
        s
    }

    pub fn resolution(self) -> u8 {
        bits::get_resolution(self.0)
    }

    pub fn base_cell(self) -> u8 {
        bits::get_base_cell(self.0)
    }

    pub fn is_pentagon(self) -> bool {
        bits::is_pentagon(self.0)
    }

    /// Approximate cell surface area in square metres. Equal-area ISEA7H:
    /// EARTH_AREA / (12 · 7^res); pentagons (res > 0) cover 5/6 of a hex cell.
    pub fn area(self) -> f64 {
        const EARTH_AREA: f64 = 5.1007e14;
        let hex = EARTH_AREA / (12.0 * 7f64.powi(self.resolution() as i32));
        if self.is_pentagon() && self.resolution() > 0 {
            hex * 5.0 / 6.0
        } else {
            hex
        }
    }

    pub fn parent(self) -> Option<Zone> {
        bits::get_parent(self.0).map(Zone)
    }

    pub fn children(self) -> Vec<Zone> {
        let (base, dirs) = bits::cell_to_steps(self.0);
        let digits: Vec<u8> = if bits::is_pentagon(self.0) {
            let omit = pentagon_omit(base);
            (0u8..7).filter(|&d| d != omit).collect()
        } else {
            (0u8..7).collect()
        };
        digits
            .into_iter()
            .map(|d| {
                let mut nd = dirs.clone();
                nd.push(d);
                Zone(bits::steps_to_cell(base, &nd))
            })
            .collect()
    }

    /// Reject forward-unreachable ids: a pentagon's deleted child digit.
    fn check_canonical(base: u8, dirs: &[u8]) -> Result<(), Igeo7Error> {
        let omit = pentagon_omit(base);
        for &d in dirs {
            if d == omit {
                return Err(Igeo7Error::NonCanonicalPentagon { base, digit: d });
            }
            if d != 0 {
                break; // first non-zero digit makes it a hexagon; rest are valid
            }
        }
        Ok(())
    }

    pub fn from_text(text: &str) -> Result<Zone, Igeo7Error> {
        let bad = || Igeo7Error::BadTextId(text.to_string());
        if text.len() < 2 || !text.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        let base: u8 = text[..2].parse().map_err(|_| bad())?;
        let dirs: Vec<u8> = text[2..].bytes().map(|b| b - b'0').collect();
        if base > 11 || dirs.iter().any(|&d| d > 6) {
            return Err(bad());
        }
        Zone::check_canonical(base, &dirs)?;
        Ok(Zone(bits::steps_to_cell(base, &dirs)))
    }

    pub fn from_int(value: u64) -> Result<Zone, Igeo7Error> {
        if !bits::validate_cell(value) {
            return Err(Igeo7Error::InvalidIndex(value));
        }
        let (base, dirs) = bits::cell_to_steps(value);
        Zone::check_canonical(base, &dirs)?;
        Ok(Zone(value))
    }

    pub fn from_geo(lat: f64, lon: f64, res: u8) -> Result<Zone, Igeo7Error> {
        igeo7().zone_from_geo(lat, lon, res)
    }

    // --- geometry (delegates to the canonical IGEO7 grid) ---
    pub fn centroid(self) -> GeoPoint {
        igeo7().centroid(self)
    }

    pub fn vertices(self) -> Vec<GeoPoint> {
        igeo7().vertices(self)
    }

    pub fn neighbors(self) -> Vec<Zone> {
        igeo7().neighbors(self)
    }

    /// All cells within `k` rings (including self), deterministically sorted.
    pub fn disk(self, k: u32) -> Vec<Zone> {
        let mut seen: BTreeSet<u64> = BTreeSet::new();
        seen.insert(self.0);
        let mut frontier = vec![self];
        for _ in 0..k {
            let mut next = Vec::new();
            for zn in &frontier {
                for nb in zn.neighbors() {
                    if seen.insert(nb.0) {
                        next.push(nb);
                    }
                }
            }
            frontier = next;
        }
        seen.into_iter().map(Zone).collect()
    }
}

impl fmt::Display for Zone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.text_id())
    }
}

impl fmt::Debug for Zone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Zone({:?})", self.text_id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_matches_z7_formula() {
        // Lisbon anchor, res-5 hexagon: EARTH_AREA / (12 * 7^5) m².
        let lis = Zone::from_text("0064156").unwrap();
        assert!((lis.area() - 2_529_055_353.92).abs() < 1.0, "got {}", lis.area());
        // Res-0 base pentagon: 5/6 does NOT apply at res 0 -> full hex area.
        let base = Zone::from_text("00").unwrap();
        assert!((base.area() - 5.1007e14 / 12.0).abs() < 1.0, "got {}", base.area());
        // Res-1 pentagon (all directions zero): hex area * 5/6.
        let pent1 = Zone::from_text("000").unwrap();
        assert!(pent1.is_pentagon());
        assert!((pent1.area() - (5.1007e14 / (12.0 * 7.0)) * 5.0 / 6.0).abs() < 1.0, "got {}", pent1.area());
    }
}
