//! The state of the 3D stage: the camera, the pose of the headphones and what the pointer is on.
//! Everything here glides toward a target on springs; [`Scene::step`] advances them.

use crate::model::{self, Generation, Hit, Matrix, P, Pose, Region, Side, multiply};
use crate::shade::Shade;

/// Where the camera looks when nothing in particular is in focus.
/// Below the middle of the model, which lifts it clear of the dock.
pub const CENTER: P = [0.0, -3.55, 0.0];
const FOV: f32 = 0.46;
const HERO: f32 = 63.0;
/// As near as the camera gets. Any closer, the mesh and the leather show how they're made.
pub const CLOSEST: f32 = 26.0;

/// A damped spring toward a target.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    pub value: f32,
    pub target: f32,
    velocity: f32,
    /// Roughly how long it takes to arrive, in seconds.
    response: f32,
    damping: f32,
}

impl Glide {
    pub fn new(value: f32, response: f32, damping: f32) -> Glide {
        Glide { value, target: value, velocity: 0.0, response, damping }
    }

    /// Jumps to the target.
    pub fn settle(&mut self) {
        self.value = self.target;
        self.velocity = 0.0;
    }

    fn step(&mut self, dt: f32) {
        let omega = std::f32::consts::TAU / self.response;
        // Small substeps keep it stable through a dropped frame.
        let steps = (dt / 0.004).ceil().max(1.0);
        let h = dt / steps;
        for _ in 0..steps as u32 {
            let pull = omega * omega * (self.target - self.value) - 2.0 * self.damping * omega * self.velocity;
            self.velocity += pull * h;
            self.value += self.velocity * h;
        }
        if (self.target - self.value).abs() < 4e-4 && self.velocity.abs() < 4e-3 {
            self.settle();
        }
    }

    fn moving(&self) -> bool {
        self.value != self.target || self.velocity != 0.0
    }
}

/// What the sound waves around the cups show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Waves {
    #[default]
    None,
    /// Waves that die out before the cups.
    Canceled,
    /// The same, blown about.
    Wind,
    /// Waves that pass through, more of them the higher the level (0 to 1).
    Through(f32),
}

/// A viewpoint worth going back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Hero,
    Right,
    /// The left cup's buttons.
    Buttons,
    /// The ports under the cups.
    Port,
    /// Inside an opened cup.
    Inside(Side),
    Flat,
}

/// A composed picture of the model, as the welcome shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub focus: P,
    /// How far right of the middle it is, as a share of half the stage.
    pub shift: f32,
    /// How much of the stage's colored light is on, from 0 to 1.
    pub mood: f32,
}

pub struct Scene {
    pub generation: Generation,
    pub yaw: Glide,
    pub pitch: Glide,
    pub distance: Glide,
    focus: [Glide; 3],
    /// Moves the picture sideways without turning the model, as [`Shot::shift`] says.
    pub shift: Glide,
    /// Copper and blue light from behind, for the welcome.
    pub mood: Glide,
    swivel: [Glide; 2],
    door: [Glide; 2],
    /// The highlight on the hovered piece, and the piece itself.
    glow: Glide,
    pub hover: Option<(Region, Side)>,
    lit: Option<(Region, Side)>,
    /// How far the pressed button is in.
    press: Glide,
    pressed: Option<Region>,
    /// The plastic's color in linear light, and how light it is.
    plastic: [Glide; 4],
    /// 1 while connected: disconnected headphones go dim.
    pub presence: Glide,
    /// Ripple on the touch plate: where, and how long ago.
    ripple: Option<([f32; 2], f32)>,
    waves: Waves,
    wave_time: f32,
    wave_left: f32,
    /// How much of the waves shows, from 0 to 1, whatever they're up to.
    pub wave_veil: Glide,
    pub flat: bool,
    pub open: Option<Side>,
    pub view: Option<View>,
}

impl Default for Scene {
    fn default() -> Scene {
        let camera = |v| Glide::new(v, PACE, 1.0);
        Scene {
            generation: Generation::default(),
            yaw: camera(0.62),
            pitch: camera(0.14),
            distance: camera(HERO),
            focus: CENTER.map(camera),
            shift: camera(0.0),
            mood: Glide::new(0.0, 1.4, 1.0),
            swivel: [Glide::new(0.0, 0.70, 0.82); 2],
            door: [Glide::new(0.0, 0.75, 0.72); 2],
            glow: Glide::new(0.0, 0.22, 1.0),
            hover: None,
            lit: None,
            press: Glide::new(0.0, 0.16, 0.7),
            pressed: None,
            plastic: Shade::default().plastic().map(|v| Glide::new(v, 0.8, 1.0)),
            presence: Glide::new(1.0, 0.9, 1.0),
            ripple: None,
            waves: Waves::None,
            wave_time: 0.0,
            wave_left: 0.0,
            wave_veil: Glide::new(1.0, 0.3, 1.0),
            flat: false,
            open: None,
            view: Some(View::Hero),
        }
    }
}

/// How long the waves play after the noise mode changes.
const WAVE_SECONDS: f32 = 7.0;
const RIPPLE_SECONDS: f32 = 0.9;
/// A moment when the waves look good in a still picture.
const STILL_WAVES: f32 = 1.9;
/// How long the camera takes to get around, roughly.
const PACE: f32 = 0.75;

impl Scene {
    fn glides(&mut self) -> impl Iterator<Item = &mut Glide> {
        [&mut self.yaw, &mut self.pitch, &mut self.distance, &mut self.shift, &mut self.mood]
            .into_iter()
            .chain([&mut self.glow, &mut self.press, &mut self.presence, &mut self.wave_veil])
            .chain(&mut self.plastic)
            .chain(&mut self.focus)
            .chain(&mut self.swivel)
            .chain(&mut self.door)
    }

    /// Advances every animation. False once the stage is at rest.
    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.1);
        self.glides().for_each(|glide| glide.step(dt));
        self.age(dt)
    }

    /// The same without movement, for people who reduce motion: everything is where it's headed,
    /// the waves stand still until they go, and a touch doesn't ripple.
    pub fn step_still(&mut self, dt: f32) -> bool {
        self.glides().for_each(Glide::settle);
        self.ripple = None;
        let still = self.wave_time;
        self.age(dt.clamp(0.0, 0.1));
        self.wave_time = still.max(STILL_WAVES);
        self.animating()
    }

    fn age(&mut self, dt: f32) -> bool {
        if self.wave_left > 0.0 {
            self.wave_left -= dt;
            self.wave_time += dt;
        }
        if let Some((_, age)) = &mut self.ripple {
            *age += dt;
            if *age > RIPPLE_SECONDS {
                self.ripple = None;
            }
        }
        self.animating()
    }

    pub fn animating(&self) -> bool {
        [self.yaw, self.pitch, self.distance, self.shift, self.mood, self.wave_veil, self.glow, self.press, self.presence]
            .iter()
            .chain(&self.plastic)
            .chain(&self.focus)
            .chain(&self.swivel)
            .chain(&self.door)
            .any(Glide::moving)
            || self.wave_left > 0.0
            || self.ripple.is_some()
    }

    /// Starts away from where it's headed and in little light, for a launch to come into.
    pub fn dawn(&mut self) {
        self.settle();
        self.yaw.value += 1.4;
        self.distance.value *= 1.7;
        (self.presence.value, self.mood.value) = (0.0, 0.4);
    }

    /// Jumps to where everything is headed, for snapshots.
    pub fn settle(&mut self) {
        self.glides().for_each(Glide::settle);
        self.wave_time = STILL_WAVES;
        self.wave_left = if self.waves == Waves::None { 0.0 } else { WAVE_SECONDS * 0.6 };
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw.target += dx * 0.0085;
        self.pitch.target = (self.pitch.target + dy * 0.0065).clamp(-1.1, 1.25);
        (self.yaw.response, self.pitch.response) = (PACE, PACE);
        self.view = None;
    }

    pub fn zoom(&mut self, factor: f32) {
        self.distance.target = (self.distance.target / factor).clamp(CLOSEST, 80.0);
        self.distance.response = PACE;
        self.view = None;
    }

    pub fn look(&mut self, view: View) {
        self.view = Some(view);
        let (yaw, pitch, distance, focus) = match view {
            View::Hero => (0.62, 0.14, HERO, CENTER),
            View::Right => (1.30, 0.06, 46.0, [3.0, -6.2, 0.0]),
            View::Buttons => (-2.45, -0.04, 38.0, [-4.6, -7.8, -1.0]),
            View::Port => (2.35, -0.52, 38.0, [4.4, -9.2, -0.6]),
            View::Inside(side) => (std::f32::consts::PI - 0.42 * side.sign(), 0.12, 56.0, [4.6 * side.sign(), -5.6, 0.0]),
            View::Flat => (0.0, 0.10, 62.0, CENTER),
        };
        self.aim(yaw, pitch, distance, focus, PACE);
    }

    fn aim(&mut self, yaw: f32, pitch: f32, distance: f32, focus: P, pace: f32) {
        // Take the short way around.
        let turn = std::f32::consts::TAU;
        self.yaw.target = yaw + ((self.yaw.value - yaw) / turn).round() * turn;
        self.pitch.target = pitch;
        self.distance.target = distance;
        (0..3).for_each(|i| self.focus[i].target = focus[i]);
        for glide in [&mut self.yaw, &mut self.pitch, &mut self.distance].into_iter().chain(&mut self.focus) {
            glide.response = pace;
        }
    }

    /// Glides to a composed picture, more slowly than between the views.
    pub fn compose(&mut self, shot: Shot) {
        self.aim(shot.yaw, shot.pitch, shot.distance, shot.focus, 1.5);
        self.shift.target = shot.shift;
        self.mood.target = shot.mood;
    }

    /// Puts the model back in the middle, in plain light.
    pub fn leave_shot(&mut self) {
        (self.shift.target, self.mood.target) = (0.0, 0.0);
    }

    /// Closes and unfolds everything, whatever the camera is doing.
    pub fn close(&mut self) {
        (self.open, self.flat) = (None, false);
        self.pose();
    }

    /// Whether the camera is where `shot` has it, or on its way.
    pub fn shows(&self, shot: Shot) -> bool {
        let turn = std::f32::consts::TAU;
        let off = (self.yaw.target - shot.yaw) / turn;
        (off - off.round()).abs() < 1e-3
            && (self.pitch.target - shot.pitch).abs() < 1e-3
            && (self.distance.target - shot.distance).abs() < 1e-3
    }

    /// Turns the model all the way around, once. Standing still, that would show nothing: it goes
    /// to another side instead.
    pub fn spin(&mut self, still: bool) {
        if still {
            self.orbit(210.0, 0.0);
            return;
        }
        self.look(View::Hero);
        self.yaw.target += std::f32::consts::TAU;
        self.yaw.response = 2.2;
    }

    /// Turns the cups flat against each other's plane, as they go in the case.
    pub fn set_flat(&mut self, flat: bool) {
        self.open = None;
        self.flat = flat;
        self.pose();
        self.look(if flat { View::Flat } else { View::Hero });
    }

    /// Opens a cushion on its hinge to show the driver, or closes it.
    pub fn set_open(&mut self, open: Option<Side>) {
        self.open = open;
        self.flat = false;
        self.pose();
        self.look(open.map_or(View::Hero, View::Inside));
    }

    fn pose(&mut self) {
        for side in Side::BOTH {
            let open = self.open == Some(side);
            self.swivel[side.index()].target = if self.flat || open { 1.52 } else { 0.0 };
            self.door[side.index()].target = if open { 2.5 } else { 0.0 };
        }
    }

    pub fn point_at(&mut self, hover: Option<(Region, Side)>) {
        self.hover = hover;
        self.glow.target = if hover.is_some() { 1.0 } else { 0.0 };
        if hover.is_some() {
            self.lit = hover;
        }
    }

    /// Lights a piece up brighter than the pointer does, to be found.
    pub fn beacon(&mut self, region: Region, side: Side) {
        self.point_at(Some((region, side)));
        self.glow.target = 6.0;
    }

    /// Pushes a button in, or lets go of it.
    pub fn push(&mut self, button: Option<Region>) {
        self.press.target = if button.is_some() { 1.0 } else { 0.0 };
        if button.is_some() {
            self.pressed = button;
        }
    }

    pub fn paint(&mut self, shade: Shade) {
        self.plastic.iter_mut().zip(shade.plastic()).for_each(|(glide, value)| glide.target = value);
    }

    /// Starts a ripple on the touch plate at cup coordinates `at`.
    pub fn touch(&mut self, at: [f32; 2]) {
        self.ripple = Some((at, 0.0));
    }

    pub fn set_waves(&mut self, waves: Waves) {
        if self.waves != waves {
            self.waves = waves;
            self.wave_left = if waves == Waves::None { 0.0 } else { WAVE_SECONDS };
        }
    }

    fn poses(&self) -> Pose {
        // A cushion swinging shut stops at the cup instead of springing into it.
        Pose::new(self.generation, self.swivel.map(|g| g.value), self.door.map(|g| g.value.max(0.0)))
    }

    /// The projection's scale: a narrow stage keeps its width in view rather than its height. Only
    /// the part of the stage around the model counts.
    fn lens(&self, aspect: f32) -> f32 {
        1.0 / (FOV * 0.5).tan() * (aspect * (1.0 - self.shift.value.abs()) / 0.92).min(1.0)
    }

    /// The camera's position and its right, up and forward axes.
    fn camera(&self) -> (P, [P; 3]) {
        let (sy, cy) = self.yaw.value.sin_cos();
        let (sp, cp) = self.pitch.value.sin_cos();
        let forward = [-sy * cp, -sp, -cy * cp];
        let right = [cy, 0.0, -sy];
        let up = [-sy * sp, cp, -cy * sp];
        let d = self.distance.value;
        (std::array::from_fn(|i| self.focus[i].value - forward[i] * d), [right, up, forward])
    }

    fn view_projection(&self, aspect: f32) -> Matrix {
        let (eye, [r, u, f]) = self.camera();
        let dot = |a: P| a[0] * eye[0] + a[1] * eye[1] + a[2] * eye[2];
        let view = [r[0], u[0], -f[0], 0.0, r[1], u[1], -f[1], 0.0, r[2], u[2], -f[2], 0.0, -dot(r), -dot(u), dot(f), 1.0];
        let (near, far) = (5.0, 160.0);
        let (scale, shift) = (self.lens(aspect), self.shift.value);
        let depth = far / (near - far);
        multiply([scale / aspect, 0.0, 0.0, 0.0, 0.0, scale, 0.0, 0.0, -shift, 0.0, depth, -1.0, 0.0, 0.0, near * depth, 0.0], view)
    }

    /// What's under a point of the stage, both in points.
    pub fn pick(&self, at: [f32; 2], size: [f32; 2]) -> Option<Hit> {
        let aspect = size[0] / size[1].max(1.0);
        let (eye, [r, u, f]) = self.camera();
        let (x, y) = (at[0] / size[0] * 2.0 - 1.0 - self.shift.value, 1.0 - at[1] / size[1] * 2.0);
        let scale = self.lens(aspect);
        let dir: P = std::array::from_fn(|i| f[i] + r[i] * x * aspect / scale + u[i] * y / scale);
        let length = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        model::pick(&self.poses(), eye, dir.map(|c| c / length))
    }

    /// Where a point in a cup's space shows on a stage of `size`, and how much its outward
    /// direction `normal` faces the camera (1 head on, below 0 turned away).
    pub fn project(&self, side: Side, local: P, normal: P, size: [f32; 2]) -> ([f32; 2], f32) {
        let m = self.poses().cups[side.index()];
        let turn = |v: P| -> P { std::array::from_fn(|i| m[i] * v[0] + m[4 + i] * v[1] + m[8 + i] * v[2]) };
        let world: P = std::array::from_fn(|i| turn(local)[i] + m[12 + i]);
        let c = self.view_projection(size[0] / size[1].max(1.0));
        let clip = |row: usize| c[row] * world[0] + c[4 + row] * world[1] + c[8 + row] * world[2] + c[12 + row];
        let w = clip(3).max(0.01);
        let at = [(clip(0) / w * 0.5 + 0.5) * size[0], (0.5 - clip(1) / w * 0.5) * size[1]];
        let (n, (_, [_, _, f])) = (turn(normal), self.camera());
        (at, -(n[0] * f[0] + n[1] * f[1] + n[2] * f[2]))
    }

    /// Whether nothing stands between the camera and a point of a cup that shows at `at`.
    pub fn sees(&self, side: Side, local: P, at: [f32; 2], size: [f32; 2]) -> bool {
        let m = self.poses().cups[side.index()];
        let (eye, _) = self.camera();
        let away = (0..3)
            .map(|i| m[i] * local[0] + m[4 + i] * local[1] + m[8 + i] * local[2] + m[12 + i] - eye[i])
            .fold(0.0, |sum, d| sum + d * d)
            .sqrt();
        // The points sit just off the surface, and cushions swing out of the way.
        self.pick(at, size).is_none_or(|hit| hit.distance > away - 0.9)
    }

    /// Everything the shader reads, in the layout of `Scene` in `scene.wgsl`.
    pub fn uniforms(&self, aspect: f32, dark: bool, accent: [f32; 3]) -> Uniforms {
        const IDENTITY: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let (eye, [right, up, forward]) = self.camera();
        let pose = self.poses();
        let wide = |v: P, w: f32| [v[0], v[1], v[2], w];
        let (region, side) = self.lit.map_or((-1.0, 0.0), |(region, side)| (region as u32 as f32, side.sign()));
        let (mode, level) = match self.waves {
            Waves::None => (0.0, 0.0),
            Waves::Canceled => (1.0, 0.0),
            Waves::Wind => (2.0, 0.0),
            Waves::Through(level) => (3.0, level),
        };
        let elapsed = WAVE_SECONDS - self.wave_left;
        let strength = (elapsed / 0.6).min(self.wave_left / 1.6).clamp(0.0, 1.0);
        let ([ru, rv], age) = self.ripple.unwrap_or(([0.0; 2], -1.0));
        let (a, b) = self.generation.outline();
        Uniforms {
            design: [self.generation as u8 as f32 + 3.0, a, b, self.generation.driver_scale()],
            view_projection: self.view_projection(aspect),
            parts: [pose.cups[0], pose.cups[1], pose.cushions[0], pose.cushions[1], IDENTITY],
            eye: wide(eye, 1.0),
            right: wide(right, 0.0),
            up: wide(up, 0.0),
            forward: wide(forward, 0.0),
            highlight: [region, side, self.glow.value, self.presence.value],
            press: [self.pressed.map_or(-1.0, |r| r as u32 as f32), self.press.value, self.mood.value, f32::from(u8::from(dark))],
            waves: [mode, self.wave_time, strength * self.wave_veil.value, level],
            ripple: [ru, rv, age / RIPPLE_SECONDS, 0.0],
            accent: [accent[0], accent[1], accent[2], 1.0],
            plastic: self.plastic.map(|glide| glide.value),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniforms {
    pub view_projection: Matrix,
    pub parts: [Matrix; 5],
    pub eye: [f32; 4],
    pub right: [f32; 4],
    pub up: [f32; 4],
    pub forward: [f32; 4],
    pub highlight: [f32; 4],
    pub press: [f32; 4],
    pub waves: [f32; 4],
    pub ripple: [f32; 4],
    pub accent: [f32; 4],
    pub plastic: [f32; 4],
    pub design: [f32; 4],
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [640.0, 640.0];

    #[test]
    fn a_projected_point_picks_itself() {
        let mut scene = Scene::default();
        scene.look(View::Right);
        scene.settle();
        let (at, facing) = scene.project(Side::Right, [0.0, -0.3, 2.36], [0.0, 0.0, 1.0], SIZE);
        assert!(facing > 0.7, "the plate faces the camera: {facing}");
        let hit = scene.pick(at, SIZE).expect("the plate is there");
        assert_eq!((hit.region, hit.side), (Region::Plate, Side::Right));
        assert!(hit.local[0].abs() < 0.2 && (hit.local[1] + 0.3).abs() < 0.2, "{hit:?}");
    }

    #[test]
    fn it_still_does_with_the_model_to_one_side() {
        let mut scene = Scene::default();
        scene.look(View::Right);
        scene.settle();
        let size = [1080.0, 720.0];
        let plate = |scene: &Scene| scene.project(Side::Right, [0.0, -0.3, 2.36], [0.0, 0.0, 1.0], size).0;
        let before = plate(&scene);
        scene.shift.target = 0.36;
        scene.settle();
        let at = plate(&scene);
        assert!((at[0] - before[0] - 0.36 * size[0] / 2.0).abs() < 1.0 && (at[1] - before[1]).abs() < 1.0, "{before:?} {at:?}");
        assert_eq!(scene.pick(at, size).map(|hit| hit.region), Some(Region::Plate));
    }

    #[test]
    fn reduced_motion_gets_there_at_once() {
        let mut scene = Scene::default();
        scene.look(View::Port);
        scene.set_waves(Waves::Canceled);
        scene.step_still(1.0 / 60.0);
        let there = (scene.yaw.value, scene.wave_time);
        assert_eq!(scene.yaw.value, scene.yaw.target);
        let frames = (0..3000).take_while(|_| scene.step_still(1.0 / 60.0)).count();
        assert!(frames < 600 && (scene.yaw.value, scene.wave_time) == there, "the waves stand still, then go");
    }

    #[test]
    fn the_buttons_view_shows_the_noise_button() {
        let mut scene = Scene::default();
        scene.look(View::Buttons);
        scene.settle();
        let (sin, cos) = 226f32.to_radians().sin_cos();
        let (at, facing) = scene.project(Side::Left, [3.75 * cos, 4.55 * sin, 0.72], [cos, sin, 0.0], SIZE);
        assert!(facing > 0.3, "{facing}");
        assert_eq!(scene.pick(at, SIZE).map(|hit| hit.region), Some(Region::NoiseButton));
    }

    #[test]
    fn the_stage_comes_to_rest() {
        let mut scene = Scene::default();
        scene.set_open(Some(Side::Left));
        scene.set_waves(Waves::Canceled);
        scene.touch([0.0, 0.0]);
        let frames = (0..3000).take_while(|_| scene.step(1.0 / 120.0)).count();
        assert!((120..1500).contains(&frames), "{frames}");
        assert!(!scene.animating());
    }

    #[test]
    fn cushions_never_pass_through_the_headphones() {
        for generation in Generation::ALL {
            for side in Side::BOTH {
                let mut scene = Scene { generation, ..Scene::default() };
                let closed = model::overlap(&scene.poses(), side);
                let mut worst = (0.0f32, 0);
                // Open it, then close it again.
                for (phase, open) in [(0, Some(side)), (1000, None)] {
                    scene.set_open(open);
                    for frame in 0..180 {
                        scene.step(1.0 / 60.0);
                        let deep = model::overlap(&scene.poses(), side);
                        if deep > worst.0 {
                            worst = (deep, phase + frame);
                        }
                    }
                }
                assert!(worst.0 < closed + 0.05, "{generation:?} {side:?}: {worst:?}, {closed} when closed");
            }
        }
    }
}
