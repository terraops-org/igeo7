//! Small value types (port of the Python `types.py`).

use std::fmt;

/// An immutable WGS84 point in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeoPoint {
    pub lat: f64,
    pub lon: f64,
}

impl GeoPoint {
    pub fn new(lat: f64, lon: f64) -> Self {
        GeoPoint { lat, lon }
    }
}

/// Errors for malformed/forward-unreachable Z7 ids and out-of-range input.
#[derive(Clone, Debug, PartialEq)]
pub enum Igeo7Error {
    /// Malformed Z7 text id (bad length, non-digit, bad base cell or digit).
    BadTextId(String),
    /// Resolution outside 0..=20.
    ResolutionOutOfRange(i32),
    /// A pentagon's deleted child digit (forward-unreachable id).
    NonCanonicalPentagon { base: u8, digit: u8 },
    /// A structurally invalid 64-bit Z7 index.
    InvalidIndex(u64),
}

impl fmt::Display for Igeo7Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Igeo7Error::BadTextId(s) => write!(f, "bad Z7 text id {s:?}"),
            Igeo7Error::ResolutionOutOfRange(r) => {
                write!(f, "resolution {r} out of range 0..=20")
            }
            Igeo7Error::NonCanonicalPentagon { base, digit } => write!(
                f,
                "non-canonical pentagon child: digit {digit} invalid under base {base}"
            ),
            Igeo7Error::InvalidIndex(v) => write!(f, "invalid Z7 index 0x{v:016x}"),
        }
    }
}

impl std::error::Error for Igeo7Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geopoint_is_copy_value() {
        let g = GeoPoint::new(38.7223, -9.1393);
        let h = g; // Copy
        assert_eq!(g, h);
        assert_eq!(g.lat, 38.7223);
        assert_eq!(g.lon, -9.1393);
    }

    #[test]
    fn error_displays_and_is_std_error() {
        let e = Igeo7Error::BadTextId("zz".into());
        let _as_err: &dyn std::error::Error = &e;
        assert!(format!("{e}").contains("zz"));
    }
}
