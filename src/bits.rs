//! Z7 cell index bit layout (port of the Python `_bits.py`).
//!
//! A Z7 index is a 64-bit unsigned integer: 4-bit base cell (bits 63-60) then
//! 20 direction digits of 3 bits each (0-6; 7 = unused padding beyond the
//! resolution). Resolution is implicit — the first digit-7 marks the end.
//! Pure integer ops; no projection.

pub const Z7_MAX_RESOLUTION: u8 = 20;
pub const DEFAULT_Z7_INDEX: u64 = 0x0FFF_FFFF_FFFF_FFFF; // base 0, all 20 digits = 7

pub fn direction_offset(res: u8) -> u32 {
    (20 - res as u32) * 3
}

pub fn get_base_cell(bits: u64) -> u8 {
    ((bits >> 60) & 0xF) as u8
}

pub fn set_base_cell(bits: u64, cell: u8) -> u64 {
    (bits & !(0xFu64 << 60)) | ((cell as u64) << 60)
}

pub fn get_direction(bits: u64, res: u8) -> u8 {
    ((bits >> direction_offset(res)) & 0x7) as u8
}

pub fn set_direction(bits: u64, res: u8, direction: u8) -> u64 {
    let off = direction_offset(res);
    (bits & !(0x7u64 << off)) | ((direction as u64) << off)
}

/// Resolution = number of leading non-7 direction digits (0..=20).
pub fn get_resolution(bits: u64) -> u8 {
    for res in 1..=Z7_MAX_RESOLUTION {
        if get_direction(bits, res) == 7 {
            return res - 1;
        }
    }
    Z7_MAX_RESOLUTION
}

pub fn cell_to_steps(bits: u64) -> (u8, Vec<u8>) {
    let base = get_base_cell(bits);
    let res = get_resolution(bits);
    let dirs = (1..=res).map(|r| get_direction(bits, r)).collect();
    (base, dirs)
}

pub fn steps_to_cell(base_cell: u8, directions: &[u8]) -> u64 {
    let mut bits = set_base_cell(DEFAULT_Z7_INDEX, base_cell);
    for (i, &d) in directions.iter().enumerate() {
        bits = set_direction(bits, (i + 1) as u8, d);
    }
    bits
}

/// A pentagon iff all direction digits are 0 (the centre-child path).
pub fn is_pentagon(bits: u64) -> bool {
    let res = get_resolution(bits);
    if res == 0 {
        return true;
    }
    (1..=res).all(|r| get_direction(bits, r) == 0)
}

/// Parent (one resolution lower), or `None` for resolution 0.
pub fn get_parent(bits: u64) -> Option<u64> {
    let res = get_resolution(bits);
    if res == 0 {
        None
    } else {
        Some(set_direction(bits, res, 7))
    }
}

/// 6 children for pentagons, 7 for hexagons.
pub fn num_children(bits: u64) -> u8 {
    if is_pentagon(bits) {
        6
    } else {
        7
    }
}

/// Structural validity: base 0-11, used digits 0-6, padding-beyond-resolution = 7.
pub fn validate_cell(bits: u64) -> bool {
    if get_base_cell(bits) > 11 {
        return false;
    }
    let res = get_resolution(bits);
    for r in 1..=res {
        if get_direction(bits, r) > 6 {
            return false;
        }
    }
    for r in (res + 1)..=Z7_MAX_RESOLUTION {
        if get_direction(bits, r) != 7 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_steps() {
        let z = steps_to_cell(3, &[6, 5, 3, 1]);
        assert_eq!(cell_to_steps(z), (3, vec![6, 5, 3, 1]));
        assert_eq!(get_resolution(z), 4);
        assert_eq!(get_base_cell(z), 3);
    }

    #[test]
    fn pentagon_is_all_zero_path() {
        assert!(is_pentagon(steps_to_cell(0, &[0, 0, 0])));
        assert!(!is_pentagon(steps_to_cell(0, &[6, 4, 1])));
    }

    #[test]
    fn children_count() {
        assert_eq!(num_children(steps_to_cell(0, &[0, 0, 0])), 6); // pentagon
        assert_eq!(num_children(steps_to_cell(0, &[6, 4, 1])), 7); // hexagon
    }

    #[test]
    fn parent_drops_last_digit() {
        let z = steps_to_cell(0, &[6, 4, 1, 5]);
        assert_eq!(cell_to_steps(get_parent(z).unwrap()), (0, vec![6, 4, 1]));
        assert_eq!(get_parent(steps_to_cell(0, &[])), None);
    }
}
