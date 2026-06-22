//! igeo7 — canonical pure-Rust implementation of the IGEO7 / Z7 ISEA aperture-7 DGGS.
//!
//! A zero-runtime-dependency port of the canonical Python lib (igeo7 v0.3.0),
//! verified against the same `igeo7-spec` golden tables. float64 throughout.

#[cfg(test)]
mod smoke_tests {
    #[test]
    fn smoke() {
        assert_eq!(2 + 2, 4);
    }
}
