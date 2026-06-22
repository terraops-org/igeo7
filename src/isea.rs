//! ISEA projection engine (port of the Python `isea.py`).
//!
//! Snyder (1992) equal-area icosahedral projection matching DGGAL's ISEA7H
//! orientation, face numbering, and sub-triangle decomposition. float64
//! throughout; epsilons and operation order preserved from the reference.
//!
//! Config-driven: `build_geometry(orientation_lat_deg, orientation_lon_deg)`
//! returns a `GridGeometry`; `project_point`/`unproject_point` take that geometry
//! plus the `authalic` flag and `azimuth_deg`. (Decoupled from the `Grid` type.)

use std::f64::consts::PI;

pub type V3 = [f64; 3];
pub type V2 = [f64; 2];

const DEG2RAD: f64 = PI / 180.0;
const RAD2DEG: f64 = 180.0 / PI;
const TWO_PI: f64 = 2.0 * PI;

const WGS84_A: f64 = 6378137.0;
const WGS84_B: f64 = 6356752.314245179;

// Authalic coefficients (Karney 2022), flat 21-element tables.
const CXIPHI: [f64; 21] = [
    -4.0/3.0, -4.0/45.0, 88.0/315.0, 538.0/4725.0, 20824.0/467775.0, -44732.0/2837835.0,
    34.0/45.0, 8.0/105.0, -2482.0/14175.0, -37192.0/467775.0, -12467764.0/212837625.0,
    -1532.0/2835.0, -898.0/14175.0, 54968.0/467775.0, 100320856.0/1915538625.0,
    6007.0/14175.0, 24496.0/467775.0, -5884124.0/70945875.0,
    -23356.0/66825.0, -839792.0/19348875.0,
    570284222.0/1915538625.0,
];
const CPHIXI: [f64; 21] = [
    4.0/3.0, 4.0/45.0, -16.0/35.0, -2582.0/14175.0, 60136.0/467775.0, 28112932.0/212837625.0,
    46.0/45.0, 152.0/945.0, -11966.0/14175.0, -21016.0/51975.0, 251310128.0/638512875.0,
    3044.0/2835.0, 3802.0/14175.0, -94388.0/66825.0, -8797648.0/10945935.0,
    6059.0/4725.0, 41072.0/93555.0, -1472637812.0/638512875.0,
    768272.0/467775.0, -455935736.0/638512875.0,
    4210684958.0/1915538625.0,
];

const FACE_VERTICES: [[usize; 3]; 20] = [
    [0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5], [0, 5, 1],
    [6, 2, 1], [7, 3, 2], [8, 4, 3], [9, 5, 4], [10, 1, 5],
    [2, 6, 7], [3, 7, 8], [4, 8, 9], [5, 9, 10], [1, 10, 6],
    [11, 7, 6], [11, 8, 7], [11, 9, 8], [11, 10, 9], [11, 6, 10],
];

const FACE_5X6: [[V2; 3]; 20] = [
    [[1.,0.],[0.,0.],[1.,1.]], [[2.,1.],[1.,1.],[2.,2.]], [[3.,2.],[2.,2.],[3.,3.]], [[4.,3.],[3.,3.],[4.,4.]], [[5.,4.],[4.,4.],[5.,5.]],
    [[0.,1.],[1.,1.],[0.,0.]], [[1.,2.],[2.,2.],[1.,1.]], [[2.,3.],[3.,3.],[2.,2.]], [[3.,4.],[4.,4.],[3.,3.]], [[4.,5.],[5.,5.],[4.,4.]],
    [[1.,1.],[0.,1.],[1.,2.]], [[2.,2.],[1.,2.],[2.,3.]], [[3.,3.],[2.,3.],[3.,4.]], [[4.,4.],[3.,4.],[4.,5.]], [[5.,5.],[4.,5.],[5.,6.]],
    [[0.,2.],[1.,2.],[0.,1.]], [[1.,3.],[2.,3.],[1.,2.]], [[2.,4.],[3.,4.],[2.,3.]], [[3.,5.],[4.,5.],[3.,4.]], [[4.,6.],[5.,6.],[4.,5.]],
];

fn isea_ab() -> f64 { (((golden() + 1.0) / 3.0).sqrt()).acos() }
fn isea_ac() -> f64 { (1.0 / golden()).atan() }
fn isea_bc() -> f64 { (2.0 / (golden() * golden())).atan() }
fn golden() -> f64 { (1.0 + 5.0_f64.sqrt()) / 2.0 }
fn parallelepiped_v() -> f64 { ((5.0 - 2.0 * 5.0_f64.sqrt()) / 15.0).sqrt() }
fn sdt_area() -> f64 { 6.0 * DEG2RAD }

/// Derived icosahedron + authalic data for one grid (built by `build_geometry`).
pub struct GridGeometry {
    pub authalic_cp: [[f64; 6]; 2], // [0] = geodetic->authalic, [1] = authalic->geodetic
    pub ico_vertices: Vec<V3>,      // 12
    pub vertices_geo: Vec<V2>,      // 12 [lat, lon] radians
    pub face_centroids: Vec<V3>,    // 20
    pub ico3rd_centroids: Vec<[V3; 3]>,
    pub ico6th_centroids: Vec<[[V3; 2]; 3]>,
    pub ico3rd_mids: Vec<[V3; 3]>,
    pub ico56_center: Vec<V2>,
    pub ico56_mids: Vec<[V2; 3]>,
}

fn precompute_coefficients(a: f64, b: f64, c: &[f64; 21]) -> [f64; 6] {
    let n = (a - b) / (a + b);
    let mut d = n;
    let mut cp = [0.0_f64; 6];
    cp[0] = (((((c[5]*n + c[4])*n + c[3])*n + c[2])*n + c[1])*n + c[0]) * d; d *= n;
    cp[1] = ((((c[10]*n + c[9])*n + c[8])*n + c[7])*n + c[6]) * d; d *= n;
    cp[2] = (((c[14]*n + c[13])*n + c[12])*n + c[11]) * d; d *= n;
    cp[3] = ((c[17]*n + c[16])*n + c[15]) * d; d *= n;
    cp[4] = (c[19]*n + c[18]) * d; d *= n;
    cp[5] = c[20] * d;
    cp
}

fn apply_coefficients(cp: &[f64; 6], phi: f64) -> f64 {
    let szeta = phi.sin();
    let czeta = phi.cos();
    let x = 2.0 * (czeta - szeta) * (czeta + szeta);
    let mut u0 = x * cp[5] + cp[4];
    let mut u1 = x * u0 + cp[3];
    u0 = x * u1 - u0 + cp[2];
    u1 = x * u0 - u1 + cp[1];
    u0 = x * u1 - u0 + cp[0];
    phi + 2.0 * szeta * czeta * u0
}

fn lat_geodetic_to_authalic(geom: &GridGeometry, phi: f64) -> f64 {
    apply_coefficients(&geom.authalic_cp[0], phi)
}
fn lat_authalic_to_geodetic(geom: &GridGeometry, phi: f64) -> f64 {
    apply_coefficients(&geom.authalic_cp[1], phi)
}

// --- vector math ---
fn dot(a: V3, b: V3) -> f64 { a[0]*b[0] + a[1]*b[1] + a[2]*b[2] }
fn cross(a: V3, b: V3) -> V3 {
    [a[1]*b[2] - a[2]*b[1], a[2]*b[0] - a[0]*b[2], a[0]*b[1] - a[1]*b[0]]
}
fn normalize(v: V3) -> V3 {
    let len = (v[0]*v[0] + v[1]*v[1] + v[2]*v[2]).sqrt();
    if len < 1e-15 { [0.0, 0.0, 0.0] } else { [v[0]/len, v[1]/len, v[2]/len] }
}
fn vec_length(v: V3) -> f64 { (v[0]*v[0] + v[1]*v[1] + v[2]*v[2]).sqrt() }

fn quaternion_from_yaw_pitch(yaw: f64, pitch: f64) -> [f64; 4] {
    let cy = (yaw / 2.0).cos();
    let sy = (yaw / 2.0).sin();
    let cp = (pitch / 2.0).cos();
    let sp = (pitch / 2.0).sin();
    [cy*sp, sy*cp, -sy*sp, cy*cp]
}
fn quaternion_rotate(q: [f64; 4], v: V3) -> V3 {
    let (qx, qy, qz, qw) = (q[0], q[1], q[2], q[3]);
    let (vx, vy, vz) = (v[0], v[1], v[2]);
    let tx = 2.0 * (qy*vz - qz*vy);
    let ty = 2.0 * (qz*vx - qx*vz);
    let tz = 2.0 * (qx*vy - qy*vx);
    [
        vx + qw*tx + (qy*tz - qz*ty),
        vy + qw*ty + (qz*tx - qx*tz),
        vz + qw*tz + (qx*ty - qy*tx),
    ]
}

fn dggal_to_geo(x: f64, y: f64, z: f64) -> V2 {
    let p = (x*x + z*z).sqrt();
    [(-y).atan2(p), x.atan2(-z)]
}
fn geo_to_dggal_cart(lat: f64, lon: f64) -> V3 {
    let clat = lat.cos();
    [lon.sin() * clat, -lat.sin(), -lon.cos() * clat]
}

fn compute_vertices(orientation_lat_rad: f64, orientation_lon_rad: f64) -> (Vec<V3>, Vec<V2>) {
    let t = 0.5_f64.atan();
    let sin_t = t.sin();
    let cos_t = t.cos();
    let step = TWO_PI / 5.0;
    let mut verts: Vec<V3> = vec![[0.0, 0.0, 0.0]; 12];
    verts[0] = [0.0, -1.0, 0.0];
    verts[11] = [0.0, 1.0, 0.0];
    for i in 0..5 {
        let ta = (-270.0 + 72.0 * i as f64) * DEG2RAD;
        let ba = ta + step / 2.0;
        verts[1 + i] = [ta.cos() * cos_t, -sin_t, ta.sin() * cos_t];
        verts[6 + i] = [ba.cos() * cos_t, sin_t, ba.sin() * cos_t];
    }
    let q = quaternion_from_yaw_pitch(orientation_lon_rad, orientation_lat_rad);
    for v in verts.iter_mut() {
        *v = quaternion_rotate(q, *v);
    }
    let geo: Vec<V2> = verts.iter().map(|v| dggal_to_geo(v[0], v[1], v[2])).collect();
    (verts, geo)
}

fn sqrt_one_minus_dot_over2(a: V3, b: V3) -> f64 {
    let mid = normalize([(a[0]+b[0])/2.0, (a[1]+b[1])/2.0, (a[2]+b[2])/2.0]);
    let c = cross(a, mid);
    let mut d = vec_length(c);
    if d < 1e-8 {
        d = vec_length([a[0]-b[0], a[1]-b[1], a[2]-b[2]]) / 2.0;
    }
    d
}

fn spherical_tri_area(a: V3, b: V3, c: V3) -> f64 {
    let mid_ab = normalize([(a[0]+b[0])/2.0, (a[1]+b[1])/2.0, (a[2]+b[2])/2.0]);
    let mid_bc = normalize([(b[0]+c[0])/2.0, (b[1]+c[1])/2.0, (b[2]+c[2])/2.0]);
    let mid_ca = normalize([(c[0]+a[0])/2.0, (c[1]+a[1])/2.0, (c[2]+a[2])/2.0]);
    let cr = cross(mid_bc, mid_ca);
    dot(mid_ab, cr).clamp(-1.0, 1.0).asin() * 2.0
}

fn cartesian_to_bary(p: V2, p1: V2, p2: V2, p3: V2, known_one_over_det: f64) -> V3 {
    let d31x = p1[0] - p3[0]; let d31y = p1[1] - p3[1];
    let d23x = p3[0] - p2[0]; let d23y = p3[1] - p2[1];
    let d3px = p[0] - p3[0]; let d3py = p[1] - p3[1];
    let o_det = if known_one_over_det != 0.0 {
        known_one_over_det
    } else {
        1.0 / (d23x * d31y - d23y * d31x)
    };
    let b0 = (d23x * d3py - d23y * d3px) * o_det;
    let b1 = (d31x * d3py - d31y * d3px) * o_det;
    [b0, b1, 1.0 - b0 - b1]
}

fn bary_to_cartesian(b: V3, p1: V2, p2: V2, p3: V2) -> V2 {
    [
        b[0]*p1[0] + b[1]*p2[0] + b[2]*p3[0],
        b[0]*p1[1] + b[1]*p2[1] + b[2]*p3[1],
    ]
}

fn slerp_angle(p0: V3, p1: V3, distance: f64, movement: f64) -> V3 {
    let s_distance = distance.sin();
    if s_distance.abs() < 1e-15 {
        return p0;
    }
    let o_o_sin = 1.0 / s_distance;
    let l0 = (distance - movement).sin();
    let l1 = movement.sin();
    [
        (l0*p0[0] + l1*p1[0]) * o_o_sin,
        (l0*p0[1] + l1*p1[1]) * o_o_sin,
        (l0*p0[2] + l1*p1[2]) * o_o_sin,
    ]
}

/// Build the icosahedron + authalic geometry for the given orientation (degrees).
pub fn build_geometry(orientation_lat_deg: f64, orientation_lon_deg: f64) -> GridGeometry {
    let authalic_cp = [
        precompute_coefficients(WGS84_A, WGS84_B, &CXIPHI),
        precompute_coefficients(WGS84_A, WGS84_B, &CPHIXI),
    ];

    let (ico_vertices, vertices_geo) =
        compute_vertices(orientation_lat_deg * DEG2RAD, orientation_lon_deg * DEG2RAD);

    let mut face_centroids: Vec<V3> = Vec::with_capacity(20);
    for f in 0..20 {
        let [i0, i1, i2] = FACE_VERTICES[f];
        let (v0, v1, v2) = (ico_vertices[i0], ico_vertices[i1], ico_vertices[i2]);
        face_centroids.push(normalize([
            v0[0] + v1[0] + v2[0],
            v0[1] + v1[1] + v2[1],
            v0[2] + v1[2] + v2[2],
        ]));
    }

    let mut ico3rd_centroids: Vec<[V3; 3]> = Vec::with_capacity(20);
    let mut ico6th_centroids: Vec<[[V3; 2]; 3]> = Vec::with_capacity(20);
    let mut ico3rd_mids: Vec<[V3; 3]> = Vec::with_capacity(20);
    let mut ico56_center: Vec<V2> = Vec::with_capacity(20);
    let mut ico56_mids: Vec<[V2; 3]> = Vec::with_capacity(20);

    for f in 0..20 {
        let [ii0, ii1, ii2] = FACE_VERTICES[f];
        let (v1, v2, v3) = (ico_vertices[ii0], ico_vertices[ii1], ico_vertices[ii2]);
        let c = face_centroids[f];
        let (p1, p2, p3) = (FACE_5X6[f][0], FACE_5X6[f][1], FACE_5X6[f][2]);

        ico56_center.push([(p1[0]+p2[0]+p3[0])/3.0, (p1[1]+p2[1]+p3[1])/3.0]);

        ico3rd_centroids.push([
            normalize([c[0]+v2[0]+v3[0], c[1]+v2[1]+v3[1], c[2]+v2[2]+v3[2]]),
            normalize([c[0]+v3[0]+v1[0], c[1]+v3[1]+v1[1], c[2]+v3[2]+v1[2]]),
            normalize([c[0]+v1[0]+v2[0], c[1]+v1[1]+v2[1], c[2]+v1[2]+v2[2]]),
        ]);
        let mids: [V3; 3] = [
            normalize([(v2[0]+v3[0])/2.0, (v2[1]+v3[1])/2.0, (v2[2]+v3[2])/2.0]),
            normalize([(v3[0]+v1[0])/2.0, (v3[1]+v1[1])/2.0, (v3[2]+v1[2])/2.0]),
            normalize([(v1[0]+v2[0])/2.0, (v1[1]+v2[1])/2.0, (v1[2]+v2[2])/2.0]),
        ];
        ico3rd_mids.push(mids);
        ico56_mids.push([
            [(p2[0]+p3[0])/2.0, (p2[1]+p3[1])/2.0],
            [(p3[0]+p1[0])/2.0, (p3[1]+p1[1])/2.0],
            [(p1[0]+p2[0])/2.0, (p1[1]+p2[1])/2.0],
        ]);

        let mut sixth: [[V3; 2]; 3] = [[[0.0; 3]; 2]; 3];
        for tt in 0..3 {
            let m = mids[tt];
            let (va, vb) = match tt {
                0 => (v3, v2),
                1 => (v3, v1),
                _ => (v2, v1),
            };
            sixth[tt] = [
                normalize([c[0]+m[0]+va[0], c[1]+m[1]+va[1], c[2]+m[2]+va[2]]),
                normalize([c[0]+m[0]+vb[0], c[1]+m[1]+vb[1], c[2]+m[2]+vb[2]]),
            ];
        }
        ico6th_centroids.push(sixth);
    }

    GridGeometry {
        authalic_cp,
        ico_vertices,
        vertices_geo,
        face_centroids,
        ico3rd_centroids,
        ico6th_centroids,
        ico3rd_mids,
        ico56_center,
        ico56_mids,
    }
}

fn find_face(geom: &GridGeometry, p: V3) -> usize {
    let mut best = 0usize;
    let mut best_dot = f64::NEG_INFINITY;
    let v0 = geom.ico_vertices[0];
    let pole_dot = v0[0]*p[0] + v0[1]*p[1] + v0[2]*p[2];
    let n_map = [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];
    let s_map = [19usize, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5];
    let m = if pole_dot > 0.0 { &n_map } else { &s_map };
    let early_accept = 0.934172358962715696451118623548;
    for &face in m.iter() {
        let c = geom.face_centroids[face];
        let d = c[0]*p[0] + c[1]*p[1] + c[2]*p[2];
        if d > best_dot {
            best_dot = d;
            best = face;
            if d > early_accept {
                break;
            }
        }
    }
    best
}

fn find_sub_tri(geom: &GridGeometry, face: usize, v: V3) -> usize {
    let mut best3rd = 0usize;
    let mut best6th = 0usize;
    let mut best_dot = f64::NEG_INFINITY;
    let early_accept_3rd = 0.9802668134226932631948092150332116;
    let early_accept_6th = 0.9829160426524585629980328985973081873244;
    for i in 0..3 {
        let c = geom.ico3rd_centroids[face][i];
        let d = c[0]*v[0] + c[1]*v[1] + c[2]*v[2];
        if d > best_dot {
            best_dot = d;
            best3rd = i;
            if d > early_accept_3rd {
                break;
            }
        }
    }
    best_dot = f64::NEG_INFINITY;
    for i in 0..2 {
        let c = geom.ico6th_centroids[face][best3rd][i];
        let d = c[0]*v[0] + c[1]*v[1] + c[2]*v[2];
        if d > best_dot {
            best_dot = d;
            best6th = i;
            if d > early_accept_6th {
                break;
            }
        }
    }
    2 * best3rd + best6th
}

fn forward_vector(v: V3, a: V3, b: V3, c: V3, pa: V2, pb: V2, pc: V2) -> V2 {
    let c1 = cross(a, v);
    let c2 = cross(b, c);
    let mut p = normalize(cross(c1, c2));
    if dot(p, b) < 0.0 {
        p = [-p[0], -p[1], -p[2]];
    }
    let area_abp = spherical_tri_area(a, b, p).max(0.0);
    let h = sqrt_one_minus_dot_over2(a, v) / sqrt_one_minus_dot_over2(a, p);
    let b0 = 1.0 - h;
    let b2 = h.min(h * area_abp / sdt_area());
    let b1 = h - b2;
    bary_to_cartesian([b0, b1, b2], pa, pb, pc)
}

fn inverse_vector(pi: V2, pa: V2, pb: V2, pc: V2, a: V3, b: V3, c: V3, b_is_a: bool) -> V3 {
    let bary = cartesian_to_bary(pi, pa, pb, pc, -6.0);
    if bary[0] > 1.0 - 1e-15 { return a; }
    if bary[1] > 1.0 - 1e-15 { return b; }
    if bary[2] > 1.0 - 1e-15 { return c; }

    let h = 1.0 - bary[0];
    let b2oh = bary[2] / h;
    let b2oh_abc = b2oh * sdt_area();
    let half_c = (b2oh_abc / 2.0).sin();
    let half_c2 = half_c * half_c;
    let cc = 2.0 * half_c2;
    let s = 2.0 * half_c * (1.0 - half_c2).sqrt();
    let c01 = if b_is_a { isea_ab().cos() } else { isea_bc().cos() };
    let c12 = isea_ac().cos();
    let c20 = if b_is_a { isea_bc().cos() } else { isea_ab().cos() };
    let s12 = isea_ac().sin();
    let f = s * parallelepiped_v() + cc * (c01 * c12 - c20);
    let g = cc * s12 * (1.0 + c01);
    let f2 = f * f; let g2 = g * g; let gf = g * f;
    let numerator = s12 * (f2 - g2) - 2.0 * gf * c12;
    let divisor = s12 * (f2 + g2);

    if numerator.abs() > 1e-9 && divisor.abs() > 1e-9 {
        let o_o_divisor = 1.0 / divisor;
        let ap = (numerator * o_o_divisor).max(0.0);
        let bp = (2.0 * gf * o_o_divisor).min(1.0);
        let px = ap * b[0] + bp * c[0];
        let py = ap * b[1] + bp * c[1];
        let pz = ap * b[2] + bp * c[2];
        let av = a[0]*px + a[1]*py + a[2]*pz;
        let bv = 1.0 + h * h * (av - 1.0);
        let bvp = h * ((1.0 + bv) / (1.0 + av)).sqrt();
        let avp = bv - av * bvp;
        [avp*a[0] + bvp*px, avp*a[1] + bvp*py, avp*a[2] + bvp*pz]
    } else {
        let beta = (((golden() + 1.0) / 3.0).sqrt()).acos();
        let gamma = (1.0 / golden()).atan();
        let alpha = PI / 2.0;
        let b1pb2 = bary[1] + bary[2];
        let up_over_up_pvp = if b1pb2 < 1e-11 {
            0.0
        } else if b_is_a { bary[1] / b1pb2 } else { bary[2] / b1pb2 };
        let rho_plus_delta = beta + gamma - up_over_up_pvp * sdt_area();
        let area_abd = rho_plus_delta + alpha - PI;

        let (d, bd);
        if area_abd.abs() < 1e-11 {
            d = if b_is_a { b } else { c };
            bd = isea_ab();
        } else if (area_abd - sdt_area()).abs() < 1e-13 {
            d = if b_is_a { c } else { b };
            bd = isea_bc();
        } else {
            let ad = 2.0 * g.atan2(f);
            d = slerp_angle(b, c, isea_ac(), ad);
            bd = dot(a, d).clamp(-1.0, 1.0).acos();
        }
        let x = 2.0 * ((1.0 - bary[0]) * (bd / 2.0).sin()).min(1.0).asin();
        slerp_angle(a, d, bd, x)
    }
}

fn forward_ico_face(geom: &GridGeometry, face: usize, v: V3) -> V2 {
    let [ii0, ii1, ii2] = FACE_VERTICES[face];
    let (v1, v2, v3) = (geom.ico_vertices[ii0], geom.ico_vertices[ii1], geom.ico_vertices[ii2]);
    let (p1, p2, p3) = (FACE_5X6[face][0], FACE_5X6[face][1], FACE_5X6[face][2]);

    let sub_tri = find_sub_tri(geom, face, v);
    let tri3rd = sub_tri >> 1;

    let p5x6 = [
        geom.ico56_mids[face][tri3rd],
        if sub_tri == 0 || sub_tri == 2 { p3 } else if sub_tri == 1 || sub_tri == 4 { p2 } else { p1 },
        geom.ico56_center[face],
    ];
    let v3d = [
        geom.ico3rd_mids[face][tri3rd],
        if sub_tri == 0 || sub_tri == 2 { v3 } else if sub_tri == 1 || sub_tri == 4 { v2 } else { v1 },
        geom.face_centroids[face],
    ];

    let b_is_a = sub_tri == 0 || sub_tri == 3 || sub_tri == 4;
    let a = 2usize;
    let b_idx = if b_is_a { 0 } else { 1 };
    let c_idx = if b_is_a { 1 } else { 0 };

    forward_vector(v, v3d[a], v3d[b_idx], v3d[c_idx], p5x6[a], p5x6[b_idx], p5x6[c_idx])
}

fn inverse_ico_face(geom: &GridGeometry, face: usize, v56: V2) -> V3 {
    let [ii0, ii1, ii2] = FACE_VERTICES[face];
    let (v1, v2, v3) = (geom.ico_vertices[ii0], geom.ico_vertices[ii1], geom.ico_vertices[ii2]);
    let (p1, p2, p3) = (FACE_5X6[face][0], FACE_5X6[face][1], FACE_5X6[face][2]);

    let b = cartesian_to_bary(v56, p1, p2, p3, -1.0);
    let sub_tri = if b[0] <= b[1] && b[0] <= b[2] {
        if b[1] < b[2] { 0 } else { 1 }
    } else if b[1] <= b[0] && b[1] <= b[2] {
        if b[0] < b[2] { 2 } else { 3 }
    } else if b[0] < b[1] { 4 } else { 5 };

    let tri3rd = sub_tri >> 1;
    let p5x6 = [
        geom.ico56_mids[face][tri3rd],
        if sub_tri == 0 || sub_tri == 2 { p3 } else if sub_tri == 1 || sub_tri == 4 { p2 } else { p1 },
        geom.ico56_center[face],
    ];
    let v3d = [
        geom.ico3rd_mids[face][tri3rd],
        if sub_tri == 0 || sub_tri == 2 { v3 } else if sub_tri == 1 || sub_tri == 4 { v2 } else { v1 },
        geom.face_centroids[face],
    ];
    let b_is_a = sub_tri == 0 || sub_tri == 3 || sub_tri == 4;
    let a = 2usize;
    let b_idx = if b_is_a { 0 } else { 1 };
    let c_idx = if b_is_a { 1 } else { 0 };

    inverse_vector(v56, p5x6[a], p5x6[b_idx], p5x6[c_idx], v3d[a], v3d[b_idx], v3d[c_idx], b_is_a)
}

/// 5x6 coords -> face index (orientation-independent; -1 if outside as `None`).
pub fn get_face(px: f64, py: f64) -> Option<usize> {
    let eps = 1e-11;
    let mut x = px;
    let mut y = py;
    if x < 0.0 || (y > x && x < 5.0 - eps) {
        x += eps;
    } else if x > 5.0 || (y < x && x > eps) {
        x -= eps;
    }
    if y < 0.0 || (x > y && y < 6.0 - eps) {
        y += eps;
    } else if y > 6.0 || (x < y && y > eps) {
        y -= eps;
    }

    if (0.0..=5.0).contains(&x) && (0.0..=6.0).contains(&y) {
        let ix = (x.floor() as i64).clamp(0, 4);
        let iy = (y.floor() as i64).clamp(0, 5);
        if iy == ix || iy == ix + 1 {
            let rhombus = ix + iy;
            let top = x - ix as f64 > y - iy as f64;
            let pair: Option<(usize, usize)> = match rhombus {
                0 => Some((0, 5)), 2 => Some((1, 6)), 4 => Some((2, 7)), 6 => Some((3, 8)), 8 => Some((4, 9)),
                1 => Some((10, 15)), 3 => Some((11, 16)), 5 => Some((12, 17)), 7 => Some((13, 18)), 9 => Some((14, 19)),
                _ => None,
            };
            if let Some((t, bt)) = pair {
                return Some(if top { t } else { bt });
            }
        }
    }
    None
}

/// Project a geographic point (degrees) to `(face, x, y)` in 5x6 space.
pub fn project_point(
    geom: &GridGeometry,
    authalic: bool,
    azimuth_deg: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> (usize, f64, f64) {
    let lon = (lon_deg - azimuth_deg) * DEG2RAD;
    let lat_rad = lat_deg * DEG2RAD;
    let lat = if authalic { lat_geodetic_to_authalic(geom, lat_rad) } else { lat_rad };
    let v3d = geo_to_dggal_cart(lat, lon);
    let face = find_face(geom, v3d);
    let [x, y] = forward_ico_face(geom, face, v3d);
    (face, x, y)
}

/// Inverse: `(x, y)` in 5x6 space (+ optional face) -> `(lat, lon)` degrees.
pub fn unproject_point(
    geom: &GridGeometry,
    authalic: bool,
    azimuth_deg: f64,
    x: f64,
    y: f64,
    face: Option<usize>,
) -> (f64, f64) {
    let mut vx = x;
    let mut vy = y;
    if vx < 0.0 && vy < 1.0 {
        vx += 5.0; vy += 5.0;
    } else if vx > 5.0 && vy > 5.0 {
        vx -= 5.0; vy -= 5.0;
    } else if vx > 5.0 && vy > 5.0 - 1e-10 {
        vx -= 5.0; vy = 0.0;
    } else if vy > 6.0 && vx > 5.0 - 1e-10 {
        vy -= 5.0; vx = 0.0;
    } else if vy < 0.0 && vx < 1e-10 {
        vx = 5.0; vy += 5.0;
    }

    let face = match face {
        Some(f) => f,
        None => match get_face(vx, vy) {
            Some(f) => f,
            None => return (0.0, 0.0),
        },
    };

    let p3d = inverse_ico_face(geom, face, [vx, vy]);
    let [lat, lon] = dggal_to_geo(p3d[0], p3d[1], p3d[2]);
    let lat_geo = if authalic { lat_authalic_to_geodetic(geom, lat) } else { lat };

    let mut lon_n = lon;
    if lon_n > PI { lon_n -= TWO_PI; }
    if lon_n < -PI { lon_n += TWO_PI; }

    (lat_geo * RAD2DEG, lon_n * RAD2DEG + azimuth_deg)
}

#[cfg(test)]
mod tests {
    use super::*;

    // IGEO7 defaults
    fn igeo7_geom() -> GridGeometry {
        build_geometry(31.7174744114611, -11.20)
    }

    #[test]
    fn project_unproject_roundtrip() {
        let g = igeo7_geom();
        for &(lat, lon) in &[(38.7223, -9.1393), (35.6762, 139.6503), (-33.8688, 151.2093)] {
            let (face, x, y) = project_point(&g, true, 0.0, lat, lon);
            let (rlat, rlon) = unproject_point(&g, true, 0.0, x, y, Some(face));
            assert!((rlat - lat).abs() < 1e-7, "lat {rlat} vs {lat}");
            let dlon = (((rlon - lon + 180.0).rem_euclid(360.0)) - 180.0).abs();
            assert!(dlon < 1e-7, "lon {rlon} vs {lon}");
        }
    }

    #[test]
    fn face_is_valid_index() {
        let g = igeo7_geom();
        let (face, _x, _y) = project_point(&g, true, 0.0, 0.0, 0.0);
        assert!(face < 20);
    }
}
