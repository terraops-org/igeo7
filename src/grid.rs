//! The IGEO7 grid configuration (port of the Python `grid.py`).

use std::sync::OnceLock;

use crate::bits;
use crate::hex7;
use crate::isea::{self, GridGeometry};
use crate::types::{GeoPoint, Igeo7Error};
use crate::zone::Zone;

const MAX_RES: u8 = 20;

/// An ISEA aperture-7 / Z7 grid configuration.
///
/// The four config fields fully define the orientation + datum handling, mirroring
/// DGGAL's parameterization (`ri5x6.ec`). [`igeo7`] is the one canonical instance;
/// other grids (via [`Grid::new`]) exist for differential testing/experiments.
///
/// Fixed — NOT config (the library's identity): icosahedron base, ISEA projection,
/// aperture-7, hexagonal topology, Z7 indexing, and the WGS84 ellipsoid.
pub struct Grid {
    pub orientation_lat_deg: f64,
    pub orientation_lon_deg: f64,
    pub azimuth_deg: f64,
    pub authalic: bool,
    geom: GridGeometry,
}

fn steps_i64(zone: Zone) -> (i64, Vec<i64>) {
    let (base, dirs) = bits::cell_to_steps(zone.value());
    (base as i64, dirs.iter().map(|&d| d as i64).collect())
}

impl Grid {
    /// Build a grid for the given orientation (degrees) + authalic flag. Computes
    /// the derived icosahedron/authalic geometry once and owns it.
    pub fn new(orientation_lat_deg: f64, orientation_lon_deg: f64, azimuth_deg: f64, authalic: bool) -> Grid {
        let geom = isea::build_geometry(orientation_lat_deg, orientation_lon_deg);
        Grid {
            orientation_lat_deg,
            orientation_lon_deg,
            azimuth_deg,
            authalic,
            geom,
        }
    }

    /// The canonical IGEO7 configuration (defaults).
    pub fn igeo7() -> Grid {
        Grid::new(31.7174744114611, -11.20, 0.0, true)
    }

    pub fn zone_from_geo(&self, lat: f64, lon: f64, res: u8) -> Result<Zone, Igeo7Error> {
        if res > MAX_RES {
            return Err(Igeo7Error::ResolutionOutOfRange(res as i32));
        }
        let (face, x, y) = isea::project_point(&self.geom, self.authalic, self.azimuth_deg, lat, lon);
        let (base, dirs) = hex7::quantize(x, y, face, res as i64);
        Ok(Zone::from_steps(base, &dirs))
    }

    pub fn zone_from_text(&self, text: &str) -> Result<Zone, Igeo7Error> {
        Zone::from_text(text)
    }

    pub fn zone_from_int(&self, value: u64) -> Result<Zone, Igeo7Error> {
        Zone::from_int(value)
    }

    pub fn centroid(&self, zone: Zone) -> GeoPoint {
        let (base, dirs) = steps_i64(zone);
        let (lat, lon) = hex7::centroid(&self.geom, self.authalic, self.azimuth_deg, base, &dirs);
        GeoPoint::new(lat, lon)
    }

    pub fn vertices(&self, zone: Zone) -> Vec<GeoPoint> {
        let (base, dirs) = steps_i64(zone);
        hex7::vertices(&self.geom, self.authalic, self.azimuth_deg, base, &dirs)
            .into_iter()
            .map(|(lat, lon)| GeoPoint::new(lat, lon))
            .collect()
    }

    pub fn neighbors(&self, zone: Zone) -> Vec<Zone> {
        let (base, dirs) = steps_i64(zone);
        hex7::neighbors(&self.geom, self.authalic, self.azimuth_deg, base, &dirs)
            .into_iter()
            .map(|(b, d)| Zone::from_steps(b, &d))
            .collect()
    }

    /// Reference region cover: cells at `res` whose CENTROID lies in the bbox.
    ///
    /// Canonical readable implementation (clarity over speed). Flood-fills via
    /// neighbours from the bbox centre + corners; all geometry against THIS grid.
    /// Assumes the bbox spans ≳ one cell and does not cross the antimeridian or
    /// contain a pole (documented limitation, as in the Python lib).
    pub fn cells_in_bbox(
        &self,
        min_lat: f64,
        min_lon: f64,
        max_lat: f64,
        max_lon: f64,
        res: u8,
    ) -> Result<Vec<Zone>, Igeo7Error> {
        if res > MAX_RES {
            return Err(Igeo7Error::ResolutionOutOfRange(res as i32));
        }
        let in_bbox = |z: Zone| {
            let c = self.centroid(z);
            min_lat <= c.lat && c.lat <= max_lat && min_lon <= c.lon && c.lon <= max_lon
        };
        let seed_pts = [
            ((min_lat + max_lat) / 2.0, (min_lon + max_lon) / 2.0),
            (min_lat, min_lon),
            (min_lat, max_lon),
            (max_lat, min_lon),
            (max_lat, max_lon),
        ];
        let mut seeds: BTreeSet64 = BTreeSet64::new();
        for (la, lo) in seed_pts {
            seeds.insert(self.zone_from_geo(la, lo, res)?.value());
        }
        let mut visited = seeds.clone();
        let mut frontier: Vec<Zone> = seeds.iter().map(|&v| Zone::from_int(v).unwrap()).collect();
        let mut result: BTreeSet64 = BTreeSet64::new();
        while !frontier.is_empty() {
            let mut next = Vec::new();
            for z in &frontier {
                let inside = in_bbox(*z);
                if inside {
                    result.insert(z.value());
                }
                if inside || seeds.contains(&z.value()) {
                    for nb in self.neighbors(*z) {
                        if visited.insert(nb.value()) {
                            next.push(nb);
                        }
                    }
                }
            }
            frontier = next;
        }
        let mut cells: Vec<Zone> = result.iter().map(|&v| Zone::from_int(v).unwrap()).collect();
        cells.sort_by_key(|z| z.text_id());
        Ok(cells)
    }
}

// Small alias to keep the bbox set-typing readable.
type BTreeSet64 = std::collections::BTreeSet<u64>;

static IGEO7_GRID: OnceLock<Grid> = OnceLock::new();

/// The one canonical IGEO7 grid (built once, lazily).
pub fn igeo7() -> &'static Grid {
    IGEO7_GRID.get_or_init(Grid::igeo7)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_lisbon_res5() {
        let z = igeo7().zone_from_geo(38.7223, -9.1393, 5).unwrap();
        assert_eq!(z.text_id(), "0064156");
        assert_eq!(z.resolution(), 5);
        assert!(!z.is_pentagon());
    }

    #[test]
    fn centroid_roundtrips() {
        let z = Zone::from_text("0064156").unwrap();
        let c = igeo7().centroid(z);
        let z2 = igeo7().zone_from_geo(c.lat, c.lon, 5).unwrap();
        assert_eq!(z, z2);
    }

    #[test]
    fn neighbor_counts() {
        let hexagon = igeo7().zone_from_geo(38.7223, -9.1393, 5).unwrap();
        assert_eq!(igeo7().neighbors(hexagon).len(), 6);
        let pentagon = Zone::from_text("00").unwrap();
        assert_eq!(igeo7().neighbors(pentagon).len(), 5);
    }
}
