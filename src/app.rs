//! The app's state, and everything that changes it: the headset's reports, the controls and the
//! pointer on the 3D stage.

use std::cell::Cell;

use rune::{
    AppHandle, Drag, LineCap, Live, LiveShape, LoginItemStatus, Phase, PointerEvent, PopupItem, PopupMenu, Shape, Tx, WindowHandle,
};

use crate::bluetooth::{Event, Link, Paired, Request};
use crate::language::{self, fill, tr};
use crate::menus;
use crate::model::{Generation, Hit, P, Region, Side};
use crate::prefs::Prefs;
use crate::protocol::{Command, Headset, Noise, NoiseMode, Optimizer};
use crate::scene::{Scene, View, Waves};
use crate::scripting;
use crate::shade::Shade;
use crate::tray::MenuBar;
use crate::welcome::{self, Progress, Step, WORDS, Welcome};

pub enum Status {
    /// Finding out what's there.
    Starting,
    /// macOS hasn't asked about Bluetooth, and doesn't until [`State::ask`].
    Unasked,
    /// macOS is asking.
    Asking,
    Denied,
    /// The Mac's Bluetooth is turned off.
    Off,
    /// No headset is connected. The last one that failed to connect, if any.
    Waiting {
        paired: Vec<Paired>,
        failed: Option<String>,
    },
    Connecting(String),
    Connected(Box<Headset>),
}

/// What a label on the stage does when it's pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Switches the noise mode, as the button does.
    Noise,
    /// Opens or closes a cushion.
    Cushion(Side),
    /// Turns the touch panel on or off.
    Touch,
    Flat,
    Charge,
    /// Nothing: it only names the button, while the welcome says to hold it.
    Power,
}

/// A label tied to a point on the model.
pub struct Spot {
    pub action: Action,
    side: Side,
    normal: P,
    /// From the point to the label, in points. Left of it when negative.
    pub reach: [f32; 2],
    /// Where the point shows on the stage, and where the label does.
    point_at: [f32; 2],
    pub at: Live<[f32; 2]>,
    /// How far it has faded in.
    pub opacity: Live<f32>,
    /// Whether it's there to be pressed.
    pub shown: bool,
}

impl Spot {
    /// Label anchors in the selected cup's local coordinates.
    fn point(&self, generation: Generation) -> P {
        let (a, b) = generation.outline();
        match self.action {
            Action::Noise => [(a + 0.07) * self.normal[0], (b + 0.07) * self.normal[1], 0.72],
            Action::Power => [(a + 0.07) * self.normal[0], (b + 0.07) * self.normal[1], 0.72],
            Action::Charge => [-0.174 * a, -0.985 * b, 0.62],
            Action::Cushion(_) => [-0.43 * a, 0.57 * b, -2.45],
            Action::Touch => [-0.9, -1.0, 2.4],
            Action::Flat if generation.modern() => [-0.16, 5.85, 2.32],
            Action::Flat => [-0.7, 6.1, 1.05],
        }
    }
}

enum Gesture {
    None,
    /// Turning the model. The last pointer position, and what a click would hit.
    Orbit {
        last: [f32; 2],
        hit: Option<Hit>,
    },
    /// A finger on the touch panel, from the volume it started at.
    Touch {
        volume: Option<u8>,
        at: [f32; 2],
    },
}

pub struct State {
    pub scene: Scene,
    pub status: Status,
    pub prefs: Prefs,
    /// The Settings window, while it's open.
    pub settings: Option<WindowHandle>,
    /// Whether Oto opens at login. None until it's known, or when it can't.
    pub login: Option<bool>,
    /// The first launch's tour, while it's on.
    pub welcome: Option<Welcome>,
    /// How much of the light behind the model is in, as in [`Scene::mood`].
    pub backdrop: Live<f32>,
    /// Whether the Mac is set to reduce motion, as the view last saw it.
    pub still: Cell<bool>,
    /// When it last went from the welcome to the app, or back.
    pub passage: f64,
    /// Whether the change under way has to be there at once, for reduced motion.
    pub abrupt: bool,
    /// The headsets that could be connected, as the link last listed them.
    paired: Vec<Paired>,
    /// The color the headset last said it is.
    own: Shade,
    /// None in snapshots and tests, which leave the Mac alone.
    app: Option<AppHandle<State>>,
    link: Option<Link>,
    menu_bar: Option<MenuBar>,
    pub spots: Vec<Spot>,
    /// The lines from the labels to the model.
    pub leaders: LiveShape,
    /// How far the glass under the title is in. It's there only while the model is behind it.
    pub title_plate: Live<f32>,
    gesture: Gesture,
    /// A short message over the stage, and when it goes.
    pub toast: Option<(String, f64)>,
    /// The setting whose help was pressed open.
    pub explained: Option<String>,
    pub clock: f64,
    /// The stage's size and the appearance, as the view last laid them out.
    pub stage: Cell<[f32; 2]>,
    pub dark: Cell<bool>,
    noise_seen: Option<NoiseMode>,
}

/// The outline angle of the noise button, as in `model/sdf.rs`.
const NOISE_BUTTON: f32 = 226.0;
/// And the power button's.
const POWER_BUTTON: f32 = 204.0;

impl Default for State {
    fn default() -> State {
        let spot = |action, side, normal, reach| Spot {
            action,
            side,
            normal,
            reach,
            point_at: [0.0; 2],
            at: Live::new([0.0; 2]),
            opacity: Live::new(0.0),
            shown: false,
        };
        let rim = |angle: f32| [angle.to_radians().cos(), angle.to_radians().sin(), 0.0];
        State {
            scene: Scene::default(),
            status: Status::Starting,
            prefs: Prefs::default(),
            settings: None,
            login: None,
            welcome: None,
            backdrop: Live::new(0.0),
            still: Cell::new(false),
            passage: f64::NEG_INFINITY,
            abrupt: false,
            paired: Vec::new(),
            own: Shade::default(),
            app: None,
            link: None,
            menu_bar: None,
            spots: vec![
                spot(Action::Noise, Side::Left, rim(NOISE_BUTTON), [-46.0, 40.0]),
                spot(Action::Touch, Side::Right, [0.0, 0.0, 1.0], [74.0, 30.0]),
                spot(Action::Cushion(Side::Left), Side::Left, [0.0, 0.0, -1.0], [44.0, -58.0]),
                spot(Action::Cushion(Side::Right), Side::Right, [0.0, 0.0, -1.0], [-44.0, -58.0]),
                spot(Action::Flat, Side::Right, [0.0, 0.0, 1.0], [50.0, -34.0]),
                spot(Action::Charge, Side::Right, [0.0, -1.0, 0.0], [54.0, 40.0]),
                spot(Action::Power, Side::Left, rim(POWER_BUTTON), [70.0, 36.0]),
            ],
            leaders: LiveShape::new(Shape::new()),
            title_plate: Live::new(0.0),
            gesture: Gesture::None,
            toast: None,
            explained: None,
            clock: 0.0,
            stage: Cell::new(crate::ui::STAGE_SIZE),
            dark: Cell::new(true),
            noise_seen: None,
        }
    }
}

impl State {
    /// The state a launch opens on, with the welcome if there's one to show. `still` is whether the
    /// Mac is set to reduce motion, which the first frame needs to know before the view does.
    pub fn launch(prefs: Prefs, welcome: Option<Step>, still: bool) -> State {
        let mut state = State { prefs, still: Cell::new(still), ..State::default() };
        state.scene.paint(state.shade());
        if let Some(step) = welcome {
            state.welcome_from(step);
            if !still {
                state.scene.dawn();
            }
        }
        state
    }

    /// Connects the app to the world, once its window is up.
    pub fn attach(&mut self, app: AppHandle<State>, link: Option<Link>) {
        self.app = Some(app);
        self.link = link;
        self.prefs = Prefs::load();
        self.adopt();
        self.keep_progress(self.welcome.as_ref().map_or(Progress::Done, |welcome| Progress::At(welcome.step)));
    }

    /// Remembers how far the welcome got. Seeing it again doesn't change that it was seen, and a
    /// scene isn't a launch.
    pub fn keep_progress(&mut self, progress: Progress) {
        if self.prefs.welcome != Progress::Done && self.prefs.welcome != progress {
            self.prefs.welcome = progress;
            if self.link.is_some() {
                self.prefs.save();
            }
        }
    }

    /// Brings the window back if it was closed.
    pub fn show_window(&self) {
        if let Some(app) = &self.app {
            app.open();
        }
    }

    /// Has macOS ask about Bluetooth.
    pub fn ask(&mut self) {
        if matches!(self.status, Status::Unasked) {
            self.status = Status::Asking;
            self.request(Request::Ask);
        }
    }

    /// Closes the cushions and faces the front.
    pub fn front(&mut self) {
        if self.exploring() {
            self.scene.set_open(None);
        }
    }

    /// Changes a preference, and keeps it.
    pub fn prefer(&mut self, change: impl FnOnce(&mut Prefs)) {
        change(&mut self.prefs);
        if self.app.is_some() {
            self.prefs.save();
        }
        self.adopt();
    }

    /// Brings everything in line with the preferences.
    fn adopt(&mut self) {
        if let Some(app) = &self.app {
            app.set_color_scheme(self.prefs.theme);
            if language::adopt(self.prefs.language) {
                // The menus were there before in the same shape, so they can't be refused.
                app.set_menu(menus::items()).ok();
            }
            menus::name_standard_items();
            if !self.prefs.menu_bar {
                self.menu_bar = None;
            } else if self.menu_bar.is_none() {
                self.menu_bar = MenuBar::new(app.clone());
            }
        }
        self.scene.paint(self.shade());
        self.follow();
    }

    /// The color on the model.
    fn shade(&self) -> Shade {
        self.prefs.shade.unwrap_or(self.own)
    }

    pub fn next_shade(&mut self) {
        let at = Shade::ALL.iter().position(|shade| *shade == self.shade()).unwrap_or(0);
        self.prefer(|prefs| prefs.shade = Some(Shade::ALL[(at + 1) % Shade::ALL.len()]));
    }

    /// Asks macOS whether Oto opens at login. It can take a moment, so not on this thread.
    pub fn check_login(&self) {
        self.login_item(rune::login_item_status);
    }

    pub fn toggle_login(&mut self) {
        let Some(on) = self.login else { return };
        self.login = Some(!on);
        self.login_item(move || rune::set_login_item(!on).unwrap_or_else(|_| rune::login_item_status()));
    }

    fn login_item(&self, ask: impl FnOnce() -> LoginItemStatus + Send + 'static) {
        let Some(app) = self.app.clone() else { return };
        std::thread::spawn(move || {
            let login = match ask() {
                LoginItemStatus::Enabled => Some(true),
                LoginItemStatus::Disabled | LoginItemStatus::RequiresApproval | LoginItemStatus::NotFound => Some(false),
                _ => None,
            };
            app.update(move |s, _| s.login = login);
        });
    }

    pub fn headset(&self) -> Option<&Headset> {
        match &self.status {
            Status::Connected(headset) => Some(headset),
            _ => None,
        }
    }

    /// Takes in what the link has to say.
    pub fn hear(&mut self, event: Event) {
        self.status = match event {
            Event::Unasked => Status::Unasked,
            Event::Denied => Status::Denied,
            Event::Off => Status::Off,
            Event::Waiting(paired) => {
                self.paired.clone_from(&paired);
                // The link goes back to waiting right after a failure. What went wrong stays up
                // until something else is tried, unless that pair is gone.
                let failed = match &self.status {
                    Status::Waiting { failed: Some(name), .. } if paired.iter().any(|pair| pair.name == *name) => {
                        Some(name.clone())
                    }
                    _ => None,
                };
                Status::Waiting { paired, failed }
            }
            Event::Connecting(name) => Status::Connecting(name),
            Event::Failed(name) => Status::Waiting { paired: self.paired.clone(), failed: Some(name) },
            Event::State(headset) => {
                self.scene.generation = Generation::from_name(&headset.model);
                if let Some(color) = headset.color {
                    self.own = Shade::of(color);
                    self.scene.paint(self.shade());
                }
                Status::Connected(headset)
            }
        };
        self.guide();
        self.follow();
    }

    /// Brings the stage, the menu bar and scripts in line with the headset.
    pub fn follow(&mut self) {
        scripting::follow(&self.status);
        if let Some(menu_bar) = &mut self.menu_bar {
            let headset = match &self.status {
                Status::Connected(headset) => Some(&**headset),
                _ => None,
            };
            menu_bar.show(headset, self.prefs.percentage);
        }
        let mode = self.headset().and_then(|headset| headset.noise).map(|noise| noise.mode);
        self.scene.presence.target = if self.headset().is_some() { 1.0 } else { 0.0 };
        let waves = match self.headset().and_then(|headset| Some((headset.noise?, headset.ambient_max))) {
            None => Waves::None,
            Some(_) if !self.prefs.waves => Waves::None,
            Some((noise, max)) => match noise.mode {
                NoiseMode::Off => Waves::None,
                NoiseMode::Canceling => Waves::Canceled,
                NoiseMode::Wind => Waves::Wind,
                NoiseMode::Ambient => Waves::Through(f32::from(noise.level) / f32::from(max.max(1))),
            },
        };
        let waves = self.light().unwrap_or(waves);
        self.scene.set_waves(waves);
        if let (Some(now), Some(before)) = (mode, self.noise_seen)
            && now != before
        {
            self.say(tr(mode_name(now)));
        }
        self.noise_seen = mode;
    }

    /// Makes a change: on screen now, on the headset as soon as it answers.
    pub fn send(&mut self, command: Command) {
        let Status::Connected(headset) = &mut self.status else { return };
        command.apply(headset);
        if let Some(link) = &self.link {
            link.send(Request::Command(command));
        }
        self.follow();
    }

    pub fn request(&mut self, request: Request) {
        if let Some(link) = &self.link {
            link.send(request);
        }
    }

    pub fn change_noise(&mut self, change: impl FnOnce(&mut Noise)) {
        if let Some(mut noise) = self.headset().and_then(|headset| headset.noise) {
            change(&mut noise);
            self.send(Command::Noise(noise));
        }
    }

    pub fn set_mode(&mut self, mode: NoiseMode) {
        // Not every model has every mode the menus list.
        if self.headset().is_some_and(|headset| headset.noise_modes().contains(&mode)) {
            self.change_noise(|noise| noise.mode = mode);
        }
    }

    /// Steps to the next mode, as the headset's own button does.
    fn next_mode(&mut self) {
        self.change_noise(|noise| noise.mode = noise.mode.next());
    }

    /// Holds the help for the setting called `name` open until the pointer or the keyboard leaves it.
    pub fn explain(&mut self, name: &str) {
        self.explained = Some(name.to_owned());
    }

    pub fn stop_explaining(&mut self, name: &str) {
        self.explained.take_if(|explained| explained == name);
    }

    fn say(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), self.clock + 1.6));
    }

    pub fn act(&mut self, action: Action) {
        if !self.exploring() {
            return;
        }
        match action {
            Action::Noise => {
                self.scene.look(View::Buttons);
                self.next_mode();
            }
            Action::Cushion(side) => {
                let open = (self.scene.open != Some(side)).then_some(side);
                self.scene.set_open(open);
            }
            Action::Touch => {
                if let Some(on) = self.headset().and_then(|headset| headset.touch) {
                    self.send(Command::Touch(!on));
                    self.say(tr(if on { "Touch Panel Off" } else { "Touch Panel On" }));
                }
                self.scene.look(View::Right);
            }
            Action::Flat => self.scene.set_flat(!self.scene.flat),
            Action::Charge => {
                self.scene.look(View::Port);
                if let Some(battery) = self.headset().and_then(Headset::charge) {
                    self.say(fill("{}% Charged", battery.level));
                }
            }
            Action::Power => {}
        }
    }

    // ---- The pointer on the stage ----

    /// Whether pressing a piece of the model does something. Only those light up.
    fn responds(&self, region: Region, side: Side) -> bool {
        use Region::*;
        if !self.exploring() {
            return false;
        }
        match region {
            Cushion | Fabric | Driver | Yoke => true,
            UsbPort | UsbRing => self.headset().is_some_and(|headset| headset.charge().is_some()),
            // In the welcome it turns with the rest, or a drag to look around would change the volume.
            Plate => {
                self.welcome.is_none() && side == Side::Right && self.headset().is_some_and(|headset| headset.volume.is_some())
            }
            NoiseButton => self.headset().is_some_and(|headset| headset.noise.is_some()),
            PowerButton => self.headset().is_some(),
            Shell | Lip | JackRing | Jack | Crown | Pad | Arm | Spring => false,
        }
    }

    pub fn hover(&mut self, event: PointerEvent, tx: &mut Tx) {
        if event.pressing {
            return;
        }
        if !self.exploring() {
            // What's lit is what the welcome points at.
            return tx.live_only();
        }
        let hit = self.scene.pick([event.x, event.y], [event.w, event.h]);
        let over = hit.map(|hit| (hit.region, hit.side)).filter(|(region, side)| self.responds(*region, *side));
        if over == self.scene.hover {
            tx.live_only();
        } else {
            self.scene.point_at(over);
        }
    }

    /// Whether the pointer has hold of the model.
    pub fn handling(&self) -> bool {
        !matches!(self.gesture, Gesture::None)
    }

    pub fn leave(&mut self) {
        if !matches!(self.gesture, Gesture::Touch { .. }) && self.exploring() {
            self.scene.point_at(None);
        }
    }

    pub fn drag(&mut self, drag: &mut Drag, tx: &mut Tx) {
        let at = [drag.x, drag.y];
        match drag.phase {
            Phase::Down => self.press(at, [drag.w, drag.h], drag.clicks),
            Phase::Move => self.pull(at, [drag.dx, drag.dy]),
            Phase::Up => {
                let still = drag.dx.hypot(drag.dy) < 4.0;
                self.release([drag.dx, drag.dy], still && !drag.cancelled, at, tx);
            }
        }
    }

    fn press(&mut self, at: [f32; 2], size: [f32; 2], clicks: u32) {
        if !self.exploring() {
            self.gesture = Gesture::Orbit { last: at, hit: None };
            return;
        }
        if clicks == 2 && self.scene.hover.is_none() {
            self.scene.set_open(None);
        }
        let hit = self.scene.pick(at, size);
        match hit {
            Some(hit) if hit.region == Region::Plate && self.responds(hit.region, hit.side) => {
                let on_plate = [hit.local[0], hit.local[1]];
                self.scene.touch(on_plate);
                self.gesture = Gesture::Touch { volume: self.headset().and_then(|headset| headset.volume), at: on_plate };
                return;
            }
            Some(hit) if matches!(hit.region, Region::NoiseButton | Region::PowerButton) => self.scene.push(Some(hit.region)),
            _ => {}
        }
        self.gesture = Gesture::Orbit { last: at, hit };
    }

    fn pull(&mut self, at: [f32; 2], [dx, dy]: [f32; 2]) {
        match &mut self.gesture {
            Gesture::None => {}
            Gesture::Orbit { last, .. } => {
                let moved = [at[0] - last[0], at[1] - last[1]];
                *last = at;
                self.scene.orbit(moved[0], moved[1]);
            }
            // Up and down is volume, as on the real thing.
            Gesture::Touch { volume: Some(start), .. } if dy.abs() > dx.abs() => {
                let level = (f32::from(*start) - dy / 9.0).round().clamp(0.0, 30.0) as u8;
                if self.headset().and_then(|headset| headset.volume) != Some(level) {
                    self.send(Command::Volume(level));
                    self.say(fill("Volume {}", level));
                }
            }
            Gesture::Touch { .. } => {}
        }
    }

    fn release(&mut self, [dx, dy]: [f32; 2], click: bool, at: [f32; 2], tx: &mut Tx) {
        self.scene.push(None);
        match std::mem::replace(&mut self.gesture, Gesture::None) {
            Gesture::Touch { at, .. } if click => {
                self.scene.touch(at);
                let playing = self.headset().and_then(|headset| headset.playing).unwrap_or(false);
                self.send(if playing { Command::Pause } else { Command::Play });
                self.say(tr(if playing { "Pause" } else { "Play" }));
            }
            // A swipe forward or back changes the track.
            Gesture::Touch { .. } if dx.abs() > 40.0 && dx.abs() > dy.abs() * 1.5 => {
                self.send(if dx > 0.0 { Command::Next } else { Command::Previous });
                self.say(tr(if dx > 0.0 { "Next Track" } else { "Previous Track" }));
            }
            Gesture::Orbit { hit: Some(hit), .. } if click => self.click(hit, at, tx),
            _ => {}
        }
    }

    fn click(&mut self, hit: Hit, at: [f32; 2], tx: &mut Tx) {
        use Region::*;
        if !self.responds(hit.region, hit.side) {
            return;
        }
        match hit.region {
            Cushion | Fabric | Driver => self.act(Action::Cushion(hit.side)),
            Yoke => self.act(Action::Flat),
            NoiseButton => self.next_mode(),
            PowerButton => self.power_menu([at[0], at[1]], tx),
            UsbPort | UsbRing => self.act(Action::Charge),
            Plate | Shell | Lip | JackRing | Jack | Crown | Pad | Arm | Spring => {}
        }
    }

    /// The native menu behind the power button.
    pub fn power_menu(&mut self, at: [f32; 2], tx: &mut Tx) {
        let Some(headset) = self.headset() else { return };
        let mut menu = PopupMenu::new().item(PopupItem::new("disconnect", tr("Disconnect from This Mac")).symbol("wifi.slash"));
        if headset.turns_off() {
            menu = menu.separator().item(PopupItem::new("off", fill("Turn Off {}", &headset.model)).symbol("power"));
        }
        let anchor = rune::PointerPress { x: at[0], y: at[1] };
        tx.popup_menu(menu, anchor, |s: &mut State, picked, _| match picked {
            Some("disconnect") => s.request(Request::Disconnect),
            Some("off") => s.send(Command::PowerOff),
            _ => {}
        });
    }

    // ---- Time ----

    /// Runs at the start of every frame. True when the view has something new to show.
    pub fn tick(&mut self, now: f64, tx: &mut Tx) -> bool {
        // After a rest the clock jumps; the stage picks up where it was.
        let before = std::mem::replace(&mut self.clock, now);
        let passed = (now - before) as f32;
        let passed = if passed > 0.1 { 1.0 / 60.0 } else { passed };
        let lit = self.scene.mood.value > 0.0;
        self.make_room();
        if self.still.get() {
            self.scene.step_still(passed);
        } else {
            self.scene.step(passed);
        }
        self.backdrop.set(welcome::backdrop_opacity(&self.scene));
        let mut changed = self.place_labels(1.0 - (-14.0 * passed.clamp(0.008, 0.1)).exp());
        changed |= self.notice(tx) | self.go_through(before, tx) || lit != (self.scene.mood.value > 0.0);
        if let Some((_, until)) = &self.toast {
            if now >= *until {
                self.toast = None;
                changed = true;
            } else {
                tx.wake_at(*until);
            }
        }
        changed
    }

    /// Moves the labels with the model. True when one came or went.
    ///
    /// `fade` is how much of the way each goes toward showing or hiding, from 0 to 1.
    pub fn place_labels(&mut self, fade: f32) -> bool {
        let size = self.stage.get();
        // The welcome's words are on the left.
        let left = if self.welcome.is_some() { WORDS } else { 0.0 };
        let mut changed = false;
        let offered: Vec<bool> = self.spots.iter().map(|spot| self.offers(spot.action)).collect();
        for (spot, offered) in self.spots.iter_mut().zip(offered) {
            let point = spot.point(self.scene.generation);
            let (at, facing) = self.scene.project(spot.side, point, spot.normal, size);
            let label = [at[0] + spot.reach[0], at[1] + spot.reach[1]];
            let inside = {
                // Whole on the stage, and clear of the title and the dock.
                let (near, far) = match spot.action {
                    // The longest one, more so in Portuguese.
                    Action::Noise => (175.0, 10.0),
                    _ if spot.reach[0] < 0.0 => (130.0, 10.0),
                    _ => (10.0, 100.0),
                };
                label[0] > left + near && label[0] < size[0] - far && label[1] > 60.0 && label[1] < size[1] - 110.0
            };
            // All there or gone, never left faint. The gap keeps it from flickering at the edge.
            let facing = facing > if spot.shown { 0.30 } else { 0.36 };
            let shows = offered && inside && facing && self.scene.sees(spot.side, point, at, size);
            // It fades rather than blinks as something passes in front.
            let opacity = toward(spot.opacity.get(), shows, fade);
            spot.point_at = at;
            spot.at.set(label);
            spot.opacity.set(opacity);
            changed |= spot.shown != (opacity > 0.5);
            spot.shown = opacity > 0.5;
        }
        self.draw_leaders();
        let [x, y, w, h] = crate::ui::TITLE_AREA;
        let covered = (0..12).any(|i| {
            let (column, line) = ((i % 4) as f32 / 3.0, (i / 4) as f32 / 2.0);
            self.scene.pick([x + w * column, y + h * line], size).is_some()
        });
        self.title_plate.set(toward(self.title_plate.get(), covered, fade));
        changed
    }

    /// Draws the lines from the labels to the model, in the colors of the appearance.
    pub fn draw_leaders(&self) {
        let (ink, halo) =
            if self.dark.get() { (rune::Color::WHITE, rune::Color::BLACK) } else { (rune::Color::BLACK, rune::Color::WHITE) };
        let mut lines = Shape::new();
        for spot in &self.spots {
            let (opacity, at, label) = (spot.opacity.get(), spot.point_at, spot.at.get());
            if opacity > 0.0 {
                let elbow = [label[0] - 12.0 * spot.reach[0].signum(), label[1]];
                // The model can be as dark or as light as the ink: the halo sets them apart.
                for (color, grow) in [(halo.alpha(0.55 * opacity), 2.0), (ink.alpha(0.85 * opacity), 0.0)] {
                    lines = lines.stroke(vec![at, elbow, label], 1.0 + grow, color).line(
                        at,
                        [at[0] + 0.01, at[1]],
                        5.0 + grow,
                        LineCap::Round,
                        color,
                    );
                }
            }
        }
        self.leaders.set(lines);
    }

    /// Whether a label has anything to do right now.
    fn offers(&self, action: Action) -> bool {
        if !self.arrived() || action != Action::Power && !(self.prefs.labels && self.exploring()) {
            return false;
        }
        let headset = self.headset();
        match action {
            Action::Power => self.holding(),
            Action::Noise => headset.is_some_and(|headset| headset.noise.is_some()),
            Action::Touch => headset.is_some_and(|headset| headset.touch.is_some()),
            Action::Charge => headset.is_some_and(|headset| headset.charge().is_some()),
            Action::Cushion(side) => !self.scene.flat && self.scene.open.is_none_or(|open| open == side),
            Action::Flat => self.scene.open.is_none(),
        }
    }

    pub fn optimizing(&self) -> bool {
        self.headset().and_then(|headset| headset.optimizer).is_some_and(|state| state != Optimizer::Idle)
    }
}

/// Moves an opacity `fade` of the way toward shown or hidden, and lands it when it's close.
fn toward(opacity: f32, shown: bool, fade: f32) -> f32 {
    let next = opacity + (f32::from(u8::from(shown)) - opacity) * fade;
    if (next - next.round()).abs() < 0.02 { next.round() } else { next }
}

/// In English, as the name of its help.
pub fn mode_name(mode: NoiseMode) -> &'static str {
    match mode {
        NoiseMode::Canceling => "Noise Canceling",
        NoiseMode::Wind => "Wind Reduction",
        NoiseMode::Ambient => "Ambient Sound",
        NoiseMode::Off => "Noise Control Off",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    fn state(scene: &str) -> State {
        let mut state = State::default();
        let (_, set) = demo::SCENES.iter().find(|(name, _)| *name == scene).expect("a known scene");
        set(&mut state);
        state
    }

    /// Where a point of a cup is on the stage.
    fn on_stage(s: &State, side: Side, point: P) -> [f32; 2] {
        s.scene.project(side, point, [0.0, 0.0, 1.0], s.stage.get()).0
    }

    fn click(s: &mut State, at: [f32; 2]) {
        let size = s.stage.get();
        s.press(at, size, 1);
        s.release([0.0; 2], true, at, &mut Tx::default());
    }

    #[test]
    fn the_scene_and_its_controls_follow_the_pair() {
        for (name, generation) in ["xm3", "xm4", "xm5", "xm6"].into_iter().zip(Generation::ALL) {
            let mut s = state(name);
            assert_eq!(s.scene.generation, generation);
            for (action, view, region) in [
                (Action::Flat, View::Hero, Region::Yoke),
                (Action::Cushion(Side::Left), View::Hero, Region::Cushion),
                (Action::Touch, View::Right, Region::Plate),
                (Action::Noise, View::Buttons, Region::NoiseButton),
                (Action::Charge, View::Port, Region::UsbPort),
            ] {
                s.scene.look(view);
                s.scene.settle();
                let spot = s.spots.iter().find(|spot| spot.action == action).unwrap();
                let at = on_stage(&s, spot.side, spot.point(generation));
                let hit = s.scene.pick(at, s.stage.get()).map(|hit| (hit.region, hit.side));
                assert_eq!(hit, Some((region, spot.side)), "{generation:?} {action:?}");
            }
        }
    }

    #[test]
    fn dragging_up_the_touch_panel_turns_the_volume_up() {
        let mut s = state("right");
        let at = on_stage(&s, Side::Right, [0.0, -0.3, 2.36]);
        let (size, before) = (s.stage.get(), s.scene.yaw.target);
        s.press(at, size, 1);
        s.pull([at[0], at[1] - 45.0], [0.0, -45.0]);
        assert_eq!(s.headset().and_then(|h| h.volume), Some(22), "five steps up from 17");
        assert_eq!(s.scene.yaw.target, before, "and the model stays put");
    }

    #[test]
    fn swiping_the_touch_panel_skips_and_tapping_pauses() {
        let mut s = state("right");
        let at = on_stage(&s, Side::Right, [0.0, -0.3, 2.36]);
        let size = s.stage.get();
        s.press(at, size, 1);
        s.release([70.0, 5.0], false, at, &mut Tx::default());
        assert_eq!(s.toast.as_ref().map(|t| t.0.as_str()), Some("Next Track"));
        click(&mut s, at);
        assert_eq!(s.headset().and_then(|h| h.playing), Some(false));
    }

    #[test]
    fn in_the_welcome_the_touch_panel_turns_with_the_model() {
        let mut s = state("welcome-explore");
        s.scene.look(View::Right);
        s.scene.settle();
        let (at, size) = (on_stage(&s, Side::Right, [0.0, -0.3, 2.36]), s.stage.get());
        let (before, yaw) = (s.headset().cloned(), s.scene.yaw.target);
        click(&mut s, at);
        for by in [[0.0, -60.0], [70.0, 5.0]] {
            s.press(at, size, 1);
            s.pull([at[0] + by[0], at[1] + by[1]], by);
            s.release(by, false, at, &mut Tx::default());
        }
        assert_eq!(s.headset().cloned(), before, "no volume, no track and no pause");
        assert!(s.scene.yaw.target > yaw);
    }

    #[test]
    fn dragging_anywhere_else_turns_the_model() {
        let mut s = state("hero");
        let before = s.scene.yaw.target;
        let size = s.stage.get();
        s.press([20.0, 300.0], size, 1);
        s.pull([80.0, 300.0], [60.0, 0.0]);
        assert!(s.scene.yaw.target > before);
    }

    #[test]
    fn the_noise_button_steps_through_the_modes() {
        let mut s = state("buttons");
        let (sin, cos) = NOISE_BUTTON.to_radians().sin_cos();
        let at = on_stage(&s, Side::Left, [3.82 * cos, 4.62 * sin, 0.72]);
        let mode = |s: &State| s.headset().and_then(|h| h.noise).map(|n| n.mode);
        for expected in [NoiseMode::Ambient, NoiseMode::Off, NoiseMode::Canceling] {
            click(&mut s, at);
            assert_eq!(mode(&s), Some(expected));
        }
    }

    #[test]
    fn clicking_a_cushion_opens_it_and_the_driver_closes_it() {
        let mut s = state("hero");
        let at = on_stage(&s, Side::Left, [-1.6, 2.6, -2.45]);
        click(&mut s, at);
        assert_eq!(s.scene.open, Some(Side::Left));
        s.scene.settle();
        let driver = on_stage(&s, Side::Left, [0.0, 0.0, -0.54]);
        click(&mut s, driver);
        assert_eq!(s.scene.open, None);
    }

    #[test]
    fn the_model_works_without_a_headset_but_its_controls_do_not() {
        let mut s = state("waiting");
        s.act(Action::Flat);
        assert!(s.scene.flat);
        assert!(!s.responds(Region::NoiseButton, Side::Left));
        assert!(!s.responds(Region::Plate, Side::Right));
        s.set_mode(NoiseMode::Off);
        assert!(s.headset().is_none());
    }

    fn waiting(s: &State) -> (Vec<&str>, Option<&str>) {
        match &s.status {
            Status::Waiting { paired, failed } => (paired.iter().map(|pair| pair.name.as_str()).collect(), failed.as_deref()),
            _ => panic!("something is connected, or about to be"),
        }
    }

    #[test]
    fn a_failure_keeps_the_pair_and_says_what_went_wrong() {
        let pairs = ["WH-1000XM3", "WF-1000XM5"].map(|name| Paired { name: name.into(), address: name.into() });
        let mut s = State::default();
        s.hear(Event::Waiting(pairs.to_vec()));
        s.hear(Event::Connecting("WH-1000XM3".into()));
        s.hear(Event::Failed("WH-1000XM3".into()));
        let both = vec!["WH-1000XM3", "WF-1000XM5"];
        assert_eq!(waiting(&s), (both.clone(), Some("WH-1000XM3")));
        // The link says what it's waiting for again a few seconds later.
        s.hear(Event::Waiting(pairs.to_vec()));
        assert_eq!(waiting(&s), (both.clone(), Some("WH-1000XM3")));
        // Another try starts over, and so does a pair that's no longer there.
        s.hear(Event::Connecting("WF-1000XM5".into()));
        s.hear(Event::Waiting(pairs.to_vec()));
        assert_eq!(waiting(&s), (both, None));
        s.hear(Event::Failed("WH-1000XM3".into()));
        s.hear(Event::Waiting(pairs[1..].to_vec()));
        assert_eq!(waiting(&s), (vec!["WF-1000XM5"], None));
    }

    #[test]
    fn reduced_motion_is_for_the_whole_app() {
        let mut s = state("right");
        s.still.set(true);
        let mut tx = Tx::default();
        s.act(Action::Flat);
        s.tick(1.0, &mut tx);
        assert_eq!((s.scene.yaw.value, s.scene.distance.value), (s.scene.yaw.target, s.scene.distance.target));
        // The waves stand still until they go, and nothing keeps the frames coming after that.
        s.set_mode(NoiseMode::Ambient);
        s.scene.touch([0.0, 0.0]);
        for frame in 0..600 {
            s.tick(1.0 + f64::from(frame) / 60.0, &mut tx);
        }
        assert!(!s.scene.animating());
    }

    #[test]
    fn a_mode_the_headset_lacks_is_ignored() {
        let mut s = state("xm6");
        s.set_mode(NoiseMode::Wind);
        assert_eq!(s.headset().and_then(|h| h.noise).map(|n| n.mode), Some(NoiseMode::Ambient));
    }

    #[test]
    fn the_buttons_label_shows_in_its_view() {
        let s = state("buttons");
        let shown: Vec<Action> = s.spots.iter().filter(|spot| spot.shown).map(|spot| spot.action).collect();
        assert!(shown.contains(&Action::Noise), "{shown:?}");
    }

    #[test]
    fn the_title_gets_glass_only_over_the_model() {
        assert_eq!(state("hero").title_plate.get(), 0.0);
        assert_eq!(state("buttons").title_plate.get(), 1.0);
    }

    #[test]
    fn labels_are_never_left_faint() {
        let mut s = state("hero");
        for step in 0..120 {
            s.scene.yaw.target = step as f32 * std::f32::consts::TAU / 120.0;
            s.scene.settle();
            s.place_labels(1.0);
            for spot in &s.spots {
                let opacity = spot.opacity.get();
                assert!(opacity == 0.0 || opacity == 1.0, "{:?} at step {step}: {opacity}", spot.action);
            }
        }
    }

    #[test]
    fn only_pieces_with_something_to_do_light_up() {
        use Region::*;
        let s = state("hero");
        for region in [Crown, Pad, Arm, Spring, Shell, Lip, Jack, JackRing] {
            assert!(!s.responds(region, Side::Left) && !s.responds(region, Side::Right), "{region:?}");
        }
        for region in [Cushion, Fabric, Yoke, UsbPort, UsbRing] {
            assert!(s.responds(region, Side::Right), "{region:?}");
        }
        // There's no charge to show until they connect.
        let s = state("waiting");
        assert!(!s.responds(UsbPort, Side::Right));
        assert!(s.responds(Yoke, Side::Right));
    }

    #[test]
    fn the_model_follows_the_headset_until_a_color_is_picked() {
        let mut s = state("xm6");
        assert_eq!(s.shade(), Shade::Silver);
        s.prefer(|prefs| prefs.shade = Some(Shade::Green));
        assert_eq!(s.shade(), Shade::Green);
        s.next_shade();
        assert_eq!(s.shade(), Shade::Red);
        s.prefer(|prefs| prefs.shade = None);
        assert_eq!(s.shade(), Shade::Silver);
    }

    #[test]
    fn pressing_help_holds_it_open_until_left() {
        let mut s = State::default();
        s.explain("Surround");
        s.stop_explaining("Preset");
        assert_eq!(s.explained.as_deref(), Some("Surround"));
        s.explain("Preset");
        assert_eq!(s.explained.as_deref(), Some("Preset"), "one at a time");
        s.stop_explaining("Preset");
        assert_eq!(s.explained, None);
    }

    #[test]
    fn labels_and_waves_can_be_turned_off() {
        let mut s = state("ambient");
        assert!(s.scene.animating() && s.spots.iter().any(|spot| spot.shown));
        s.prefer(|prefs| (prefs.labels, prefs.waves) = (false, false));
        s.scene.settle();
        s.place_labels(1.0);
        assert!(!s.scene.animating() && !s.spots.iter().any(|spot| spot.shown));
    }
}
