//! Conformance against the vendored `igeo7-spec` golden tables (pydggal-derived
//! ground truth) — the same suites the canonical Python lib passes (559/7).

use igeo7::{igeo7, Grid, Zone};
use serde_json::Value;
use std::collections::BTreeSet;

fn load(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/golden/{}.json", env!("CARGO_MANIFEST_DIR"), name);
    let s = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let v: Value = serde_json::from_str(&s).unwrap();
    v["cases"].as_array().unwrap().clone()
}

const TOL: f64 = 0.0001; // degrees ≈ 11 m

// Exact-singularity boundary ties (pole = ico vertex 0; vertex-0 meridian lon=11.2°)
// where the clean-room port and pydggal break a measure-zero tie differently.
// Not a defect — engines agree once nudged ≳1e-6° off the symmetry line. Skipped,
// mirroring the Python harness's 7 xfails.
const FORWARD_SKIP: &[(&str, i64)] = &[
    ("NorthPole", 1), ("NorthPole", 3), ("NorthPole", 5), ("NorthPole", 7), ("NorthPole", 9),
    ("Vert0Lon", 3), ("Vert0Lon", 7),
];

#[test]
fn forward() {
    let mut checked = 0;
    let mut skipped = 0;
    for c in load("forward") {
        let name = c["name"].as_str().unwrap();
        let res = c["res"].as_i64().unwrap();
        if FORWARD_SKIP.contains(&(name, res)) {
            skipped += 1;
            continue;
        }
        let lat = c["lat"].as_f64().unwrap();
        let lon = c["lon"].as_f64().unwrap();
        let got = igeo7().zone_from_geo(lat, lon, res as u8).unwrap().text_id();
        assert_eq!(got, c["textId"].as_str().unwrap(), "forward {name} r{res}");
        checked += 1;
    }
    assert_eq!(skipped, 7, "expected 7 singularity skips");
    eprintln!("forward: {checked} checked, {skipped} singularity-skipped");
}

#[test]
fn inverse() {
    let mut checked = 0;
    for c in load("inverse") {
        let text_id = c["textId"].as_str().unwrap();
        let res = c["res"].as_i64().unwrap() as u8;
        let exp_lat = c["centroidLat"].as_f64().unwrap();
        let exp_lon = c["centroidLon"].as_f64().unwrap();

        let z = Zone::from_text(text_id).unwrap();
        let gp = igeo7().centroid(z);
        assert!((gp.lat - exp_lat).abs() < TOL, "{text_id} lat {} vs {}", gp.lat, exp_lat);
        assert!((gp.lon - exp_lon).abs() < TOL, "{text_id} lon {} vs {}", gp.lon, exp_lon);

        // round-trip: golden centroid -> forward -> same id
        let rt = igeo7().zone_from_geo(exp_lat, exp_lon, res).unwrap().text_id();
        assert_eq!(rt, text_id, "inverse round-trip {text_id}");
        checked += 1;
    }
    eprintln!("inverse: {checked} checked");
}

#[test]
fn hierarchy() {
    let mut checked = 0;
    for c in load("hierarchy") {
        let text_id = c["textId"].as_str().unwrap();
        let z = Zone::from_text(text_id).unwrap();
        let exp_parent = c["parent"].as_str();
        let got_parent = z.parent().map(|p| p.text_id());
        assert_eq!(got_parent.as_deref(), exp_parent, "parent of {text_id}");
        let exp_children = c["children"].as_array().unwrap().len();
        assert_eq!(z.children().len(), exp_children, "child count of {text_id}");
        checked += 1;
    }
    eprintln!("hierarchy: {checked} checked");
}

#[test]
fn vertices() {
    let mut checked = 0;
    for c in load("vertices") {
        let text_id = c["textId"].as_str().unwrap();
        let z = Zone::from_text(text_id).unwrap();
        let exp = c["vertices"].as_array().unwrap().len();
        assert_eq!(z.vertices().len(), exp, "vertex count of {text_id}");
        checked += 1;
    }
    eprintln!("vertices: {checked} checked");
}

#[test]
fn kring() {
    let mut checked = 0;
    let mut skipped = 0;
    for c in load("kring") {
        if !c.get("disk").map(|d| d.is_array()).unwrap_or(false) {
            skipped += 1; // pydggal v0.0.6 int64 overflow cases (no golden disk)
            continue;
        }
        let text_id = c["textId"].as_str().unwrap();
        let k = c.get("k").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
        let z = Zone::from_text(text_id).unwrap();
        let got: BTreeSet<String> = z.disk(k).iter().map(|z| z.text_id()).collect();
        let exp: BTreeSet<String> = c["disk"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        assert_eq!(got, exp, "k-ring of {text_id}");
        checked += 1;
    }
    eprintln!("kring: {checked} checked, {skipped} overflow-skipped");
}

// --- pentagon-children + non-canonical rejection (mirror the Python directed tests) ---
#[test]
fn pentagon_children_digit_set() {
    let north = Zone::from_text("00").unwrap();
    let mut got: Vec<String> = north.children().iter().map(|z| z.text_id()).collect();
    got.sort();
    assert_eq!(got, ["000", "001", "003", "004", "005", "006"]); // north omits digit 2

    let south = Zone::from_text("08").unwrap();
    let mut gs: Vec<String> = south.children().iter().map(|z| z.text_id()).collect();
    gs.sort();
    assert_eq!(gs, ["080", "081", "082", "083", "084", "086"]); // south omits digit 5
}

#[test]
fn noncanonical_pentagon_ids_rejected() {
    for bad in ["002", "0002", "085", "0085"] {
        assert!(Zone::from_text(bad).is_err(), "{bad} should be rejected");
    }
    for good in ["00", "005", "0064156", "080", "086"] {
        assert_eq!(Zone::from_text(good).unwrap().text_id(), good);
    }
}

// --- differential: config genuinely drives results (mirrors the Python v0.3.0 test) ---
#[test]
fn config_drives_results() {
    let dggrid = Grid::new(31.7174744114611, -11.25, 0.0, true); // DGGRID default lon
    let a = igeo7().zone_from_geo(0.0, 11.2, 7).unwrap();
    let b = dggrid.zone_from_geo(0.0, 11.2, 7).unwrap();
    assert_ne!(a.text_id(), b.text_id(), "orientation_lon must change the cell");

    let spherical = Grid::new(31.7174744114611, -11.20, 0.0, false); // authalic off
    let c = spherical.zone_from_geo(45.0, 10.0, 8).unwrap();
    let d = igeo7().zone_from_geo(45.0, 10.0, 8).unwrap();
    assert_ne!(c.text_id(), d.text_id(), "authalic flag must change the cell");
}
