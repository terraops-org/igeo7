# igeo7-rs

A canonical, **zero-dependency** pure-Rust implementation of the **IGEO7 / Z7**
ISEA aperture-7 Discrete Global Grid System (DGGS) — the equal-area alternative
to H3. A faithful float64 port of the canonical Python lib
([`igeo7-py`](https://github.com/terraops-org/igeo7-py) v0.3.0), verified against
the **same** `igeo7-spec` golden tables (pydggal-derived ground truth).

This is the **"fast"** sibling of the readable Python reference: the same results,
built to compile to a tiny WASM payload for the browser.

## The IGEO7 configuration

IGEO7 is **not** DGGRID's default ISEA7H. Its configuration is the explicit,
named `Grid` (mirroring DGGAL's `ri5x6.ec` parameterization) — the full
orientation triple plus authalic, not buried constants:

```rust
Grid::new(
    31.7174744114611, // orientation_lat_deg — standard ISEA (90 - 58.2825256)
    -11.20,           // orientation_lon_deg — IGEO7 (DGGRID default: 11.25)
    0.0,              // azimuth_deg
    true,             // authalic — WGS84 <-> sphere (Karney 2022)
);
```

`igeo7()` is the one canonical grid; other `Grid`s exist for differential testing.
Anchor: **Lisbon (38.7223, -9.1393) at res 5 → `"0064156"`**.

Fixed (not config — the library's identity): icosahedron base, ISEA projection,
aperture-7, hexagonal topology, Z7 indexing, WGS84 ellipsoid.

## Usage

```rust
use igeo7::{igeo7, Zone};

let z = igeo7().zone_from_geo(38.7223, -9.1393, 5).unwrap(); // Zone("0064156")
assert_eq!(z.text_id(), "0064156");

z.resolution();        // 5
z.is_pentagon();       // false
z.parent();            // Some(Zone("006415"))
z.children();          // 7 hexagon children (6 for pentagons)
igeo7().centroid(z);   // GeoPoint { lat, lon }
igeo7().vertices(z);   // 6 GeoPoints (5 for pentagons)
igeo7().neighbors(z);  // k=1 ring (6, or 5 for pentagons)
z.disk(1);             // sorted Vec incl. origin + neighbours

Zone::from_text("0064156").unwrap();   // parse a Z7 text id
```

## Conformance

`cargo test` runs the golden conformance suites against the vendored
`tests/golden/*.json` — the same ground truth the Python lib passes:

| suite | checked | notes |
|---|---:|---|
| forward (geo→Z7) | 147 | + 7 exact-singularity skips (pole / vertex-0 meridian) |
| inverse (centroid + round-trip) | 139 | within 1e-4° |
| hierarchy (parent + child count) | 104 | |
| vertices (count) | 100 | |
| k-ring (disk set) | 69 | + 22 skipped (pydggal v0.0.6 int64 overflow) |

**559 checked, identical to the canonical Python lib.** The 7 singularity skips
are measure-zero boundary ties where the clean-room port and pydggal break a tie
differently (they agree once nudged ≳1e-6° off the symmetry line) — not a defect.

## WASM

The lib compiles to `wasm32-unknown-unknown` with C-ABI exports
(`#[cfg(target_arch = "wasm32")]` in `src/lib.rs`):

```bash
# RUSTFLAGS= neutralises any global native-only rustflags (e.g. target-cpu, -fuse-ld)
# that would break the wasm link.
RUSTFLAGS= cargo build --release --target wasm32-unknown-unknown
```

Single-grid (IGEO7/Z7-only) payload: **~79 KB raw / ~32 KB gzipped** — the cost of
shipping *only* what an IGEO7/Z7 explorer needs. (This is **not** a comparison
against DGGAL's webdggrid, which is a larger, different scope: a whole family of
grids, projections and full OGC DGGS operations.)

## Build & test

```bash
cargo test                  # lib unit tests + golden conformance (zero runtime deps)
```

- Edition 2021, toolchain pinned to **1.89.0** (`rust-toolchain.toml`).
- Runtime dependencies: **none** (pure `std`). Dev-only: `serde_json` (golden parsing).

## License

MIT.
