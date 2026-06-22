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
