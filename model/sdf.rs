//! The WH-1000XM3 as signed distance fields, in centimeters.
//!
//! An earcup lives in its own space: `u` runs front to back, `v` up along the cup and `w` out of
//! the ear. The left and right cups are the same shape, mirrored by their transforms. The
//! headband lives in world space: `x` right, `y` up, `z` toward the viewer.

pub type P = [f32; 3];
pub type Matrix = [f32; 16];

/// Which transform a mesh is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The housing, touch plate, yoke and driver. Drawn once per side.
    Cup,
    /// The ear cushion, which opens on a hinge. Drawn once per side.
    Cushion,
    /// The left cup's buttons and headphone jack.
    Left,
    /// The right cup's USB-C port.
    Right,
    Band,
}

/// What a point on the model belongs to. The discriminants are shared with `scene.wgsl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Region {
    Shell = 0,
    Plate = 1,
    Yoke = 2,
    Cushion = 3,
    Lip = 4,
    Fabric = 5,
    Driver = 6,
    PowerButton = 7,
    NoiseButton = 8,
    JackRing = 9,
    Jack = 10,
    UsbPort = 11,
    UsbRing = 12,
    Crown = 13,
    Pad = 14,
    Arm = 15,
    Spring = 16,
}

/// The headband's center line: an ellipse with these radii around the world origin.
const BAND: (f32, f32) = (7.4, 7.6);
/// Where the headband meets the yokes, as an angle from the crown.
const JOINT: f32 = 1.745;
/// The outline of an earcup.
const CUP: (f32, f32) = (3.75, 4.55);

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth maximum: an intersection whose edge is rounded by about `k`.
fn smax(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.max(b) + h * h * k * 0.25
}

/// Smooth minimum: a union with a fillet of about `k`.
fn smin(a: f32, b: f32, k: f32) -> f32 {
    -smax(-a, -b, k)
}

/// Approximate signed distance to an ellipse; exact on its axes and near its edge.
fn ellipse(x: f32, y: f32, (a, b): (f32, f32)) -> f32 {
    let k0 = (x / a).hypot(y / b);
    if k0 < 0.05 {
        return -a.min(b);
    }
    let k1 = (x / (a * a)).hypot(y / (b * b)).max(1e-5);
    k0 * (k0 - 1.0) / k1
}

/// A rounded rectangle around the origin.
fn round_rect(x: f32, y: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let (qx, qy) = (x.abs() - hx + r, y.abs() - hy + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// The cup housing: a barrel that chamfers in to the flat outer face.
fn housing([u, v, w]: P) -> f32 {
    let d = ellipse(u, v, CUP);
    let barrel = d + 0.05 * (w - 0.7) * (w - 0.7);
    let chamfer = ((d + 0.05) * 0.80 + (w - 1.42) * 0.86) / 1.175;
    let top = w - 2.28 + 0.012 * (u * u + v * v) * 0.35;
    let side = smax(smax(barrel, chamfer, 0.55), top, 0.45);
    smax(side, -(w + 0.28), 0.30)
}

/// The touch sensor panel, a shallow disc proud of the housing.
fn plate([u, v, w]: P) -> f32 {
    let d = ellipse(u, v + 0.30, (2.72, 3.12));
    let top = w - 2.36 + 0.010 * (u * u + v * v) * 0.35;
    smax(smax(d, top, 0.16), -(w - 1.6), 0.05)
}

/// The yoke: a skin over the top half of the housing that flares up into the headband.
fn yoke(p: P) -> f32 {
    let [u, v, w] = p;
    // The skin: just outside the housing, open around the face, ending in two arms.
    let d = ellipse(u, v, CUP);
    let opening = -0.60 - d + 0.10 * smoothstep(1.0, -1.0, v);
    let arms = 0.55 - v - 0.16 * (u.abs() - 3.0).max(0.0);
    let mut skin = smax(housing(p) - 0.13, opening, 0.18);
    skin = smax(skin, arms, 0.45);
    skin = smax(skin, 0.30 - w, 0.18);

    // The neck: tapers from the cup's shoulders to the width of the headband.
    let taper = 1.0 - smoothstep(2.7, 5.9, v);
    let half_width = 1.30 + 1.62 * taper.powf(1.7);
    let s = smoothstep(3.4, 6.1, v);
    let (center, half) = (mix(0.98, 0.72, s), mix(0.80, 0.34, s));
    let bow = 0.055 * u * u * (1.0 - s * 0.5);
    let slab = (w - center + bow).abs() - half;
    let mut neck = smax((u.abs() - half_width) * 0.80, slab, 0.30);
    neck = smax(neck, v - 6.5, 0.12);
    neck = smax(neck, 3.45 - v, 1.10);
    neck = smax(neck, opening, 0.18);
    smin(skin, neck, 0.80)
}

/// The ear cushion: a soft ring with an open middle.
fn cushion([u, v, w]: P) -> f32 {
    let d = ellipse(u, v, CUP);
    let pillow = 0.05 * (w + 1.4) * (w + 1.4);
    round_rect(d + 1.02 + pillow, w + 1.42, 0.98, 1.05, 0.90)
}

/// The ring the cushion clips on with.
fn lip([u, v, w]: P) -> f32 {
    let d = ellipse(u, v, CUP);
    let ring = smax(d + 0.24, -1.55 - d, 0.05);
    smax(ring, (w + 0.36).abs() - 0.16, 0.05)
}

/// The acoustic fabric at the bottom of the cushion's opening.
fn fabric([u, v, w]: P) -> f32 {
    let d = ellipse(u, v, CUP);
    smax(d + 1.2, (w + 0.98).abs() - 0.10, 0.05)
}

/// The 40 mm driver under the cushion: a rim, a cone and a dust cap.
fn driver([u, v, w]: P) -> f32 {
    let r = u.hypot(v);
    let cone = mix(0.34, 0.54, (r - 0.62) / 0.90);
    let cap = 0.34 + 0.20 * (1.0 - (r / 0.62).powi(2));
    let height = if r < 0.62 { cap } else { mix(cone, 0.66, smoothstep(1.50, 1.68, r)) };
    let face = (-w - height) * 0.75;
    smax(smax(face, r - 1.98, 0.08), w + 0.1, 0.02)
}

/// A pill lying on the housing's side wall, centered at the outline angle `angle`.
fn side_pill([u, v, w]: P, angle: f32, center_w: f32, half: [f32; 2], proud: f32) -> f32 {
    let (cu, cv) = (CUP.0 * angle.cos(), CUP.1 * angle.sin());
    let (nu, nv) = (cu / (CUP.0 * CUP.0), cv / (CUP.1 * CUP.1));
    let n = nu.hypot(nv);
    let (nu, nv) = (nu / n, nv / n);
    let (du, dv) = (u - cu, v - cv);
    let tangent = du * -nv + dv * nu;
    let out = du * nu + dv * nv;
    let face = round_rect(tangent, w - center_w, half[0], half[1], half[1].min(half[0]));
    smax(face, out.abs() - proud, 0.05)
}

/// A torus around a hole in the housing's side wall.
fn side_ring(p: P, angle: f32, center_w: f32, half: [f32; 2], wire: f32) -> f32 {
    let face = side_pill(p, angle, center_w, half, 0.06);
    let hole = side_pill(p, angle, center_w, [half[0] - wire, half[1] - wire], 1.0);
    face.max(-hole)
}

/// Headband coordinates: height over the center line, and the angle from the crown.
fn band([x, y, _]: P) -> (f32, f32) {
    (ellipse(x, y, BAND), (x.abs() / BAND.0).atan2(y / BAND.1))
}

fn crown(p: P) -> f32 {
    let (e, t) = band(p);
    let half = mix(1.60, 1.44, smoothstep(0.0, 0.95, t));
    let bow = 0.045 * p[2] * p[2];
    let strip = round_rect(e - 0.14 + bow, p[2], 0.29, half, 0.24);
    smax(strip, (t - 0.93) * 7.2, 0.10)
}

fn pad(p: P) -> f32 {
    let (e, t) = band(p);
    let thick = mix(0.50, 0.26, smoothstep(0.35, 0.90, t));
    let strip = round_rect(e + 0.12 + thick, p[2], thick, 1.40, thick.min(0.42));
    smax(strip, (t - 0.87) * 7.2, 0.30)
}

fn arm(p: P) -> f32 {
    let (e, t) = band(p);
    let half = mix(1.42, 1.30, smoothstep(0.95, JOINT, t));
    let bow = 0.045 * p[2] * p[2];
    let strip = round_rect(e + bow, p[2], 0.33, half, 0.22);
    smax(smax(strip, (0.948 - t) * 7.2, 0.10), (t - JOINT + 0.006) * 7.4, 0.08)
}

/// The steel spring showing in the seam between the crown and the arms.
fn spring(p: P) -> f32 {
    let (e, t) = band(p);
    smax(round_rect(e, p[2], 0.17, 1.22, 0.1), (t - 1.70) * 7.4, 0.05)
}

const DEG: f32 = std::f32::consts::PI / 180.0;

/// Column-major `a * b`.
pub fn multiply(a: Matrix, b: Matrix) -> Matrix {
    std::array::from_fn(|i| (0..4).map(|k| a[k * 4 + i % 4] * b[i / 4 * 4 + k]).sum())
}

/// A turn by `angle` around the axis parallel to `v` through `(u, w)`, in cup space.
fn hinge(u: f32, w: f32, angle: f32) -> Matrix {
    let (sin, cos) = angle.sin_cos();
    [cos, 0.0, -sin, 0.0, 0.0, 1.0, 0.0, 0.0, sin, 0.0, cos, 0.0, u - u * cos - w * sin, 0.0, w + u * sin - w * cos, 1.0]
}

/// Places the cup on `side` (1 right, -1 left) in the world, turned on its yoke by `swivel`
/// radians: a quarter turn lays it flat, touch plate to the front.
pub fn cup_matrix(side: f32, swivel: f32) -> Matrix {
    let (sin, cos) = (10.0 * DEG).sin_cos();
    let (v, w) = ([side * sin, cos], [side * cos, -sin]);
    let joint = [side * BAND.0 * JOINT.sin(), BAND.1 * JOINT.cos()];
    let at: [f32; 2] = std::array::from_fn(|i| joint[i] - 6.5 * v[i] - 0.72 * w[i]);
    let rest = [0.0, 0.0, 1.0, 0.0, v[0], v[1], 0.0, 0.0, w[0], w[1], 0.0, 0.0, at[0], at[1], 0.0, 1.0];
    multiply(rest, hinge(0.0, 0.72, swivel))
}

/// The cushion on `side`, opened like a door by `door` radians.
#[allow(dead_code)] // The build script only needs it closed.
pub fn cushion_matrix(side: f32, swivel: f32, door: f32) -> Matrix {
    multiply(cup_matrix(side, swivel), hinge(-3.6, -0.30, door))
}

/// Maps a world point into the space `m` places. `m` must be a rotation or reflection plus a
/// translation, which all of the model's transforms are.
pub fn into_local(m: &Matrix, [x, y, z]: P) -> P {
    turn_local(m, [x - m[12], y - m[13], z - m[14]])
}

/// [`into_local`] for a direction.
pub fn turn_local(m: &Matrix, [x, y, z]: P) -> P {
    std::array::from_fn(|axis| x * m[axis * 4] + y * m[axis * 4 + 1] + z * m[axis * 4 + 2])
}

/// A whole cup, with or without its cushion, for ambient occlusion.
fn cup_solid(p: P, cushioned: bool) -> f32 {
    // Far from the cup its bounding sphere is close enough.
    let far = (p[0].powi(2) + (p[1] - 1.0).powi(2) + p[2].powi(2)).sqrt() - 6.4;
    if far > 1.5 {
        return far;
    }
    let cup = housing(p).min(plate(p)).min(yoke(p)).min(driver(p));
    if cushioned { cup.min(cushion_solid(p)) } else { cup }
}

fn cushion_solid(p: P) -> f32 {
    cushion(p).min(lip(p)).min(fabric(p))
}

/// Everything in world space at rest, for ambient occlusion.
#[allow(dead_code)] // Only the build script bakes occlusion.
pub fn solid(p: P, cushioned: bool) -> f32 {
    thread_local!(static CUPS: [Matrix; 2] = [cup_matrix(1.0, 0.0), cup_matrix(-1.0, 0.0)]);
    let cups = CUPS.with(|cups| cup_solid(into_local(&cups[0], p), cushioned).min(cup_solid(into_local(&cups[1], p), cushioned)));
    cups.min(crown(p)).min(pad(p)).min(arm(p)).min(spring(p))
}

/// Everything but one cushion, posed: both cups, the other cushion and the headband.
#[cfg(test)]
pub fn rest(p: P, cups: &[Matrix; 2], cushion: &Matrix) -> f32 {
    let cup = |m| cup_solid(into_local(m, p), false);
    let q = into_local(cushion, p);
    let band = crown(p).min(pad(p)).min(arm(p)).min(spring(p));
    cup(&cups[0]).min(cup(&cups[1])).min(cushion_solid(q)).min(band)
}

pub type Sdf = Box<dyn Fn(P) -> f32 + Send + Sync>;

/// One piece of the model.
pub struct Piece {
    pub part: Part,
    pub region: Region,
    pub field: Sdf,
    pub min: P,
    pub max: P,
    /// The mesh's resolution.
    #[allow(dead_code)] // Only the build script meshes.
    pub cell: f32,
}

pub fn pieces() -> Vec<Piece> {
    use Part::*;
    let rear = |degrees: f32| (180.0 + degrees) * DEG;
    let piece = |part, region, field: Sdf, min, max, cell| Piece { part, region, field, min, max, cell };
    vec![
        piece(Cup, Region::Shell, Box::new(housing), [-4.1, -4.9, -0.6], [4.1, 4.9, 2.6], 0.080),
        piece(Cup, Region::Plate, Box::new(plate), [-3.0, -3.8, 1.4], [3.0, 3.2, 2.6], 0.060),
        piece(Cup, Region::Yoke, Box::new(yoke), [-4.3, -0.4, -0.2], [4.3, 6.8, 2.7], 0.062),
        piece(Cup, Region::Driver, Box::new(driver), [-2.2, -2.2, -0.9], [2.2, 2.2, 0.0], 0.036),
        piece(Cushion, Region::Cushion, Box::new(cushion), [-4.1, -4.9, -2.7], [4.1, 4.9, -0.2], 0.080),
        piece(Cushion, Region::Lip, Box::new(lip), [-3.9, -4.7, -0.7], [3.9, 4.7, -0.1], 0.080),
        piece(Cushion, Region::Fabric, Box::new(fabric), [-3.0, -3.8, -1.3], [3.0, 3.8, -0.7], 0.080),
        piece(
            Left,
            Region::PowerButton,
            Box::new(move |p| side_pill(p, rear(24.0), 0.72, [0.46, 0.17], 0.09)),
            [-4.2, -3.0, 0.3],
            [-2.6, -0.8, 1.2],
            0.022,
        ),
        piece(
            Left,
            Region::NoiseButton,
            Box::new(move |p| side_pill(p, rear(46.0), 0.72, [0.62, 0.17], 0.09)),
            [-3.7, -4.3, 0.3],
            [-1.6, -2.2, 1.2],
            0.022,
        ),
        piece(
            Left,
            Region::JackRing,
            Box::new(move |p| side_ring(p, rear(80.0), 0.62, [0.24, 0.24], 0.06)),
            [-1.3, -4.9, 0.2],
            [0.0, -4.1, 1.1],
            0.018,
        ),
        piece(
            Left,
            Region::Jack,
            Box::new(move |p| side_pill(p, rear(80.0), 0.62, [0.19, 0.19], 0.025)),
            [-1.3, -4.9, 0.2],
            [0.0, -4.1, 1.1],
            0.018,
        ),
        piece(
            Right,
            Region::UsbPort,
            Box::new(move |p| side_pill(p, rear(80.0), 0.62, [0.47, 0.16], 0.03)),
            [-1.6, -4.9, 0.3],
            [0.2, -4.1, 1.0],
            0.018,
        ),
        piece(
            Right,
            Region::UsbRing,
            Box::new(move |p| side_ring(p, rear(80.0), 0.62, [0.54, 0.22], 0.07)),
            [-1.6, -4.9, 0.3],
            [0.2, -4.1, 1.0],
            0.018,
        ),
        piece(Band, Region::Crown, Box::new(crown), [-6.7, 3.6, -1.9], [6.7, 8.3, 1.9], 0.075),
        piece(Band, Region::Pad, Box::new(pad), [-6.4, 3.6, -1.7], [6.4, 7.8, 1.7], 0.075),
        piece(Band, Region::Arm, Box::new(arm), [-8.0, -1.8, -1.7], [8.0, 5.0, 1.7], 0.075),
        piece(Band, Region::Spring, Box::new(spring), [-7.8, -1.5, -1.5], [7.8, 7.9, 1.5], 0.090),
    ]
}
