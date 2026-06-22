//! Aperture-7 hex quantisation + I7H->Z7 conversion (port of the Python `hex7.py`).
//!
//! Pipeline: 5x6 coords -> I7H zone (`from_centroid`) -> Z7 (`from_7h`) -> base+dirs.
//! Geometry (centroid/vertices/neighbours) routes back through `isea` with a grid.
//! float64; JS `Math.round` is replicated as `jsround` = `(x + 0.5).floor()`.

use crate::isea::{self, GridGeometry};

// --- Mapping tables (DGGAL RI7H_Z7.ec) ---
const C_MAP: [i64; 7] = [0, 3, 1, 5, 4, 6, 2];
const INV_C_MAP: [i64; 7] = [0, 2, 6, 1, 4, 3, 5];
const ROOT_MAP: [i64; 12] = [1, 6, 2, 7, 3, 8, 4, 9, 5, 10, 0, 11];
const INV_ROOT_MAP: [i64; 12] = [10, 0, 2, 4, 6, 8, 1, 3, 5, 7, 9, 11];

const POW7: [i64; 11] = [1, 7, 49, 343, 2401, 16807, 117649, 823543, 5764801, 40353607, 282475249];

fn pow7(n: i64) -> i64 {
    if (n as usize) < POW7.len() {
        POW7[n as usize]
    } else {
        7_i64.pow(n as u32)
    }
}

fn jsround(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

/// I7H zone: level = 2*l49r + (sub_hex > 0).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Z5x6 {
    pub l49r: i64,
    pub root: i64,
    pub row: i64,
    pub col: i64,
    pub sub_hex: i64,
}

fn z(l49r: i64, root: i64, row: i64, col: i64, sub_hex: i64) -> Z5x6 {
    Z5x6 { l49r, root, row, col, sub_hex }
}

fn zone_level(zn: Z5x6) -> i64 {
    2 * zn.l49r + if zn.sub_hex > 0 { 1 } else { 0 }
}

fn zone_npoints(zn: Z5x6) -> i64 {
    if zn.sub_hex > 1 {
        6
    } else if zn.row == 0 && zn.col == 0 {
        5
    } else {
        6
    }
}

fn zone_eq(a: Option<Z5x6>, b: Option<Z5x6>) -> bool {
    a == b
}

fn zone_is_edge_hex(zn: Z5x6) -> bool {
    if zone_npoints(zn) != 6 {
        return false;
    }
    if zn.sub_hex != 0 {
        return false;
    }
    if zn.root & 1 != 0 {
        zn.col == 0
    } else {
        zn.row == 0
    }
}

fn canonicalize5x6(cx: f64, cy: f64) -> (f64, f64) {
    let mut x = cx;
    let mut y = cy;
    if (x - y - 1.0).abs() < 1e-10 {
        return (x, y);
    }
    if (y - x - 2.0).abs() < 1e-10 {
        return (x, y);
    }
    if y < -1e-11 && x > -1e-11 {
        x -= y;
        y = 0.0;
    } else if (x + 1e-11).floor() > (y + 1e-11).floor() {
        let iy = (y + 1e-11).floor().min(5.0);
        x += iy + 1.0 - y;
        y = iy + 1.0;
    } else if (y + 1e-11).floor() - (x + 1e-11).floor() > 1.0 {
        let ix = (x + 1e-11).floor().min(4.0);
        y += ix + 1.0 - x;
        x = ix + 1.0;
    } else if x < -1e-11 || y < -1e-11 {
        x += 5.0;
        y += 5.0;
    }
    (x, y)
}

fn point_line_side(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let dx = bx - ax;
    let dy = by - ay;
    dy * (px - ax) - dx * (py - ay)
}

fn move5x6_vertex(cx: f64, cy: f64, dx: f64, dy: f64) -> (f64, f64) {
    let mut vx = cx + dx;
    let mut vy = cy + dy;
    let icx = (cx + 1e-11).floor();
    let icy = (cy + 1e-11).floor();
    let sgn_dx = if dx > 0.0 { 1.0 } else if dx < 0.0 { -1.0 } else { 1.0 };
    let sgn_dy = if dy > 0.0 { 1.0 } else if dy < 0.0 { -1.0 } else { 1.0 };
    let ivx = (cx + dx - sgn_dx * 1e-11).floor();
    let ivy = (cy + dy - sgn_dy * 1e-11).floor();

    if (((ivx != icx) && (vy - ivy).abs() > 1e-11) || ((ivy != icy) && (vx - ivx).abs() > 1e-11))
        && (ivy - ivx > 1.0 || ivy < ivx)
    {
        let fcx = cx - icx;
        let fcy = cy - icy;
        if ivx < icx {
            vx = icx - fcy + dx - dy;
            vy = icy + dx;
        } else if ivx > icx {
            vx = icx - fcy + dx - dy;
            vy = icy + dx;
        } else if ivy < icy {
            vx = icx + dy;
            vy = icy - fcx - dx + dy;
        } else if ivy > icy {
            vx = icx + dy;
            vy = icy - fcx - dx + dy;
        }
    }
    (vx, vy)
}

fn rotate5x6_offset(dx: f64, dy: f64, clockwise: bool) -> (f64, f64) {
    if clockwise {
        (dx - dy, dx)
    } else {
        (dy, dy - dx)
    }
}

struct Crossing {
    i_src: (f64, f64),
    i_dst: (f64, f64),
    in_north: bool,
}

fn crosses5x6_interruption_v2(c_in_x: f64, c_in_y: f64, dx: f64, dy: f64) -> Option<Crossing> {
    let mut cx0 = c_in_x;
    let mut cy0 = c_in_y;
    if cx0 < 0.0 && cy0 < 1.0 + 1e-11 {
        cx0 += 5.0;
        cy0 += 5.0;
    }

    let mut cdx = cx0;
    let mut cdy = cy0;
    let north = cdx - cdy - 1e-11 > 0.0;
    if north {
        cdx -= 1e-11;
        cdy += 1e-11;
    } else {
        cdx += 1e-11;
        cdy -= 1e-11;
    }

    if cdx < 0.0 && cdy < 1.0 + 1e-11 {
        cdx += 5.0;
        cdy += 5.0;
        cx0 += 5.0;
        cy0 += 5.0;
    }
    if cdx > 5.0 && cdy > 5.0 - 1e-11 {
        cdx -= 5.0;
        cdy -= 5.0;
        cx0 -= 5.0;
        cy0 -= 5.0;
    }

    let icx = cdx.floor();
    let icy = cdy.floor();

    let mut px = if dx < 0.0 { (icx - cx0).max(dx) } else { (icx + 1.0 - cx0).min(dx) };
    let mut py = if dy < 0.0 { (icy - cy0).max(dy) } else { (icy + 1.0 - cy0).min(dy) };

    if dx != 0.0 && dy != 0.0 {
        let pkx = px / dx;
        let pky = py / dy;
        if pkx < pky {
            py = pkx * dy;
        } else if pky < pkx {
            px = pky * dx;
        }
    }

    cx0 += px;
    cy0 += py;

    if (dx - px).abs() < 1e-11 && (dy - py).abs() < 1e-11 {
        return None;
    }

    let sgn_dx = if dx > 0.0 { 1.0 } else if dx < 0.0 { -1.0 } else { 1.0 };
    let sgn_dy = if dy > 0.0 { 1.0 } else if dy < 0.0 { -1.0 } else { 1.0 };
    let nx = (cx0 + 1e-11 * sgn_dx).floor();
    let ny = (cy0 + 1e-11 * sgn_dy).floor();

    if (nx != icx || ny != icy)
        && (nx > icx || (dx - px).abs() > 1e-11 || (dy - py).abs() > 1e-11)
    {
        let root = (icx + icy) as i64;
        let mut i_src: Option<(f64, f64)> = None;
        let mut i_dst = (0.0, 0.0);
        let mut in_north = false;

        if root & 1 == 0 {
            // North rhombus
            if ny == icy && nx == icx + 1.0 {
                let iy = (cx0 - 1.0 + 1e-11).floor();
                i_src = Some((cx0, cy0));
                i_dst = (iy + 2.0 - (cy0 - iy), cx0);
                in_north = true;
            } else if nx == icx && ny == icy - 1.0 {
                let ix = (cy0 + 1e-11).floor();
                i_src = Some((cx0, cy0));
                i_dst = (cy0, ix - (cx0 - ix));
                in_north = true;
            }
        } else {
            // South rhombus
            if nx == icx && ny == icy + 1.0 {
                let ix = (cy0 - 2.0 + 1e-11).floor();
                i_src = Some((cx0, cy0));
                i_dst = (cy0 - 1.0, ix + 3.0 - (cx0 - ix));
                in_north = false;
            } else if ny == icy && nx == icx - 1.0 {
                let iy = (cx0 + 1.0 + 1e-11).floor();
                i_src = Some((cx0, cy0));
                i_dst = (iy - 1.0 - (cy0 - iy), cx0 + 1.0);
                in_north = false;
            }
        }

        if let Some(src) = i_src {
            if i_dst.0 < 0.0 && i_dst.1 < 1.0 + 1e-11 {
                i_dst.0 += 5.0;
                i_dst.1 += 5.0;
            }
            return Some(Crossing { i_src: src, i_dst, in_north });
        }
    }
    None
}

fn add_non_polar_base_vertices(cx: f64, cy: f64, n_points: i64, v: &[(f64, f64); 6]) -> Vec<(f64, f64)> {
    let mut start = 0usize;
    for i in 0..6 {
        let tx = cx + v[i].0;
        let ty = cy + v[i].1;
        let itx = (tx + 1e-11).floor();
        if !(ty - itx > 2.0 || ty < itx) {
            start = i;
            break;
        }
    }

    let mut point = (cx + v[start].0, cy + v[start].1);
    let prev = (start + 5) % 6;
    let mut dir = (point.0 - (cx + v[prev].0), point.1 - (cy + v[prev].1));

    let mut vertices: Vec<(f64, f64)> = Vec::new();
    for i in start..(start + n_points as usize) {
        dir = rotate5x6_offset(dir.0, dir.1, false); // 60 CCW
        let n = (point.0 + dir.0, point.1 + dir.1);

        let mut p = (point.0, point.1);
        if p.0 > 5.0 && p.1 > 5.0 {
            p.0 -= 5.0;
            p.1 -= 5.0;
        }
        if p.0 < 0.0 || p.1 < 0.0 {
            p.0 += 5.0;
            p.1 += 5.0;
        }

        if let Some(cross) = crosses5x6_interruption_v2(p.0, p.1, dir.0, dir.1) {
            let crossing_left = if cross.in_north {
                cross.i_dst.0 < cross.i_src.0
            } else {
                cross.i_dst.0 > cross.i_src.0
            };
            let rem_dx = dir.0 - (cross.i_src.0 - p.0);
            let rem_dy = dir.1 - (cross.i_src.1 - p.1);
            let (rdx, rdy) = rotate5x6_offset(rem_dx, rem_dy, !crossing_left);
            let new_n = (cross.i_dst.0 + rdx, cross.i_dst.1 + rdy);
            dir = rotate5x6_offset(dir.0, dir.1, !crossing_left);
            vertices.push(point);
            point = new_n;
        } else {
            if i < start + n_points as usize {
                vertices.push(point);
            }
            point = n;
        }
    }
    vertices
}

// --- hex vertex offsets ---
const EVEN_HEX_A: f64 = 7.0 / 3.0;
const EVEN_HEX_B: f64 = 14.0 / 3.0;
const ODD_HEX_A: f64 = 4.0 / 3.0;
const ODD_HEX_B: f64 = 5.0 / 3.0;
const ODD_HEX_C: f64 = 1.0 / 3.0;

const EVEN_HEX_VERTS: [(f64, f64); 6] = [
    (-EVEN_HEX_A, -EVEN_HEX_B), (-EVEN_HEX_B, -EVEN_HEX_A), (-EVEN_HEX_A, EVEN_HEX_A),
    (EVEN_HEX_A, EVEN_HEX_B), (EVEN_HEX_B, EVEN_HEX_A), (EVEN_HEX_A, -EVEN_HEX_A),
];
const ODD_HEX_VERTS: [(f64, f64); 6] = [
    (-ODD_HEX_A, -ODD_HEX_B), (-ODD_HEX_B, -ODD_HEX_C), (-ODD_HEX_C, ODD_HEX_A),
    (ODD_HEX_A, ODD_HEX_B), (ODD_HEX_B, ODD_HEX_C), (ODD_HEX_C, -ODD_HEX_A),
];

fn zone_centroid(zn: Z5x6) -> (f64, f64) {
    let l49r = zn.l49r;
    let p = pow7(l49r) as f64;
    let oop = 1.0 / p;
    let root = zn.root;
    let mut vx;
    let mut vy;

    if root == 0xA {
        vx = 1.0;
        vy = 0.0;
        if zn.sub_hex > 1 {
            vx += (zn.sub_hex - 2) as f64 - 2.0 * oop / 7.0;
            vy += (zn.sub_hex - 2) as f64 + 1.0 * oop / 7.0;
        }
    } else if root == 0xB {
        vx = 4.0;
        vy = 6.0;
        if zn.sub_hex > 1 {
            vx -= (zn.sub_hex - 2) as f64 - 2.0 * oop / 7.0;
            vy -= (zn.sub_hex - 2) as f64 + 1.0 * oop / 7.0;
        }
    } else {
        let cx = (root >> 1) as f64;
        let cy = cx + (root & 1) as f64;
        vx = cx + zn.col as f64 * oop;
        vy = cy + zn.row as f64 * oop;
    }

    if zn.sub_hex != 0 && root < 10 {
        let mut sh = zn.sub_hex;
        let south = root & 1 != 0;
        if zn.row == 0 && zn.col == 0 && south && sh >= 4 {
            sh += 1;
        } else if sh >= 2 {
            let parent_z = z(zn.l49r, zn.root, zn.row, zn.col, 0);
            if zone_is_edge_hex(parent_z) {
                sh = (sh + if south { -1 } else { 3 }).rem_euclid(6) + 2;
            }
        }

        let oop_div7 = oop / 7.0;
        let (ddx, ddy) = match sh {
            2 => (-1.0 * oop_div7, -3.0 * oop_div7),
            3 => (-3.0 * oop_div7, -2.0 * oop_div7),
            4 => (-2.0 * oop_div7, 1.0 * oop_div7),
            5 => (1.0 * oop_div7, 3.0 * oop_div7),
            6 => (3.0 * oop_div7, 2.0 * oop_div7),
            7 => (2.0 * oop_div7, -1.0 * oop_div7),
            _ => (0.0, 0.0),
        };
        if sh != 1 {
            let (nx, ny) = move5x6_vertex(vx, vy, ddx, ddy);
            vx = nx;
            vy = ny;
        }
    }

    if vy.abs() < 1e-6 {
        vy = 0.0;
    } else if (vx - 5.0).abs() < 1e-6 {
        vx = 5.0;
    }
    if vx > 5.0 - 1e-6 || vy > 6.0 + 1e-6 {
        vx -= 5.0;
        vy -= 5.0;
    }
    if vx < -1e-6 {
        vx += 5.0;
        vy += 5.0;
    }
    (vx, vy)
}

fn calc_candidate_parent(l49r: i64, root: i64, row: i64, col: i64, add_col: i64, add_row: i64) -> Option<Z5x6> {
    let p = pow7(l49r);
    let mut r = root;
    let mut c = col + add_col;
    let mut rw = row + add_row;
    let mut south = r & 1 != 0;

    if c == p && rw < p && !south {
        c = p - rw;
        rw = 0;
        r += 2;
    } else if rw == p && c < p && south {
        rw = p - c;
        c = 0;
        r += 2;
    } else if rw < 0 && c < 0 {
        rw += p;
        c += p;
        r -= 2;
    } else if rw < 0 {
        rw += p;
        r -= 1;
    } else if c < 0 {
        c += p;
        r -= 1;
    } else if c >= p && rw >= p {
        rw -= p;
        c -= p;
        r += 2;
    } else if rw >= p {
        rw -= p;
        r += 1;
    } else if c >= p {
        c -= p;
        r += 1;
    }
    if r < 0 {
        r += 10;
    } else if r > 9 {
        r -= 10;
    }

    south = r & 1 != 0;
    if !south && rw == 0 && c == p {
        return Some(z(l49r, 0xA, 0, 0, 0));
    }
    if south && rw == p && c == 0 {
        return Some(z(l49r, 0xB, 0, 0, 0));
    }
    if rw < 0 || rw >= p || c < 0 || c >= p {
        return None;
    }
    Some(z(l49r, r, rw, c, 0))
}

struct CcResult {
    root: i64,
    row: i64,
    col: i64,
    cp: i64,
}

fn get_odd_level_centroid_child_root_row_col(zn: Z5x6) -> Option<CcResult> {
    let p = pow7(zn.l49r);
    let cp = p * 7;
    let root = zn.root;

    if root == 0xA {
        if zn.sub_hex == 1 {
            return Some(CcResult { root: 0xA, row: 0, col: 0, cp });
        }
        return Some(CcResult { root: 2 * (zn.sub_hex - 2), row: 1, col: cp - 2, cp });
    }
    if root == 0xB {
        if zn.sub_hex == 1 {
            return Some(CcResult { root: 0xB, row: 0, col: 0, cp });
        }
        return Some(CcResult { root: 9 - 2 * (zn.sub_hex - 2), row: cp - 1, col: 2, cp });
    }

    let mut sh = zn.sub_hex;
    let mut c_rhombus = root;
    let south = c_rhombus & 1 != 0;
    let mut row = 7 * zn.row;
    let mut col = 7 * zn.col;

    if zn.row == 0 && zn.col == 0 && south && sh >= 4 {
        sh += 1;
    } else if sh >= 2 {
        let parent_z = z(zn.l49r, zn.root, zn.row, zn.col, 0);
        if zone_is_edge_hex(parent_z) {
            sh = (sh + if south { -1 } else { 3 }).rem_euclid(6) + 2;
        }
    }

    match sh {
        2 => { row -= 3; col -= 1; }
        3 => { row -= 2; col -= 3; }
        4 => { row += 1; col -= 2; }
        5 => { row += 3; col += 1; }
        6 => { row += 2; col += 3; }
        7 => { row -= 1; col += 2; }
        _ => {}
    }

    if col == cp && row < cp && !south {
        col = cp - row;
        row = 0;
        c_rhombus += 2;
    } else if row == cp && col < cp && south {
        row = cp - col;
        col = 0;
        c_rhombus += 2;
    } else if col > 0 && col < cp && row < 0 && !south {
        let ncol = cp + row;
        let nrow = cp - col;
        col = ncol;
        row += nrow;
        c_rhombus -= 2;
    } else if row > 0 && row < cp && col < 0 && south {
        let nrow = cp + col;
        let ncol = cp - row;
        row = nrow;
        col += ncol;
        c_rhombus -= 2;
    }

    if row < 0 && col < 0 {
        row += cp;
        col += cp;
        c_rhombus -= 2;
    } else if row < 0 {
        row += cp;
        c_rhombus -= 1;
    } else if col < 0 {
        col += cp;
        c_rhombus -= 1;
    } else if col >= cp && row >= cp {
        row -= cp;
        col -= cp;
        c_rhombus += 2;
    } else if row >= cp {
        row -= cp;
        c_rhombus += 1;
    } else if col >= cp {
        col -= cp;
        c_rhombus += 1;
    }

    if c_rhombus < 0 {
        c_rhombus += 10;
    } else if c_rhombus > 9 {
        c_rhombus -= 10;
    }

    if row >= 0 && col >= 0 && row < cp && col < cp {
        return Some(CcResult { root: c_rhombus, row, col, cp });
    }
    None
}

fn get_primary_children(zn: Z5x6) -> Vec<Z5x6> {
    let (l49r, root, z_row, z_col, sub_hex) = (zn.l49r, zn.root, zn.row, zn.col, zn.sub_hex);
    if l49r > 9 || (l49r == 9 && sub_hex != 0) {
        return Vec::new();
    }

    if sub_hex == 0 {
        let mut children: Vec<Z5x6> = (1..=6).map(|sh| z(l49r, root, z_row, z_col, sh)).collect();
        if z_row != 0 || z_col != 0 {
            children.push(z(l49r, root, z_row, z_col, 7));
        }
        return children;
    }

    let cc = match get_odd_level_centroid_child_root_row_col(zn) {
        Some(cc) => cc,
        None => return Vec::new(),
    };
    let (c_root, crow, ccol, cp) = (cc.root, cc.row, cc.col, cc.cp);
    let mut children = vec![z(l49r + 1, c_root, crow, ccol, 0)];

    if c_root == 0xA {
        for i in 0..5 {
            children.push(z(l49r + 1, 2 * i, 0, cp - 1, 0));
        }
    } else if c_root == 0xB {
        for i in 0..5 {
            children.push(z(l49r + 1, 9 - 2 * i, cp - 1, 0, 0));
        }
    } else {
        let n_points = zone_npoints(zn);
        let south = c_root & 1 != 0;
        let c_offsets = [[-1, 0], [-1, -1], [0, -1], [1, 0], [1, 1], [0, 1]];

        let mut edge_hex_fix = false;
        if n_points == 6 && sub_hex == 1 {
            let parent_z = z(l49r, root, z_row, z_col, 0);
            if zone_is_edge_hex(parent_z) {
                edge_hex_fix = true;
            }
        }

        for i in 0..6i64 {
            let ii = if edge_hex_fix {
                ((i + if south { 1 } else { 5 }) % 6) as usize
            } else {
                i as usize
            };

            if n_points == 5 {
                if south && i == 2 {
                    continue;
                }
                if !south && i == 0 {
                    continue;
                }
            }

            let mut row = crow + c_offsets[ii][0];
            let mut col = ccol + c_offsets[ii][1];
            let mut c_rhombus = c_root;

            if col == cp && row < cp && !south {
                col = cp - row;
                row = 0;
                c_rhombus += 2;
            } else if row == cp && col < cp && south {
                row = cp - col;
                col = 0;
                c_rhombus += 2;
            } else if col > 0 && col < cp && row < 0 && !south {
                let ncol = cp + row;
                let nrow = cp - col;
                col = ncol;
                row += nrow;
                c_rhombus -= 2;
            } else if row > 0 && row < cp && col < 0 && south {
                let nrow = cp + col;
                let ncol = cp - row;
                row = nrow;
                col += ncol;
                c_rhombus -= 2;
            } else if row < 0 && col < 0 {
                row += cp;
                col += cp;
                c_rhombus -= 2;
            } else if row < 0 {
                row += cp;
                c_rhombus -= 1;
            } else if col < 0 {
                col += cp;
                c_rhombus -= 1;
            } else if col >= cp && row >= cp {
                row -= cp;
                col -= cp;
                c_rhombus += 2;
            } else if row >= cp {
                row -= cp;
                c_rhombus += 1;
            } else if col >= cp {
                col -= cp;
                c_rhombus += 1;
            }

            if c_rhombus < 0 {
                c_rhombus += 10;
            } else if c_rhombus > 9 {
                c_rhombus -= 10;
            }

            if row >= 0 && col >= 0 && row < cp && col < cp {
                children.push(z(l49r + 1, c_rhombus, row, col, 0));
            }
        }
    }
    children
}

fn contains_point(zn: Z5x6, vx: f64, vy: f64) -> bool {
    let c = zone_centroid(zn);
    let level = zone_level(zn);
    let p = pow7((level as f64 / 2.0).floor() as i64) as f64;
    let oonp = 1.0 / (7.0 * p);
    let is_odd = level & 1 != 0;
    let hex_verts = if is_odd { &ODD_HEX_VERTS } else { &EVEN_HEX_VERTS };
    let n_pts = zone_npoints(zn) as usize;

    let mut poly: Vec<(f64, f64)> = Vec::with_capacity(n_pts);
    for i in 0..n_pts {
        let vi = if i < hex_verts.len() { i } else { 0 };
        let px = c.0 + hex_verts[vi].0 * oonp;
        let py = c.1 + hex_verts[vi].1 * oonp;
        poly.push((px, py));
    }

    let mut tvx = vx;
    let mut tvy = vy;
    if (tvx - c.0).abs() > 3.0 || (tvy - c.1).abs() > 3.0 {
        if tvx > c.0 + 3.0 {
            tvx -= 5.0;
            tvy -= 5.0;
        } else if tvx < c.0 - 3.0 {
            tvx += 5.0;
            tvy += 5.0;
        }
    }

    let np = poly.len();
    for i in 0..np {
        let jj = (i + 1) % np;
        let (mut ax, mut ay) = poly[i];
        let (mut bx, mut by) = poly[jj];
        if (ax - tvx).abs() > 3.0 {
            if ax > 3.0 && ay > 3.0 {
                ax -= 5.0;
                ay -= 5.0;
            } else {
                ax += 5.0;
                ay += 5.0;
            }
        }
        if (bx - tvx).abs() > 3.0 {
            if bx > 3.0 && by > 3.0 {
                bx -= 5.0;
                by -= 5.0;
            } else {
                bx += 5.0;
                by += 5.0;
            }
        }
        let dx = bx - ax;
        let dy = by - ay;
        let side = dy * (tvx - ax) - dx * (tvy - ay);
        if side < -1e-11 {
            return false;
        }
    }
    true
}

fn from_even_level_primary_child(child: Z5x6) -> Option<Z5x6> {
    let l49r = child.l49r - 1;
    if child.sub_hex != 0 || l49r < 0 {
        return None;
    }

    let (cx, cy) = zone_centroid(child);
    let mut x = cx;
    let mut y = cy;
    let p = pow7(l49r);
    let oop = 1.0 / p as f64;

    if (x - y - 1.0).abs() < 1e-10 {
    } else if (y - x - 2.0).abs() < 1e-10 {
    } else if y < -1e-11 && x > -1e-11 {
        x -= y;
        y = 0.0;
    } else if (x + 1e-11).floor() > (y + 1e-11).floor() {
        let iy = (y + 1e-11).floor().min(5.0);
        x += iy + 1.0 - y;
        y = iy + 1.0;
    } else if (y + 1e-11).floor() - (x + 1e-11).floor() > 1.0 {
        let ix = (x + 1e-11).floor().min(4.0);
        y += ix + 1.0 - x;
        x = ix + 1.0;
    } else if x < -1e-11 || y < -1e-11 {
        x += 5.0;
        y += 5.0;
    }

    if x > 5.0 - 1e-11 && y > 5.0 - 1e-11 && x + y > 10.0 - oop - 1e-11 {
        x -= 5.0;
        y -= 5.0;
    }

    let ix = (x + 1e-11).floor().min(4.0) as i64;
    let iy = (y + 1e-11).floor().min(5.0) as i64;
    let root = ix + iy;
    let fx = x - ix as f64;
    let fy = y - iy as f64;
    let col = jsround(fx * p as f64).max(0);
    let row = jsround(fy * p as f64).max(0);
    let south = y - x - 1e-11 > 1.0;
    let north = x - y - 1e-11 > 0.0;
    let north_pole = north && (x - y - 1.0).abs() < 1e-11;
    let south_pole = south && (y - x - 2.0).abs() < 1e-11;

    if north_pole {
        return Some(z(l49r, 0xA, 0, 0, 1));
    }
    if south_pole {
        return Some(z(l49r, 0xB, 0, 0, 1));
    }

    let mut candidates: [Option<Z5x6>; 7] = [None; 7];
    if north && row == 0 && col == p {
        candidates[0] = Some(z(l49r, 0xA, 0, 0, 0));
    } else if south && row == p && col == 0 {
        candidates[0] = Some(z(l49r, 0xB, 0, 0, 0));
    } else {
        candidates[0] = calc_candidate_parent(l49r, root, row, col, 0, 0);
    }
    candidates[1] = calc_candidate_parent(l49r, root, row, col, 0, -1);
    candidates[2] = calc_candidate_parent(l49r, root, row, col, 0, 1);
    candidates[3] = calc_candidate_parent(l49r, root, row, col, 1, 0);
    candidates[4] = calc_candidate_parent(l49r, root, row, col, -1, 0);
    candidates[5] = calc_candidate_parent(l49r, root, row, col, -1, -1);
    candidates[6] = calc_candidate_parent(l49r, root, row, col, 1, 1);

    for cand in candidates.into_iter().flatten() {
        for ch in get_primary_children(cand) {
            for gch in get_primary_children(ch) {
                if zone_eq(Some(gch), Some(child)) {
                    return Some(ch);
                }
            }
        }
    }
    None
}

fn get_parent0(zn: Z5x6) -> Option<Z5x6> {
    if zn.sub_hex > 0 {
        return Some(z(zn.l49r, zn.root, zn.row, zn.col, 0));
    }
    let level = zone_level(zn);
    if level == 0 {
        return None;
    }
    from_even_level_primary_child(zn)
}

fn from_centroid(level: i64, cx: f64, cy: f64) -> Z5x6 {
    let l49r = (level as f64 / 2.0).floor() as i64;
    let p = pow7(l49r);
    let oop = 1.0 / p as f64;

    let (mut x, mut y) = canonicalize5x6(cx, cy);

    if x > 5.0 - 1e-11 && y > 5.0 - 1e-11 && x + y > 10.0 - oop - 1e-11 {
        x -= 5.0;
        y -= 5.0;
    }

    let ix = (x + 1e-11).floor().min(4.0) as i64;
    let iy = (y + 1e-11).floor().min(5.0) as i64;
    let mut root = ix + iy;
    let fx = x - ix as f64;
    let fy = y - iy as f64;
    let mut col = jsround(fx * p as f64).max(0);
    let mut row = jsround(fy * p as f64).max(0);
    let dx = fx * p as f64 + 0.5 - col as f64;
    let dy = fy * p as f64 + 0.5 - row as f64;
    let south_rhombus = root & 1 != 0;
    let south = y - x - 1e-11 > 1.0;
    let north = x - y - 1e-11 > 0.0;
    let north_pole = north && (x - y - 1.0).abs() < 1e-11;
    let south_pole = south && (y - x - 2.0).abs() < 1e-11;

    if level & 1 != 0 {
        if north_pole {
            return z(l49r, 0xA, 0, 0, 1);
        }
        if south_pole {
            return z(l49r, 0xB, 0, 0, 1);
        }

        let mut candidates: [Option<Z5x6>; 7] = [None; 7];
        if north && row == 0 && col == p {
            candidates[0] = Some(z(l49r, 0xA, 0, 0, 0));
        } else if south && row == p && col == 0 {
            candidates[0] = Some(z(l49r, 0xB, 0, 0, 0));
        } else {
            candidates[0] = calc_candidate_parent(l49r, root, row, col, 0, 0);
        }
        candidates[1] = calc_candidate_parent(l49r, root, row, col, 0, -1);
        candidates[2] = calc_candidate_parent(l49r, root, row, col, 0, 1);
        candidates[3] = calc_candidate_parent(l49r, root, row, col, 1, 0);
        candidates[4] = calc_candidate_parent(l49r, root, row, col, -1, 0);
        candidates[5] = calc_candidate_parent(l49r, root, row, col, -1, -1);
        candidates[6] = calc_candidate_parent(l49r, root, row, col, 1, 1);

        for cand in candidates.into_iter().flatten() {
            for ch in get_primary_children(cand) {
                if contains_point(ch, x, y) {
                    return ch;
                }
            }
        }

        let even_child = from_centroid(level + 1, cx, cy);
        if let Some(odd_parent) = from_even_level_primary_child(even_child) {
            return odd_parent;
        }
        return z(l49r, root, 0, 0, 1);
    }

    if north_pole {
        return z(l49r, 0xA, 0, 0, 0);
    }
    if south_pole {
        return z(l49r, 0xB, 0, 0, 0);
    }

    if dx > 1.0 - dy {
        if dx > dy {
            if point_line_side(dx, dy, 1.0, 0.5, 5.0 / 6.0, 1.0 / 6.0) < 0.0 {
                col += 1;
            }
        } else if point_line_side(dx, dy, 1.0 / 6.0, 5.0 / 6.0, 0.5, 1.0) < 0.0 {
            row += 1;
        }
    } else if dx > dy {
        if point_line_side(dx, dy, 5.0 / 6.0, 1.0 / 6.0, 0.5, 0.0) < 0.0 {
            row -= 1;
        }
    } else if point_line_side(dx, dy, 0.0, 0.5, 1.0 / 6.0, 5.0 / 6.0) < 0.0 {
        col -= 1;
    }

    if north && col == p && row == 0 {
        return z(l49r, 0xA, 0, 0, 0);
    }
    if south && col == 0 && row == p {
        return z(l49r, 0xB, 0, 0, 0);
    }

    if col == p && row < p && !south_rhombus {
        col = p - row;
        row = 0;
        root += 2;
    } else if row == p && col < p && south_rhombus {
        row = p - col;
        col = 0;
        root += 2;
    } else if row < 0 && col < 0 {
        row += p;
        col += p;
        root -= 2;
    } else if row < 0 {
        row += p;
        root -= 1;
    } else if col < 0 {
        col += p;
        root -= 1;
    } else if col >= p && row >= p {
        row -= p;
        col -= p;
        root += 2;
    } else if row >= p {
        row -= p;
        root += 1;
    } else if col >= p {
        col -= p;
        root += 1;
    }
    if root < 0 {
        root += 10;
    } else if root > 9 {
        root -= 10;
    }

    if row < 0 || row >= p || col < 0 || col >= p {
        return z(l49r, root, 0, 0, 0);
    }

    z(l49r, root, row, col, 0)
}

fn compute_parents(zone: Z5x6) -> Vec<Z5x6> {
    let mut parents = Vec::new();
    let mut zn = zone;
    while zone_level(zn) > 0 {
        match get_parent0(zn) {
            Some(p) => {
                parents.push(p);
                zn = p;
            }
            None => break,
        }
    }
    parents
}

fn get_child_position(parent: Z5x6, zone: Z5x6) -> i64 {
    let level = zone_level(zone);
    if level & 1 != 0 {
        return zone.sub_hex - 1;
    }
    let children = get_primary_children(parent);
    for (i, ch) in children.iter().enumerate() {
        if zone_eq(Some(*ch), Some(zone)) {
            return i as i64;
        }
    }
    0
}

fn adjust_z7_pentagon_child_position(mut i: i64, level: i64, p_root: i64) -> i64 {
    if i == 0 {
        return 0;
    }
    let south_p_rhombus = p_root & 1 != 0;
    let odd_level = level & 1 != 0;
    if p_root == 10 {
        i = ((i + 1) % 5) + 1;
    } else if p_root == 11 {
        i = ((i + if odd_level { 3 } else { 4 }) % 5) + 1;
    } else if !odd_level && !south_p_rhombus {
        i = ((i + 5) % 5) + 1;
    }
    if south_p_rhombus && i >= 3 {
        i += 1;
    }
    i
}

fn deadjust_z7_pentagon_child_position(mut i: i64, level: i64, p_root: i64) -> i64 {
    if i == 0 {
        return 0;
    }
    let south_p_rhombus = p_root & 1 != 0;
    let odd_level = level & 1 != 0;
    if south_p_rhombus && i >= 4 {
        i -= 1;
    }
    if p_root == 10 {
        i = ((i - 1 + 3) % 5) + 1;
    } else if p_root == 11 {
        i = ((i - 1 + if odd_level { 1 } else { 5 }) % 5) + 1;
    } else if !odd_level && !south_p_rhombus {
        i = ((i - 1 + 4) % 5) + 1;
    }
    i
}

fn get_centroid_child(zn: Z5x6) -> Option<Z5x6> {
    if zn.sub_hex == 0 {
        return Some(z(zn.l49r, zn.root, zn.row, zn.col, 1));
    }
    let result = get_odd_level_centroid_child_root_row_col(zn)?;
    Some(z(zn.l49r + 1, result.root, result.row, result.col, 0))
}

fn get_level_rotation_offset(l: i64, _prev_i: i64, zone: Option<Z5x6>, parent: Option<Z5x6>, grand_parent: Option<Z5x6>) -> i64 {
    let parent = match parent {
        Some(p) => p,
        None => return 0,
    };
    let zone = zone.expect("zone present when parent present");
    let mut i = get_child_position(parent, zone);
    if i == 0 {
        return 0;
    }

    let mut offset = 0i64;
    let p_root = parent.root;
    let pn_points = zone_npoints(parent);
    let odd_level = l & 1 != 0;
    let south_p_rhombus = p_root & 1 != 0;
    let is_edge_hex = !odd_level && zone_is_edge_hex(zone);
    let p_edge_hex = odd_level && zone_is_edge_hex(parent);
    let gp_edge_hex = !odd_level && grand_parent.map(zone_is_edge_hex).unwrap_or(false);

    if pn_points == 5 {
        i = adjust_z7_pentagon_child_position(i, l, p_root);
    }

    if p_root >= 10 {
        if pn_points == 5 {
            offset += i + if odd_level {
                if south_p_rhombus { 0 } else { 3 }
            } else if south_p_rhombus { 5 } else { 2 };
        } else if is_edge_hex && (!south_p_rhombus || !zone_eq(Some(zone), get_centroid_child(parent))) {
            offset += 5;
        }
    }

    if south_p_rhombus && is_edge_hex {
        offset += 1;
    }

    if p_edge_hex {
        if !south_p_rhombus && i >= 4 {
            offset += 1;
        } else if south_p_rhombus && (i == 0 || (3..=5).contains(&i)) {
            offset += 5;
        }
    } else if gp_edge_hex {
        let gp = grand_parent.unwrap();
        let pc = get_primary_children(gp);
        let c = get_primary_children(parent);
        if south_p_rhombus {
            if pc.len() > 1
                && zone_eq(Some(pc[1]), Some(parent))
                && c.len() > 2
                && c.len() > 5
                && c[2].root != c[5].root
                && (i == 4 || i == 5)
            {
                offset += 5;
            }
        } else if pc.len() > 4 && zone_eq(Some(pc[4]), Some(parent)) && (i == 1 || i == 2) {
            offset += 5;
        }

        if zone_eq(Some(parent), get_centroid_child(gp)) {
            if south_p_rhombus {
                if i > 2 {
                    offset += 5;
                }
            } else if i == 5 || i == 6 {
                offset += 1;
            }
        }

        if south_p_rhombus && is_edge_hex && (i == 4 || i == 5) {
            offset += 5;
        }
    }
    offset
}

struct Z7Result {
    root_pentagon: i64,
    ancestry: u64,
    #[allow(dead_code)]
    level: i64,
}

fn from_7h(zone: Z5x6) -> Option<Z7Result> {
    let level = zone_level(zone);
    if level > 20 {
        return None;
    }

    let parents = compute_parents(zone);
    let mut ancestry: u64 = 0;
    let mut offset = 0i64;
    let mut prev_i = 0i64;

    for l in 1..=level {
        let p_index = (level - l) as usize;
        let zn = if l == level { zone } else { parents[p_index - 1] };
        let parent = parents[p_index];
        let grand_parent = if l > 1 { Some(parents[p_index + 1]) } else { None };
        let great_grand_parent = if l > 2 { Some(parents[p_index + 2]) } else { None };

        let mut i = get_child_position(parent, zn);
        offset = (offset
            + get_level_rotation_offset(l - 1, prev_i, Some(parent), grand_parent, great_grand_parent))
            % 6;
        prev_i = i;

        if i != 0 {
            if zone_npoints(parent) == 5 {
                i = adjust_z7_pentagon_child_position(i, l, parent.root);
            }
            i = (i - 1 + offset) % 6 + 1;
        }

        let shift = ((19 - (l - 1)) * 3) as u32;
        ancestry |= (C_MAP[i as usize] as u64) << shift;
    }

    for l in (level + 1)..=20 {
        let shift = ((19 - (l - 1)) * 3) as u32;
        ancestry |= 7u64 << shift;
    }

    let top_parent = if level == 0 { zone } else { parents[parents.len() - 1] };
    let root_pentagon = ROOT_MAP[top_parent.root as usize];

    Some(Z7Result { root_pentagon, ancestry, level })
}

/// Quantize a 5x6 point to a Z7 cell at `resolution` -> (base_cell, directions).
pub fn quantize(x: f64, y: f64, _face: usize, resolution: i64) -> (i64, Vec<i64>) {
    let i7h = from_centroid(resolution, x, y);
    let z7 = match from_7h(i7h) {
        Some(z7) => z7,
        None => return (0, Vec::new()),
    };
    let base_cell = z7.root_pentagon;
    let mut directions = Vec::new();
    for l in 0..resolution {
        let shift = ((19 - l) * 3) as u32;
        let d = ((z7.ancestry >> shift) & 7) as i64;
        if d == 7 {
            break;
        }
        directions.push(d);
    }
    (base_cell, directions)
}

// --- to-7H reconstruction (Z7 -> I7H zone) ---
fn zone_from_steps(base_cell: i64, directions: &[i64]) -> Z5x6 {
    let z7_root = INV_ROOT_MAP[base_cell as usize];
    let mut zone = z(0, z7_root, 0, 0, 0);
    let mut offset = 0i64;
    let mut prev_cix = 0i64;

    for (l, &b) in directions.iter().enumerate() {
        let l = l as i64;
        if b == 7 {
            break;
        }
        let mut cix = INV_C_MAP[b as usize];
        let n_points = zone_npoints(zone);
        let parent = if l > 0 { get_parent0(zone) } else { None };
        let grand_parent = if l > 1 { parent.and_then(get_parent0) } else { None };

        if cix != 0 || l < 19 {
            offset = (offset + get_level_rotation_offset(l, prev_cix, Some(zone), parent, grand_parent)) % 6;
        }
        if cix != 0 {
            cix = cix - 1 - offset;
            if cix < 0 {
                cix += 6;
            }
            cix += 1;
            if n_points == 5 {
                cix = deadjust_z7_pentagon_child_position(cix, l + 1, zone.root);
            }
        }
        prev_cix = cix;

        if l & 1 == 0 {
            zone = z(zone.l49r, zone.root, zone.row, zone.col, 1 + cix);
        } else {
            let children = get_primary_children(zone);
            if (cix as usize) < children.len() {
                zone = children[cix as usize];
            } else {
                break;
            }
        }
    }
    zone
}

fn verts5x6(zone: Z5x6, cx: f64, cy: f64, level: i64) -> Vec<(f64, f64)> {
    let p = pow7((level as f64 / 2.0).floor() as i64) as f64;
    let oonp = 1.0 / (7.0 * p);
    let is_odd = level & 1 != 0;
    let n_pts = zone_npoints(zone);
    let mut verts: Option<Vec<(f64, f64)>> = None;

    if zone.root == 0xA || zone.root == 0xB {
        let is_pole = zone.sub_hex <= 1;
        if zone.root == 0xA {
            let mut bx = 0.0;
            let mut by = 0.0;
            if !is_odd || is_pole {
                let a = if is_odd { ODD_HEX_C } else { EVEN_HEX_A };
                bx = 1.0 - oonp * a;
                by = oonp * if is_odd { ODD_HEX_A } else { EVEN_HEX_A };
            } else {
                let v: [(f64, f64); 6] = std::array::from_fn(|i| (ODD_HEX_VERTS[i].0 * oonp, ODD_HEX_VERTS[i].1 * oonp));
                verts = Some(add_non_polar_base_vertices(cx, cy, n_pts, &v));
            }
            if verts.is_none() {
                verts = Some((0..5).map(|i| (bx + i as f64, by + i as f64)).collect());
            }
        } else {
            let mut bx = 0.0;
            let mut by = 0.0;
            if !is_odd || is_pole {
                let a = if is_odd { ODD_HEX_C } else { EVEN_HEX_A };
                bx = 4.0 + oonp * a;
                by = 6.0 - oonp * if is_odd { ODD_HEX_A } else { EVEN_HEX_A };
            } else {
                let v: [(f64, f64); 6] = std::array::from_fn(|i| (ODD_HEX_VERTS[i].0 * oonp, ODD_HEX_VERTS[i].1 * oonp));
                verts = Some(add_non_polar_base_vertices(cx, cy, n_pts, &v));
            }
            if verts.is_none() {
                verts = Some((0..5).map(|i| (bx - i as f64, by - i as f64)).collect());
            }
        }
    } else {
        let hex_verts = if is_odd { &ODD_HEX_VERTS } else { &EVEN_HEX_VERTS };
        let v: [(f64, f64); 6] = std::array::from_fn(|i| (hex_verts[i].0 * oonp, hex_verts[i].1 * oonp));
        verts = Some(add_non_polar_base_vertices(cx, cy, n_pts, &v));
    }

    let mut out = Vec::new();
    for (mut vx, mut vy) in verts.unwrap() {
        if vx > 5.0 && vy > 5.0 {
            vx -= 5.0;
            vy -= 5.0;
        } else if vx < 0.0 && vy < 1.0 {
            vx += 5.0;
            vy += 5.0;
        }
        out.push((vx, vy));
    }
    out
}

fn centroid5x6(zone: Z5x6) -> (f64, f64) {
    let (mut cx, mut cy) = zone_centroid(zone);
    if cy > 6.0 + 1e-9 || cx > 5.0 + 1e-9 {
        cx -= 5.0;
        cy -= 5.0;
    } else if cx < 0.0 {
        cx += 5.0;
        cy += 5.0;
    }
    (cx, cy)
}

/// Geographic centroid (lat, lon) of the Z7 cell, for `grid` config.
pub fn centroid(geom: &GridGeometry, authalic: bool, azimuth_deg: f64, base_cell: i64, directions: &[i64]) -> (f64, f64) {
    let zone = zone_from_steps(base_cell, directions);
    let (cx, cy) = centroid5x6(zone);
    let face = isea::get_face(cx, cy);
    isea::unproject_point(geom, authalic, azimuth_deg, cx, cy, face)
}

/// Geographic vertices [(lat, lon), ...] of the Z7 cell (5 or 6), for `grid` config.
pub fn vertices(geom: &GridGeometry, authalic: bool, azimuth_deg: f64, base_cell: i64, directions: &[i64]) -> Vec<(f64, f64)> {
    let zone = zone_from_steps(base_cell, directions);
    let (cx, cy) = centroid5x6(zone);
    let verts = verts5x6(zone, cx, cy, directions.len() as i64);
    verts
        .into_iter()
        .map(|(vx, vy)| {
            let f = isea::get_face(vx, vy);
            isea::unproject_point(geom, authalic, azimuth_deg, vx, vy, f)
        })
        .collect()
}

fn ll_to_xyz(lat: f64, lon: f64) -> [f64; 3] {
    let la = lat.to_radians();
    let lo = lon.to_radians();
    let cla = la.cos();
    [cla * lo.cos(), cla * lo.sin(), la.sin()]
}

fn xyz_to_ll(v: [f64; 3]) -> (f64, f64) {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (x, y, z) = (v[0] / n, v[1] / n, v[2] / n);
    (z.clamp(-1.0, 1.0).asin().to_degrees(), y.atan2(x).to_degrees())
}

/// k=1 neighbour ring (excluding origin) via the geographic edge-crossing method.
pub fn neighbors(geom: &GridGeometry, authalic: bool, azimuth_deg: f64, base_cell: i64, directions: &[i64]) -> Vec<(i64, Vec<i64>)> {
    let res = directions.len() as i64;
    let c_ll = centroid(geom, authalic, azimuth_deg, base_cell, directions);
    let verts = vertices(geom, authalic, azimuth_deg, base_cell, directions);
    let c3 = ll_to_xyz(c_ll.0, c_ll.1);
    let n = verts.len();

    let origin = (base_cell, directions.to_vec());
    let mut out: Vec<(i64, Vec<i64>)> = Vec::new();
    let mut seen: std::collections::BTreeSet<(i64, Vec<i64>)> = std::collections::BTreeSet::new();
    for i in 0..n {
        let v0 = ll_to_xyz(verts[i].0, verts[i].1);
        let v1 = ll_to_xyz(verts[(i + 1) % n].0, verts[(i + 1) % n].1);
        let t = [v0[0] + v1[0] - c3[0], v0[1] + v1[1] - c3[1], v0[2] + v1[2] - c3[2]];
        let (lat, lon) = xyz_to_ll(t);
        let (face, x, y) = isea::project_point(geom, authalic, azimuth_deg, lat, lon);
        let nb = quantize(x, y, face, res);
        let key = (nb.0, nb.1.clone());
        if key == origin || seen.contains(&key) {
            continue;
        }
        seen.insert(key.clone());
        out.push((nb.0, nb.1));
    }
    out
}
