//! The headphone model: the mesh `build.rs` made, and the fields it came from for hit testing.

#[path = "../model/sdf.rs"]
mod sdf;

pub use sdf::{Generation, Matrix, P, Part, Region, into_local, multiply, turn_local};

use std::sync::OnceLock;

/// Vertex and index data, and each part's index range.
pub mod mesh {
    use super::Generation;
    use std::ops::Range;

    pub struct Mesh {
        pub vertices: &'static [u8],
        pub indices: &'static [u8],
        pub cup: Range<u32>,
        pub cushion: Range<u32>,
        pub left: Range<u32>,
        pub right: Range<u32>,
        pub band: Range<u32>,
    }

    include!(concat!(env!("OUT_DIR"), "/model.rs"));
}

impl Generation {
    /// Bluetooth names can have prefixes. Only match the over-ear line.
    pub fn from_name(name: &str) -> Self {
        let name = name.to_ascii_uppercase();
        let Some((_, suffix)) = name.split_once("WH-1000XM") else { return Self::default() };
        match suffix.split(|c: char| !c.is_ascii_digit()).next().unwrap_or_default() {
            "4" => Self::Xm4,
            "5" => Self::Xm5,
            "6" => Self::Xm6,
            _ => Self::default(),
        }
    }
}

/// Which ear a piece is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Right,
    Left,
}

impl Side {
    pub const BOTH: [Side; 2] = [Side::Right, Side::Left];

    pub fn sign(self) -> f32 {
        match self {
            Side::Right => 1.0,
            Side::Left => -1.0,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// The transforms of the model's moving parts.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    generation: Generation,
    /// Per [`Side`].
    pub cups: [Matrix; 2],
    pub cushions: [Matrix; 2],
}

impl Pose {
    pub fn new(generation: Generation, swivel: [f32; 2], door: [f32; 2]) -> Pose {
        Pose {
            generation,
            cups: Side::BOTH.map(|s| generation.cup_matrix(s.sign(), swivel[s.index()])),
            cushions: Side::BOTH.map(|s| generation.cushion_matrix(s.sign(), swivel[s.index()], door[s.index()])),
        }
    }
}

/// Where a ray met the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub region: Region,
    pub side: Side,
    pub distance: f32,
    /// The point in the space of the part it's on.
    pub local: P,
}

fn pieces(g: Generation) -> &'static [sdf::Piece] {
    static PIECES: [OnceLock<Vec<sdf::Piece>>; Generation::ALL.len()] = [const { OnceLock::new() }; Generation::ALL.len()];
    PIECES[g as usize].get_or_init(|| sdf::pieces(g))
}

/// The first thing a ray from `origin` along the unit vector `dir` meets.
pub fn pick(pose: &Pose, origin: P, dir: P) -> Option<Hit> {
    const IDENTITY: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    let pieces = pieces(pose.generation);
    let mut best: Option<Hit> = None;
    for side in Side::BOTH {
        let detail = if side == Side::Left { Part::Left } else { Part::Right };
        let cup = &pose.cups[side.index()];
        for (part, matrix) in [(Part::Cup, cup), (detail, cup), (Part::Cushion, &pose.cushions[side.index()])] {
            pick_part(pieces, part, side, matrix, origin, dir, &mut best);
        }
    }
    pick_part(pieces, Part::Band, Side::Right, &IDENTITY, origin, dir, &mut best);
    best.map(|hit| match hit.region {
        Region::Crown | Region::Pad | Region::Arm | Region::Spring if hit.local[0] < 0.0 => Hit { side: Side::Left, ..hit },
        _ => hit,
    })
}

/// How deep the cushion on `side` reaches into the rest of the model, in centimeters.
#[cfg(test)]
pub fn overlap(pose: &Pose, side: Side) -> f32 {
    const STEP: f32 = 0.2;
    let cushion = &pose.cushions[side.index()];
    let mut deepest = 0.0f32;
    for piece in pieces(pose.generation).iter().filter(|piece| piece.part == Part::Cushion) {
        let count: [usize; 3] = std::array::from_fn(|i| ((piece.max[i] - piece.min[i]) / STEP) as usize + 1);
        for i in 0..count[0] * count[1] * count[2] {
            let at = [i % count[0], i / count[0] % count[1], i / count[0] / count[1]];
            let p: P = std::array::from_fn(|axis| piece.min[axis] + at[axis] as f32 * STEP);
            if (piece.field)(p) > 0.0 {
                continue;
            }
            let world: P =
                std::array::from_fn(|i| cushion[i] * p[0] + cushion[4 + i] * p[1] + cushion[8 + i] * p[2] + cushion[12 + i]);
            deepest = deepest.max(-pose.generation.rest(world, &pose.cups, &pose.cushions[1 - side.index()]));
        }
    }
    deepest
}

fn pick_part(pieces: &[sdf::Piece], part: Part, side: Side, matrix: &Matrix, origin: P, dir: P, best: &mut Option<Hit>) {
    let (o, d) = (into_local(matrix, origin), turn_local(matrix, dir));
    for piece in pieces.iter().filter(|piece| piece.part == part) {
        let Some((near, far)) = clip(o, d, piece.min, piece.max) else { continue };
        let limit = best.map_or(far, |hit| far.min(hit.distance));
        let mut along = near;
        for _ in 0..96 {
            if along > limit {
                break;
            }
            let p: P = std::array::from_fn(|i| o[i] + d[i] * along);
            let gap = (piece.field)(p);
            if gap < 0.006 {
                *best = Some(Hit { region: piece.region, side, distance: along, local: p });
                break;
            }
            along += (gap * 0.9).max(0.004);
        }
    }
}

/// Where a ray enters and leaves a box.
fn clip(o: P, d: P, min: P, max: P) -> Option<(f32, f32)> {
    let (mut near, mut far) = (0.0f32, f32::MAX);
    for i in 0..3 {
        let inverse = 1.0 / if d[i].abs() < 1e-9 { 1e-9 } else { d[i] };
        let (a, b) = ((min[i] - o[i]) * inverse, (max[i] - o[i]) * inverse);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far).then_some((near, far))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_over_ear_names_select_a_generation() {
        assert_eq!(Generation::from_name("LE_WH-1000XM4"), Generation::Xm4);
        assert_eq!(Generation::from_name("wh-1000xm5sa"), Generation::Xm5);
        assert_eq!(Generation::from_name("WH-1000XM6 (2)"), Generation::Xm6);
        for other in ["WF-1000XM5", "WH-1000XM60", "LinkBuds", ""] {
            assert_eq!(Generation::from_name(other), Generation::default());
        }
    }

    #[test]
    fn each_piece_clears_the_edges_of_its_meshing_and_picking_box() {
        for g in Generation::ALL {
            for piece in pieces(g) {
                for axis in 0..3 {
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    for face in [piece.min[axis], piece.max[axis]] {
                        let mut p = piece.min;
                        p[axis] = face;
                        while p[u] <= piece.max[u] {
                            p[v] = piece.min[v];
                            while p[v] <= piece.max[v] {
                                assert!((piece.field)(p) > 0.0, "{g:?} {:?} clipped at {p:?}", piece.region);
                                p[v] += piece.cell;
                            }
                            p[u] += piece.cell;
                        }
                    }
                }
            }
        }
    }

    fn rest() -> Pose {
        Pose::new(Generation::Xm3, [0.0; 2], [0.0; 2])
    }

    #[test]
    fn a_ray_from_the_right_finds_the_right_touch_plate() {
        let hit = pick(&rest(), [40.0, -7.9, 0.0], [-1.0, 0.0, 0.0]).expect("the cup is in the way");
        assert_eq!((hit.region, hit.side), (Region::Plate, Side::Right));
    }

    #[test]
    fn a_ray_from_the_left_finds_the_left_touch_plate() {
        let hit = pick(&rest(), [-40.0, -7.9, 0.0], [1.0, 0.0, 0.0]).expect("the cup is in the way");
        assert_eq!((hit.region, hit.side), (Region::Plate, Side::Left));
    }

    #[test]
    fn opening_the_cushion_uncovers_the_driver() {
        // Look at the inside of the right cup from between the cups.
        let (from, dir) = ([0.0, -6.6, 0.0], [0.985, -0.174, 0.0]);
        let closed = pick(&rest(), from, dir).expect("the cushion's fabric");
        assert_eq!(closed.region, Region::Fabric);
        let open = Pose::new(Generation::Xm3, [0.0; 2], [1.9, 0.0]);
        assert_eq!(pick(&open, from, dir).map(|hit| hit.region), Some(Region::Driver));
    }

    #[test]
    fn the_crown_is_on_top_and_the_sky_is_empty() {
        let hit = pick(&rest(), [0.0, 40.0, 0.0], [0.0, -1.0, 0.0]).expect("the headband");
        assert_eq!(hit.region, Region::Crown);
        assert_eq!(pick(&rest(), [0.0, 40.0, 0.0], [0.0, 1.0, 0.0]), None);
    }

    #[test]
    fn swiveling_flat_turns_the_plate_to_the_front() {
        let flat = Pose::new(Generation::Xm3, [std::f32::consts::FRAC_PI_2; 2], [0.0; 2]);
        let m = flat.cups[0];
        // The cup's outward axis now points at the viewer.
        assert!((m[10] - 1.0).abs() < 1e-3, "{m:?}");
    }
}
