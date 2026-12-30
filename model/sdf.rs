//! The WH-1000XM3 through XM6 as signed distance fields, in centimeters.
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Generation {
    #[default]
    Xm3,
    Xm4,
    Xm5,
    Xm6,
}

impl Generation {
    pub const ALL: [Self; 4] = [Self::Xm3, Self::Xm4, Self::Xm5, Self::Xm6];

    pub fn modern(self) -> bool {
        matches!(self, Self::Xm5 | Self::Xm6)
    }

    pub fn outline(self) -> (f32, f32) {
        match self {
            Self::Xm3 => (3.75, 4.55),
            Self::Xm4 => (3.78, 4.63),
            Self::Xm5 => (3.88, 4.80),
            Self::Xm6 => (3.96, 4.84),
        }
    }

    fn radii(self) -> (f32, f32) {
        if self.modern() { (8.42, 7.6) } else { (7.4, 7.6) }
    }

    fn pivot(self) -> f32 {
        if self.modern() { 1.86 } else { 0.72 }
    }

    pub fn driver_scale(self) -> f32 {
        if self.modern() { 0.75 } else { 1.0 }
    }
}

/// Where the headband meets the yokes, as an angle from the crown.
const JOINT: f32 = 1.745;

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

impl Generation {
    /// The baffle and the lower shell. The older cups have a second, stepped bezel inside the fork.
    fn housing(self, [u, v, w]: P) -> f32 {
        let d = ellipse(u, v, self.outline());
        let wall = d + 0.055 * (w - 0.55).powi(2);
        let back = -0.28 - w;
        if self.modern() {
            // A continuous shoulder rolls in from the parting line to the flat touch surface.
            let slope = if self == Self::Xm6 { 1.22 } else { 1.03 };
            let bevel = (d + (w - 1.12) * slope + 0.065 * v) * 0.64;
            let shoulder = smax(wall, bevel, 0.84);
            return smax(smax(shoulder, w - 2.37, 0.22), back, 0.32);
        }
        let case = smax(smax(wall, w - 1.36, 0.28), back, 0.36);
        let bezel = ellipse(u, v + 0.18, (3.39, 3.98));
        let slope = (bezel + 0.74 * (w - 1.54)) * 0.8;
        let dome = smax(smax(bezel, slope, 0.26), w - 2.31, 0.24);
        smin(case, dome.max(0.9 - w), 0.145)
    }

    fn plate(self, [u, v, w]: P) -> f32 {
        let (a, b) = match self {
            Self::Xm3 => (2.76, 2.94),
            Self::Xm4 => (2.80, 3.02),
            Self::Xm5 => (2.62, 3.08),
            Self::Xm6 => (2.44, 2.70),
        };
        let d = ellipse(u, v + if self.modern() { 0.39 } else { 0.26 }, (a, b));
        let top = if self.modern() { 2.395 } else { 2.36 };
        let rim = if self.modern() { 0.07 } else { 0.14 };
        smax(smax(d, w - top + 0.0015 * (u * u + v * v), rim), 1.78 - w, 0.09)
    }

    fn yoke(self, [u, v, w]: P) -> f32 {
        if self.modern() {
            return self.stem([u, v, w]);
        }
        // A flat arch around the bezel. The tips are rounded in elevation as well as in profile.
        let outer = ellipse(u, v, (3.90, 4.78));
        let inner = ellipse(u, v + 0.16, (3.435, 3.98));
        let tip = 0.12 - v;
        let fork = smax(smax(outer, -inner, 0.12), tip, 0.74);
        let depth = (w - 1.34 + 0.020 * u * u).abs() - 0.545;
        let prongs = smax(fork, depth, 0.34);

        // Flow from the two prongs into the broad folding joint.
        let rise = smoothstep(3.0, 5.88, v);
        let width = 1.265 + 0.37 * (5.52 - v).max(0.0).powi(2);
        let thick = mix(0.545, 0.36, rise);
        let center = mix(1.34, 0.72, rise);
        let slab = (w - center + mix(0.020, 0.045, rise) * u * u).abs() - thick;
        let neck = smax((u.abs() - width) * 0.82, slab, 0.28);
        let neck = smax(smax(neck, v - 6.46, 0.09), 3.50 - v, 0.80);
        smax(smin(prongs, neck, 0.42), -inner, 0.10)
    }

    /// The XM5 has an uninterrupted slider. The XM6 splits around a diagonal pivot.
    fn stem(self, [u, v, w]: P) -> f32 {
        let folding = self == Self::Xm6;
        let bottom = if folding { 3.07 } else { 2.74 };
        let t = smoothstep(bottom, 6.42, v);
        let width = mix(if folding { 0.48 } else { 0.56 }, 0.50, t);
        let center = mix(2.42, self.pivot(), t);
        let section = round_rect(u, w - center, width, mix(0.33, 0.46, t), 0.32);
        let rod = smax(smax(section, bottom - v, 0.23), v - 6.47, 0.07);
        let hub = round_rect(u.hypot(v - 3.68), w - 1.89, 0.46, 0.42, 0.12);
        let stem = smin(rod, hub, 0.065);
        if !folding {
            return stem;
        }
        let cut = (v - 5.42 - 0.58 * (w - center)).abs();
        let groove = smax(stem, 0.048 - cut, 0.032);
        let collar = round_rect(u, w - center, 0.474, 0.414, 0.32).max(cut - 0.1);
        let pin = round_rect((w - center).hypot(v - 5.42), u, 0.206, 0.515, 0.045);
        groove.min(collar).min(pin)
    }

    /// The foam rolls into a narrower welt where the cover tucks under the cup.
    fn cushion(self, [u, v, w]: P) -> f32 {
        let d = ellipse(u, v, self.outline());
        let (width, depth) = match self {
            Self::Xm3 => (0.97, 1.04),
            Self::Xm4 => (1.025, 1.105),
            Self::Xm5 => (0.97, 1.025),
            Self::Xm6 => (1.04, 1.09),
        };
        let z = w + 0.365 + depth;
        let inset = 0.045 * z * z + 0.10 * smoothstep(0.3, 1.0, z);
        round_rect(d + width + inset, z, width, depth, 0.80)
    }

    /// The ring the cushion clips on with.
    fn lip(self, [u, v, w]: P) -> f32 {
        let d = ellipse(u, v, self.outline());
        let ring = smax(d + 0.22, -1.55 - d, 0.05);
        smax(ring, (w + 0.36).abs() - 0.16, 0.05)
    }

    /// The acoustic fabric at the bottom of the cushion's opening.
    fn fabric(self, [u, v, w]: P) -> f32 {
        let d = ellipse(u, v, self.outline());
        smax(d + 1.2, (w + 0.98).abs() - 0.10, 0.05)
    }

    /// The 40 or 30 mm driver under the cushion: a rim, a cone and a dust cap.
    fn driver(self, [u, v, w]: P) -> f32 {
        let r = u.hypot(v) / self.driver_scale();
        let cone = mix(0.34, 0.54, (r - 0.62) / 0.90);
        let cap = 0.34 + 0.20 * (1.0 - (r / 0.62).powi(2));
        let height = if r < 0.62 { cap } else { mix(cone, 0.66, smoothstep(1.50, 1.68, r)) };
        let face = (-w - height) * 0.75;
        smax(smax(face, (r - 1.98) * self.driver_scale(), 0.08), w + 0.1, 0.02)
    }

    /// A pill lying on the housing's side wall, centered at the outline angle `angle`.
    fn side_pill(self, [u, v, w]: P, angle: f32, center_w: f32, half: [f32; 2], proud: f32) -> f32 {
        let cup = self.outline();
        let (cu, cv) = (cup.0 * angle.cos(), cup.1 * angle.sin());
        let (nu, nv) = (cu / (cup.0 * cup.0), cv / (cup.1 * cup.1));
        let n = nu.hypot(nv);
        let (nu, nv) = (nu / n, nv / n);
        let (du, dv) = (u - cu, v - cv);
        let tangent = du * -nv + dv * nu;
        let out = du * nu + dv * nv;
        let face = round_rect(tangent, w - center_w, half[0], half[1], half[1].min(half[0]));
        smax(face, out.abs() - proud, 0.05)
    }

    /// A torus around a hole in the housing's side wall.
    fn side_ring(self, p: P, angle: f32, center_w: f32, half: [f32; 2], wire: f32) -> f32 {
        let face = self.side_pill(p, angle, center_w, half, 0.06);
        let hole = self.side_pill(p, angle, center_w, [half[0] - wire, half[1] - wire], 1.0);
        face.max(-hole)
    }

    /// Headband coordinates: height over the center line, and the angle from the crown.
    fn band(self, [x, y, _]: P) -> (f32, f32) {
        let radii = self.radii();
        (ellipse(x, y, radii), (x.abs() / radii.0).atan2(y / radii.1))
    }

    fn crown(self, p: P) -> f32 {
        let (e, t) = self.band(p);
        let z = p[2];
        if self.modern() {
            // The wider XM6 band has a flatter top and more padding at the back.
            let (width, offset) = if self == Self::Xm6 { (1.27, 0.19 * t.cos()) } else { (0.94, 0.0) };
            let strip = round_rect(e + 0.055, z + offset, 0.67, width, 0.63);
            return smax(strip, (t - 1.635) * 7.6, 0.14);
        }
        let half = mix(1.57, 1.39, smoothstep(0.0, 0.89, t));
        let strip = round_rect(e - 0.08 + 0.038 * z * z, z, 0.41, half, 0.38);
        smax(strip, (t - 0.87) * 7.2, 0.12)
    }

    fn pad(self, p: P) -> f32 {
        let (e, t) = self.band(p);
        let thick = mix(if self == Self::Xm4 { 0.42 } else { 0.48 }, 0.22, smoothstep(0.25, 0.88, t));
        let strip = round_rect(e + 0.18 + thick, p[2], thick, 1.36, thick.min(0.42));
        smax(strip, (t - 0.87) * 7.2, 0.30)
    }

    fn arm(self, p: P) -> f32 {
        let (e, t) = self.band(p);
        let z = p[2];
        if self.modern() {
            let half = if self == Self::Xm6 { 1.19 } else { 0.91 };
            let cap = round_rect(e + 0.045, z, 0.635, half, 0.595);
            return smax(smax(cap, (1.636 - t) * 7.6, 0.075), (t - JOINT) * 7.6, 0.22);
        }
        let half = mix(1.39, 1.265, smoothstep(0.95, JOINT, t));
        let bow = 0.045 * z * z;
        let end = (t - JOINT + 0.004) * 7.4;
        let strip = round_rect(e + bow, z, 0.355, half, 0.23);
        let slider = smax(smax(strip, (0.972 - t) * 7.2, 0.075), end, 0.075);
        let cuff = round_rect(e + bow, z, 0.405, 1.415, 0.26);
        slider.min(smax(cuff, (t - 0.92).abs() * 7.2 - 0.327, 0.065))
    }

    /// A dark core visible between the sliding sections.
    fn spring(self, p: P) -> f32 {
        let (e, t) = self.band(p);
        let (z, start) = if self.modern() { (0.46, 1.58) } else { (1.16, 0.82) };
        smax(round_rect(e, p[2], 0.20, z, 0.125), (start - t).max(t - JOINT - 0.015) * 7.4, 0.05)
    }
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

impl Generation {
    /// Places the cup on `side` (1 right, -1 left) in the world, turned on its yoke by `swivel`
    /// radians: a quarter turn lays it flat, touch plate to the front.
    pub fn cup_matrix(self, side: f32, swivel: f32) -> Matrix {
        let (sin, cos) = (10.0 * DEG).sin_cos();
        let (v, w) = ([side * sin, cos], [side * cos, -sin]);
        let (a, b) = self.radii();
        let joint = [side * a * JOINT.sin(), b * JOINT.cos()];
        let at: [f32; 2] = std::array::from_fn(|i| joint[i] - 6.5 * v[i] - self.pivot() * w[i]);
        let rest = [0.0, 0.0, 1.0, 0.0, v[0], v[1], 0.0, 0.0, w[0], w[1], 0.0, 0.0, at[0], at[1], 0.0, 1.0];
        multiply(rest, hinge(0.0, self.pivot(), swivel))
    }

    /// The cushion on `side`, opened like a door by `door` radians.
    #[allow(dead_code)] // The build script only needs it closed.
    pub fn cushion_matrix(self, side: f32, swivel: f32, door: f32) -> Matrix {
        multiply(self.cup_matrix(side, swivel), hinge(0.15 - self.outline().0, -0.30, door))
    }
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

impl Generation {
    fn cup_solid(self, p: P, cushioned: bool) -> f32 {
        let far = (p[0].powi(2) + (p[1] - 1.0).powi(2) + p[2].powi(2)).sqrt() - 6.4;
        if far > 1.5 {
            return far;
        }
        let cup = self.housing(p).min(self.plate(p)).min(self.yoke(p)).min(self.driver(p));
        if cushioned { cup.min(self.cushion_solid(p)) } else { cup }
    }

    fn cushion_solid(self, p: P) -> f32 {
        self.cushion(p).min(self.lip(p)).min(self.fabric(p))
    }

    fn band_solid(self, p: P) -> f32 {
        if p[1] < -2.0 {
            return -1.65 - p[1];
        }
        let d = self.crown(p).min(self.arm(p)).min(self.spring(p));
        if self.modern() { d } else { d.min(self.pad(p)) }
    }

    /// Everything in world space at rest, for ambient occlusion.
    #[allow(dead_code)] // Only the build script bakes occlusion.
    pub fn solid(self, p: P, cups: &[Matrix; 2], cushioned: bool) -> f32 {
        let cup = |m| self.cup_solid(into_local(m, p), cushioned);
        cup(&cups[0]).min(cup(&cups[1])).min(self.band_solid(p))
    }

    #[cfg(test)]
    pub fn rest(self, p: P, cups: &[Matrix; 2], cushion: &Matrix) -> f32 {
        self.solid(p, cups, false).min(self.cushion_solid(into_local(cushion, p)))
    }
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

pub fn pieces(g: Generation) -> Vec<Piece> {
    use Part::*;
    let rear = |degrees: f32| (180.0 + degrees) * DEG;
    let piece = |part, region, field: Sdf, min, max, cell| Piece { part, region, field, min, max, cell };
    let yoke = if g.modern() {
        piece(Cup, Region::Yoke, Box::new(move |p| g.yoke(p)), [-0.8, 2.4, 1.1], [0.8, 6.8, 3.0], 0.028)
    } else {
        piece(Cup, Region::Yoke, Box::new(move |p| g.yoke(p)), [-4.3, -0.4, -0.2], [4.3, 6.8, 2.7], 0.056)
    };
    let mut parts = vec![
        piece(Cup, Region::Shell, Box::new(move |p| g.housing(p)), [-4.2, -5.15, -0.6], [4.2, 5.15, 2.6], 0.080),
        piece(Cup, Region::Plate, Box::new(move |p| g.plate(p)), [-3.0, -3.8, 1.4], [3.0, 3.2, 2.6], 0.060),
        yoke,
        piece(Cup, Region::Driver, Box::new(move |p| g.driver(p)), [-2.2, -2.2, -0.9], [2.2, 2.2, 0.0], 0.036),
        piece(Cushion, Region::Cushion, Box::new(move |p| g.cushion(p)), [-4.2, -5.15, -2.7], [4.2, 5.15, -0.2], 0.080),
        piece(Cushion, Region::Lip, Box::new(move |p| g.lip(p)), [-4.1, -5.0, -0.7], [4.1, 5.0, -0.1], 0.080),
        piece(Cushion, Region::Fabric, Box::new(move |p| g.fabric(p)), [-3.1, -4.0, -1.3], [3.1, 4.0, -0.7], 0.080),
        piece(
            Left,
            Region::PowerButton,
            Box::new(move |p| g.side_pill(p, rear(24.0), 0.72, if g == Generation::Xm6 { [0.32; 2] } else { [0.46, 0.17] }, 0.09)),
            [-4.2, -3.0, 0.2],
            [-2.6, -0.8, 1.2],
            0.022,
        ),
        piece(
            Left,
            Region::NoiseButton,
            Box::new(move |p| g.side_pill(p, rear(46.0), 0.72, [0.62, 0.17], 0.09)),
            [-3.7, -4.3, 0.3],
            [-1.6, -2.2, 1.2],
            0.022,
        ),
        piece(
            Left,
            Region::JackRing,
            Box::new(move |p| g.side_ring(p, rear(80.0), 0.62, [0.24, 0.24], 0.06)),
            [-1.3, -5.2, 0.2],
            [0.0, -4.1, 1.1],
            0.018,
        ),
        piece(
            Left,
            Region::Jack,
            Box::new(move |p| g.side_pill(p, rear(80.0), 0.62, [0.19, 0.19], 0.025)),
            [-1.3, -5.2, 0.2],
            [0.0, -4.1, 1.1],
            0.018,
        ),
        piece(
            Right,
            Region::UsbPort,
            Box::new(move |p| g.side_pill(p, rear(80.0), 0.62, [0.47, 0.16], 0.03)),
            [-1.6, -5.2, 0.3],
            [0.2, -4.1, 1.0],
            0.018,
        ),
        piece(
            Right,
            Region::UsbRing,
            Box::new(move |p| g.side_ring(p, rear(80.0), 0.62, [0.54, 0.22], 0.07)),
            [-1.6, -5.2, 0.3],
            [0.2, -4.1, 1.0],
            0.018,
        ),
    ];
    let (x, y) = if g.modern() { (9.4, -0.9) } else { (6.7, 3.6) };
    parts.push(piece(Band, Region::Crown, Box::new(move |p| g.crown(p)), [-x, y, -1.9], [x, 8.6, 1.9], 0.075));
    if !g.modern() {
        parts.push(piece(Band, Region::Pad, Box::new(move |p| g.pad(p)), [-6.4, 3.6, -1.7], [6.4, 7.8, 1.7], 0.075));
    }
    parts.push(piece(Band, Region::Arm, Box::new(move |p| g.arm(p)), [-9.4, -1.8, -1.7], [9.4, 5.3, 1.7], 0.067));
    parts.push(piece(Band, Region::Spring, Box::new(move |p| g.spring(p)), [-9.0, -1.8, -1.5], [9.0, 5.7, 1.5], 0.075));
    parts
}
