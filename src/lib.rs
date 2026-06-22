//! igeo7 — canonical pure-Rust implementation of the IGEO7 / Z7 ISEA aperture-7 DGGS.
//!
//! A zero-runtime-dependency port of the canonical Python lib (igeo7 v0.3.0),
//! verified against the same `igeo7-spec` golden tables. float64 throughout.

mod bits;
mod hex7;
mod isea;
mod types;

pub mod grid;
pub mod zone;

pub use grid::{igeo7, Grid};
pub use types::{GeoPoint, Igeo7Error};
pub use zone::Zone;

// --- Minimal C-ABI exports for WASM (size probe + seed for the WASM step) ---
// Exercise the whole library so the optimiser keeps the projection, quantise,
// inverse, vertices and k-ring code paths.
#[cfg(target_arch = "wasm32")]
mod wasm {
    use crate::{igeo7, Zone};

    /// (lat, lon, res) -> Z7 index (0 on error).
    #[no_mangle]
    pub extern "C" fn igeo7_zone_from_geo(lat: f64, lon: f64, res: u32) -> u64 {
        igeo7().zone_from_geo(lat, lon, res as u8).map(|z| z.value()).unwrap_or(0)
    }

    /// Z7 index -> centroid latitude (keeps the inverse path).
    #[no_mangle]
    pub extern "C" fn igeo7_centroid_lat(index: u64) -> f64 {
        match Zone::from_int(index) {
            Ok(z) => igeo7().centroid(z).lat,
            Err(_) => f64::NAN,
        }
    }

    /// Z7 index -> number of vertices (keeps the vertices path).
    #[no_mangle]
    pub extern "C" fn igeo7_vertex_count(index: u64) -> u32 {
        match Zone::from_int(index) {
            Ok(z) => igeo7().vertices(z).len() as u32,
            Err(_) => 0,
        }
    }

    /// Z7 index -> number of k=1 neighbours (keeps the k-ring path).
    #[no_mangle]
    pub extern "C" fn igeo7_neighbor_count(index: u64) -> u32 {
        match Zone::from_int(index) {
            Ok(z) => igeo7().neighbors(z).len() as u32,
            Err(_) => 0,
        }
    }
}
