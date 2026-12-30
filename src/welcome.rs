//! The first launch: what Oto does, Bluetooth, the headphones, and the model's gestures. Each step
//! is a picture of the model with a few words next to it, and shows only when there's a need for it.

use std::cmp::Ordering;

use rune::{Color, Cursor, El, Key, KeyEvent, LiveRegion, TextStyle, TextWrap, Transition, Tx, col, el, row, text};

use crate::app::{Action, State, Status};
use crate::bluetooth::{Paired, Request};
use crate::language::{fill, tr};
use crate::model::{Generation, Region, Side};
use crate::protocol::NoiseMode;
use crate::scene::{CENTER, Scene, Shot, View, Waves};
use crate::symbols::symbol;
use crate::ui::{BODY, HEADING, Look, MARGIN, PRIVACY, SMALL, WINDOW};

const PAIRING: &str = "x-apple.systempreferences:com.apple.BluetoothSettings";

/// The words' column, from the window's left edge.
const LEFT: f32 = 48.0;
const WIDTH: f32 = 352.0;
/// Where the words end and the model has the stage to itself.
pub const WORDS: f32 = LEFT + WIDTH;
/// How far right of the middle the model sits, next to the words.
const ASIDE: f32 = 0.36;

/// The margin inside a row of things to try.
const ROW: f32 = 10.0;

const TITLE: TextStyle = TextStyle::new(34.0, 700.0);
const TEXT: TextStyle = TextStyle::new(15.0, 400.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Hello,
    Bluetooth,
    Connect,
    Explore,
}

impl Step {
    pub const ALL: [Step; 4] = [Step::Hello, Step::Bluetooth, Step::Connect, Step::Explore];

    /// Where to be instead, given how things are: nobody is asked for what they already have.
    fn fits(self, status: &Status) -> Step {
        match (self, status) {
            (Step::Hello | Step::Explore, _) => self,
            (_, Status::Unasked | Status::Asking | Status::Denied) => Step::Bluetooth,
            (_, Status::Connected(_)) => Step::Explore,
            _ => Step::Connect,
        }
    }

    fn shot(self) -> Shot {
        match self {
            Step::Hello => Shot { yaw: 1.2, pitch: -0.12, distance: 27.0, focus: [3.8, -6.2, 0.0], shift: 0.42, mood: 1.0 },
            Step::Bluetooth => Shot { yaw: 0.95, pitch: 0.30, distance: 37.0, focus: [3.0, -5.6, 0.0], shift: 0.42, mood: 1.0 },
            Step::Connect => Shot { yaw: -2.30, pitch: -0.26, distance: 27.0, focus: [-6.4, -7.3, -3.0], shift: 0.47, mood: 1.0 },
            Step::Explore => Shot { yaw: 0.62, pitch: 0.14, distance: 63.0, focus: CENTER, shift: ASIDE, mood: 0.45 },
        }
    }
}

/// How far someone got, as kept in the preferences.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Progress {
    /// It hasn't been offered.
    #[default]
    New,
    At(Step),
    /// Seen or skipped.
    Done,
}

impl Progress {
    pub const ALL: [(Progress, &str); 6] = [
        (Progress::New, "new"),
        (Progress::At(Step::Hello), "hello"),
        (Progress::At(Step::Bluetooth), "bluetooth"),
        (Progress::At(Step::Connect), "connect"),
        (Progress::At(Step::Explore), "explore"),
        (Progress::Done, "done"),
    ];

    /// The step to open on, if any. `asked` is whether macOS already asked about Bluetooth: then
    /// this isn't the first launch, but one from before there was a welcome.
    pub fn start(self, asked: impl FnOnce() -> bool) -> Option<Step> {
        match self {
            Progress::New => (!asked()).then_some(Step::Hello),
            Progress::At(step) => Some(step),
            Progress::Done => None,
        }
    }
}

/// Something to do with the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Try {
    Turn,
    Open,
    /// With a headset that has noise control.
    Noise,
    /// Without one.
    Fold,
}

pub struct Welcome {
    pub step: Step,
    /// The steps shown before this one.
    seen: Vec<Step>,
    tried: Vec<Try>,
    /// The noise mode when there was one to change.
    mode: Option<NoiseMode>,
    /// The title a screen reader last heard.
    said: String,
}

/// What a button does.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Act {
    Next,
    Ask,
    Privacy,
    Pairing,
    Connect(String),
    Explore,
    Finish,
}

struct Button {
    label: String,
    act: Act,
}

/// The words of a step, in the current language.
struct Page {
    title: String,
    body: String,
    /// The one Return presses. Without it, what the page is waiting for.
    main: Result<Button, String>,
    others: Vec<Button>,
}

impl State {
    /// Shows the welcome from `step` on.
    pub fn welcome_from(&mut self, step: Step) {
        self.welcome = Some(Welcome {
            step,
            seen: Step::ALL.into_iter().filter(|before| *before < step).collect(),
            tried: Vec::new(),
            mode: None,
            said: String::new(),
        });
        self.enter(step.fits(&self.status));
    }

    /// Shows it again, from the Help menu.
    pub fn welcome_again(&mut self) {
        self.show_window();
        if self.welcome.is_none() {
            self.welcome_from(Step::Hello);
        }
    }

    /// Whether the model's parts can be used. In the welcome, only once it gets to them.
    pub fn exploring(&self) -> bool {
        self.welcome.as_ref().is_none_or(|welcome| welcome.step == Step::Explore)
    }

    /// Moves on if what the step is there for happened.
    pub fn guide(&mut self) {
        if let Some(welcome) = &self.welcome {
            let next = welcome.step.fits(&self.status);
            if next != welcome.step {
                self.enter(next);
            }
            self.know_them();
        }
    }

    /// Shows the shape of the pair that's about to connect, going by its name.
    fn know_them(&mut self) {
        if let Status::Waiting { paired, .. } = &self.status
            && let Some(pair) = paired.first()
        {
            self.scene.generation = Generation::from_name(&pair.name);
        }
    }

    fn enter(&mut self, step: Step) {
        let Some(welcome) = &mut self.welcome else { return };
        if welcome.step != step {
            welcome.seen.push(welcome.step);
            welcome.step = step;
        }
        self.scene.close();
        self.scene.point_at(None);
        self.know_them();
        if step == Step::Explore {
            self.scene.look(View::Hero);
        }
        self.scene.compose(step.shot());
        if step == Step::Connect {
            // The button to hold.
            self.scene.beacon(Region::PowerButton, Side::Left);
        }
        self.keep_progress(Progress::At(step));
        self.follow();
    }

    /// Goes to the app, for good.
    pub fn leave_welcome(&mut self) {
        if self.welcome.take().is_none() {
            return;
        }
        self.keep_progress(Progress::Done);
        self.scene.point_at(None);
        self.scene.set_open(None);
        self.scene.leave_shot();
        if self.still.get() {
            self.scene.step_still(0.0);
        }
        self.follow();
    }

    /// Lights the model as the step wants it, whatever the headset says, and gives the waves to go
    /// with it, if it has its own.
    pub fn light(&mut self) -> Option<Waves> {
        let step = self.welcome.as_ref()?.step;
        // Asleep, until they connect.
        self.scene.presence.target = if step == Step::Connect { 0.45 } else { 1.0 };
        match step {
            Step::Bluetooth if !matches!(self.status, Status::Denied) => Some(Waves::Through(0.6)),
            Step::Explore => None,
            _ => Some(Waves::None),
        }
    }

    /// Moves the model over in a narrow window, where it would end up behind the words.
    pub fn make_room(&mut self) {
        if let Some(welcome) = &self.welcome {
            let missing = 1.0 - self.stage.get()[0] / WINDOW.0;
            self.scene.shift.target = welcome.step.shot().shift + 0.6 * missing.max(0.0);
        }
    }

    /// Sees what was tried on the model, and has a screen reader say what's new. True when the
    /// view has something to show for it.
    pub fn notice(&mut self, tx: &mut Tx) -> bool {
        let mode = self.headset().and_then(|headset| headset.noise).map(|noise| noise.mode);
        let Some(welcome) = &mut self.welcome else { return false };
        let before = welcome.tried.len();
        if welcome.step == Step::Explore {
            let first = *welcome.mode.get_or_insert(mode.unwrap_or(NoiseMode::Off));
            if mode.is_none() {
                welcome.mode = None;
            }
            for (done, what) in [
                (self.scene.view.is_none(), Try::Turn),
                (self.scene.open.is_some(), Try::Open),
                (mode.is_some_and(|mode| mode != first), Try::Noise),
                (self.scene.flat, Try::Fold),
            ] {
                if done && !welcome.tried.contains(&what) {
                    welcome.tried.push(what);
                }
            }
        }
        let changed = welcome.tried.len() != before;
        let page = self.page();
        if let (Some(page), Some(welcome)) = (page, &mut self.welcome)
            && welcome.said != page.title
        {
            tx.announce(format!("{}. {}", page.title, page.body), LiveRegion::Polite);
            welcome.said = page.title;
        }
        changed
    }

    /// The things to try, which depend on what's connected.
    fn tries(&self) -> [Try; 3] {
        let noise = self.headset().is_some_and(|headset| headset.noise.is_some());
        [Try::Turn, Try::Open, if noise { Try::Noise } else { Try::Fold }]
    }

    /// Does it for them, which is how it goes with the keyboard.
    fn show_me(&mut self, what: Try) {
        match what {
            Try::Turn => {
                self.scene.set_open(None);
                self.scene.spin();
                if let Some(welcome) = &mut self.welcome
                    && !welcome.tried.contains(&what)
                {
                    welcome.tried.push(what);
                }
            }
            Try::Open => self.act(Action::Cushion(Side::Right)),
            Try::Noise => {
                self.scene.set_open(None);
                self.act(Action::Noise);
            }
            Try::Fold => self.act(Action::Flat),
        }
    }

    fn welcome_act(&mut self, act: &Act, tx: &mut Tx) {
        match act {
            Act::Next => self.enter(Step::Connect.fits(&self.status)),
            Act::Ask => self.ask(),
            // Nothing to fall back to: the page already says where to go.
            Act::Privacy => _ = tx.open_url(PRIVACY),
            Act::Pairing => _ = tx.open_url(PAIRING),
            Act::Connect(address) => self.request(Request::Connect(address.clone())),
            Act::Explore => self.enter(Step::Explore),
            Act::Finish => self.leave_welcome(),
        }
    }

    /// Return and Escape, when nothing with the focus wants them.
    pub fn welcome_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(page) = self.page() else { return false };
        match (&event.key, page.main) {
            (Key::Enter, Ok(button)) => self.welcome_act(&button.act, tx),
            (Key::Escape, _) => self.leave_welcome(),
            _ => return false,
        }
        true
    }

    fn page(&self) -> Option<Page> {
        let welcome = self.welcome.as_ref()?;
        let button = |label: &str, act| Button { label: tr(label).to_owned(), act };
        let page = |title: &str, body: &str, main, others| {
            Some(Page { title: tr(title).to_owned(), body: tr(body).to_owned(), main, others })
        };
        let later = || button("Look Around First", Act::Explore);
        match (welcome.step, &self.status) {
            (Step::Hello, _) => page(
                "Your headphones, up close",
                "Noise control, the equalizer and every other setting, around a model you can turn, open and press like the real thing.",
                Ok(button("Get Started", Act::Next)),
                vec![],
            ),
            (Step::Bluetooth, Status::Denied) => page(
                "Bluetooth is off for Oto",
                "Without it, Oto can't reach your headphones. Turn Oto on in System Settings, under Privacy & Security › Bluetooth.",
                Ok(button("Open System Settings", Act::Privacy)),
                vec![later()],
            ),
            (Step::Bluetooth, Status::Asking) => page(
                "First, Bluetooth",
                "Choose Allow in the window from macOS.",
                Err(tr("Waiting for Your Answer…").to_owned()),
                vec![],
            ),
            (Step::Bluetooth, _) => page(
                "First, Bluetooth",
                "Oto uses it to read and change your headphones' settings, and for nothing else. macOS asks you next: choose Allow.",
                Ok(button("Continue", Act::Ask)),
                vec![],
            ),
            (Step::Connect, Status::Waiting { paired, failed }) => {
                let body = match failed {
                    Some(name) => fill("{} didn't answer. Check that they're on and close to this Mac.", name),
                    None => tr("Hold the power button until they start. Oto takes it from there.").to_owned(),
                };
                let title = tr("Turn them on").to_owned();
                if paired.is_empty() && failed.is_some() {
                    // The link names them again in a moment.
                    return Some(Page { title, body, main: Err(tr("One Moment…").to_owned()), others: vec![later()] });
                }
                let Some(first) = paired.first() else {
                    return page(
                        "Pair your headphones",
                        "With them off, hold the power button until the light blinks blue. Then choose them in Bluetooth settings.",
                        Ok(button("Open Bluetooth Settings", Act::Pairing)),
                        vec![later()],
                    );
                };
                let connect = |device: &Paired| {
                    let again = failed.as_ref() == Some(&device.name);
                    let label = fill(if again { "Try {} Again" } else { "Connect {}" }, &device.name);
                    Button { label, act: Act::Connect(device.address.clone()) }
                };
                let others = paired.iter().skip(1).take(2).map(connect).chain([later()]).collect();
                Some(Page { title, body, main: Ok(connect(first)), others })
            }
            (Step::Connect, status) => {
                let title = match status {
                    Status::Connecting(name) => fill("Connecting to {}…", name),
                    _ => tr("Looking for your headphones…").to_owned(),
                };
                let body = tr("This takes a second or two.").to_owned();
                Some(Page { title, body, main: Err(tr("One Moment…").to_owned()), others: vec![later()] })
            }
            (Step::Explore, _) if self.tries().iter().all(|what| welcome.tried.contains(what)) => page(
                "That's all there is to it",
                "Every label on the model works the same way: press it, or press the part it points at.",
                Ok(button("Start Using Oto", Act::Finish)),
                vec![],
            ),
            (Step::Explore, _) => page(
                "Now try them out",
                "The parts work like the real ones. Try these on the model, or press one here to see it done.",
                Ok(button("Start Using Oto", Act::Finish)),
                vec![],
            ),
        }
    }

    /// Which of the steps this one is, and out of how many, counting only those that apply.
    fn place(&self) -> Option<(usize, usize)> {
        let welcome = self.welcome.as_ref()?;
        let next = match self.status {
            // It isn't known yet what can be skipped.
            Status::Starting => Step::Bluetooth,
            _ => Step::Connect.fits(&self.status),
        };
        let applies = |step: &Step| match step.cmp(&welcome.step) {
            Ordering::Less => welcome.seen.contains(step),
            Ordering::Equal => true,
            Ordering::Greater => *step >= next,
        };
        let steps: Vec<Step> = Step::ALL.into_iter().filter(applies).collect();
        Some((steps.iter().position(|step| *step == welcome.step)? + 1, steps.len()))
    }
}

fn ground(look: &Look) -> Color {
    Color::srgb(if look.dark { 0x0d_0c11 } else { 0xf6_f3f1 })
}

/// The backdrop is all there from a little colored light on, so the words always read.
pub fn backdrop_opacity(scene: &Scene) -> f32 {
    (scene.mood.value * 2.5).clamp(0.0, 1.0)
}

/// The colored light behind the model. It goes with the scene's.
pub fn backdrop(s: &State, look: &Look) -> El {
    let (warm, cool) = if look.dark {
        (Color::srgb(0xff_7a30).alpha(0.30), Color::srgb(0x3d_52ff).alpha(0.32))
    } else {
        (Color::srgb(0xff_a566).alpha(0.50), Color::srgb(0x7f_97ff).alpha(0.46))
    };
    let glow = |center, radius: [f32; 2], color: Color| {
        let stops =
            [(0.0, 1.0), (0.25, 0.80), (0.5, 0.42), (0.75, 0.12), (1.0, 0.0)].map(|(at, share)| (at, color.alpha(color.a * share)));
        el().absolute(0.0, 0.0).w_full().h_full().radial_gradient(center, radius, stops)
    };
    el().key("backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .inert()
        .fill(ground(look).alpha(0.94))
        .live_opacity(&s.backdrop)
        .child(glow([0.46, 0.72], [460.0, 420.0], warm))
        .child(glow([0.98, 0.20], [520.0, 480.0], cool))
}

/// The words, over the stage.
pub fn view(s: &State, look: &Look) -> Option<El> {
    let (welcome, page) = (s.welcome.as_ref()?, s.page()?);
    let words = col()
        .key(format!("page-{}", page.title))
        .w_full()
        .gap(12.0)
        .transition(Transition::offset(0.0, 14.0).combined(Transition::opacity()))
        .children((welcome.step == Step::Explore).then(|| connected(s, look)).flatten())
        .child(text(page.title).role("heading").w_full().wrap().text_wrap(TextWrap::Balance).font(TITLE).color(look.ink))
        .child(text(page.body).w_full().wrap().font(TEXT).color(look.soft()));
    let main = match page.main {
        Ok(button) => main_button(&button.label, look).focusable(true).cursor(Cursor::Pointer).on_press(press(button.act)),
        Err(waiting) => main_button(&waiting, look).opacity(0.5).disabled(true),
    };
    let others = page.others.into_iter().enumerate().map(|(i, button)| {
        quiet_button(&format!("welcome-other-{i}"), &button.label, look)
            .h(40.0)
            .radius(20.0)
            .fill(look.button())
            .on_press(press(button.act))
    });
    let tries = (welcome.step == Step::Explore).then(|| {
        let note = s.prefs.menu_bar.then(|| {
            row()
                .w_full()
                .gap(12.0)
                .px(ROW)
                .items_center()
                .child(el().w(34.0).center().child(symbol("headphones", 14.0, look.soft())))
                .child(
                    text(tr("Oto is in the menu bar too, with the battery and noise control."))
                        .grow(1.0)
                        .wrap()
                        .font(SMALL)
                        .color(look.soft()),
                )
        });
        col()
            .key("tries")
            // The rows' own margins hang out, so what's in them lines up with the words.
            .ml(-ROW)
            .w(WIDTH + ROW * 2.0)
            .gap(4.0)
            .children(s.tries().map(|what| try_row(what, welcome.tried.contains(&what), look)))
            .children(note.map(|note| note.pt(8.0)))
    });
    let column = col()
        .key("welcome-words")
        .w(WIDTH)
        .gap(24.0)
        .child(words)
        .children(tries)
        .child(row().key("welcome-buttons").w_full().flex_wrap().gap(8.0).items_center().child(main).children(others));
    let place = col().key("welcome-place").absolute(LEFT, 0.0).w(WIDTH).h_full().justify_center().child(column);
    // Keeps what the camera brings close from showing through the words.
    let shade = el().key("welcome-shade").absolute(0.0, 0.0).w(WORDS + 40.0).h_full().inert().linear_gradient(
        std::f32::consts::FRAC_PI_2,
        [(0.0, 1.0), (0.35, 1.0), (0.75, 0.45), (1.0, 0.0)].map(|(at, share)| (at, ground(look).alpha(share))),
    );
    let skip = (welcome.step != Step::Explore).then(|| {
        quiet_button("welcome-skip", tr("Skip"), look)
            .pin(None, Some(MARGIN), Some(MARGIN + 4.0), None)
            .on_press(|s: &mut State| s.leave_welcome())
    });
    Some(
        el().key("welcome")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .transition(Transition::opacity())
            .child(shade)
            .child(place)
            .children(dots(s, look))
            .children(skip),
    )
}

fn press(act: Act) -> impl Fn(&mut State, &mut Tx) {
    move |s, tx| s.welcome_act(&act, tx)
}

fn main_button(label: &str, look: &Look) -> El {
    let ink = if look.dark { Color::srgb(0x1b_1b1d) } else { Color::WHITE };
    row()
        .key("welcome-main")
        .role("button")
        .label(label.to_owned())
        .h(40.0)
        .px(22.0)
        .center()
        .radius(20.0)
        .fill(look.accent)
        .child(text(label.to_owned()).font(TextStyle::new(14.0, 600.0)).color(ink))
}

fn quiet_button(key: &str, label: &str, look: &Look) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .h(32.0)
        .px(14.0)
        .center()
        .radius(16.0)
        .hover(look.hover())
        .cursor(Cursor::Pointer)
        .child(text(label.to_owned()).font(TextStyle::new(13.0, 500.0)).color(look.soft()))
}

/// Which headphones they are, once they are.
fn connected(s: &State, look: &Look) -> Option<El> {
    let headset = s.headset()?;
    let line = row()
        .key("connected")
        .gap(6.0)
        .items_center()
        .child(symbol("checkmark.circle.fill", 13.0, look.accent))
        .child(text(fill("{} connected", &headset.model)).font(HEADING).color(look.accent));
    Some(line)
}

fn try_row(what: Try, done: bool, look: &Look) -> El {
    let (icon, title, detail) = match what {
        Try::Turn => ("rotate.3d", "Turn them", "Drag to look around. Pinch to get closer."),
        Try::Open => ("hand.tap", "Open a cushion", "Press one to see the driver inside."),
        Try::Noise => ("ear.and.waveform", "Switch noise control", "Press the NC/AMBIENT button on the left cup."),
        Try::Fold => ("arrow.down.right.and.arrow.up.left", "Fold them flat", "Press the arm above a cup."),
    };
    let (title, detail) = (tr(title), tr(detail));
    let badge = el().size(34.0, 34.0).radius(17.0).center();
    let badge = if done {
        let ink = if look.dark { Color::srgb(0x1b_1b1d) } else { Color::WHITE };
        badge.fill(look.accent).child(symbol("checkmark", 13.0, ink))
    } else {
        badge.fill(look.button()).child(symbol(icon, 15.0, look.ink))
    };
    let label = if done { format!("{title}, {}. {detail}", tr("done")) } else { format!("{title}. {detail}") };
    row()
        .key(format!("try-{what:?}"))
        .role("button")
        .label(label)
        .focusable(true)
        .w_full()
        .min_h(54.0)
        .px(ROW)
        .py(8.0)
        .gap(12.0)
        .items_center()
        .radius(16.0)
        .continuous_corners()
        .hover(look.hover())
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut State| s.show_me(what))
        .child(badge)
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(title.to_owned()).font(HEADING).color(look.ink))
                .child(text(detail.to_owned()).w_full().wrap().font(BODY).color(look.soft())),
        )
}

fn dots(s: &State, look: &Look) -> Option<El> {
    let (at, count) = s.place()?;
    let dot = |i: usize| {
        let here = i + 1 == at;
        el().key(format!("dot-{i}")).size(if here { 18.0 } else { 6.0 }, 6.0).radius(3.0).fill(if here {
            look.accent
        } else {
            look.ink.alpha(0.22)
        })
    };
    let label = fill("Step {} of {}", at).replacen("{}", &count.to_string(), 1);
    Some(
        row()
            .key("dots")
            .role("img")
            .label(label)
            .pin(Some(LEFT), None, None, Some(30.0))
            .gap(6.0)
            .motion(rune::tok::motion::SNAPPY)
            .children((0..count).map(dot)),
    )
}

#[cfg(test)]
mod tests {
    use rune::Mods;

    use super::*;
    use crate::bluetooth::Event;
    use crate::demo;
    use crate::prefs::Prefs;
    use crate::scene::CLOSEST;

    fn scene(name: &str) -> State {
        let mut state = State::default();
        demo::SCENES.iter().find(|(scene, _)| *scene == name).expect("a known scene").1(&mut state);
        state
    }

    fn first_launch() -> State {
        State::launch(Prefs::default(), Progress::New.start(|| false))
    }

    fn connected() -> Event {
        Event::State(Box::new(scene("hero").headset().expect("connected").clone()))
    }

    fn step(s: &State) -> Option<Step> {
        s.welcome.as_ref().map(|welcome| welcome.step)
    }

    fn title(s: &State) -> String {
        s.page().map(|page| page.title).unwrap_or_default()
    }

    /// Presses the main button, as Return does.
    fn go_on(s: &mut State) -> bool {
        s.welcome_key(&KeyEvent { key: Key::Enter, mods: Mods::default() }, &mut Tx::default())
    }

    #[test]
    fn it_shows_on_the_first_launch_only() {
        assert_eq!(Progress::New.start(|| false), Some(Step::Hello));
        assert_eq!(Progress::New.start(|| true), None, "they used Oto before there was a welcome");
        assert_eq!(Progress::Done.start(|| false), None);
        assert!(State::launch(Prefs::default(), None).welcome.is_none());
    }

    #[test]
    fn it_goes_from_hello_to_the_app() {
        let mut s = first_launch();
        s.hear(Event::Unasked);
        assert_eq!((step(&s), s.place()), (Some(Step::Hello), Some((1, 4))));
        go_on(&mut s);
        assert_eq!(step(&s), Some(Step::Bluetooth));
        assert!(matches!(s.status, Status::Unasked), "macOS asks only when they go on");
        go_on(&mut s);
        assert!(matches!(s.status, Status::Asking));
        go_on(&mut s);
        assert_eq!(step(&s), Some(Step::Bluetooth), "it waits for the answer");
        s.hear(Event::Waiting(vec![]));
        assert_eq!((step(&s), s.place()), (Some(Step::Connect), Some((3, 4))));
        assert_eq!(s.prefs.welcome, Progress::At(Step::Connect));
        s.hear(connected());
        assert_eq!(step(&s), Some(Step::Explore));
        go_on(&mut s);
        assert_eq!((step(&s), s.prefs.welcome), (None, Progress::Done));
        assert_eq!((s.scene.shift.target, s.scene.mood.target), (0.0, 0.0));
    }

    #[test]
    fn a_connected_pair_skips_what_it_can() {
        let mut s = first_launch();
        s.hear(connected());
        assert_eq!((step(&s), s.place()), (Some(Step::Hello), Some((1, 2))));
        go_on(&mut s);
        assert_eq!((step(&s), s.place()), (Some(Step::Explore), Some((2, 2))));
    }

    #[test]
    fn a_no_leaves_a_way_on_and_a_way_back() {
        let mut s = scene("welcome-asking");
        s.hear(Event::Denied);
        assert_eq!(title(&s), "Bluetooth is off for Oto");
        let page = s.page().unwrap();
        assert_eq!(page.main.ok().map(|button| button.act), Some(Act::Privacy));
        assert_eq!(page.others.iter().map(|button| &button.act).collect::<Vec<_>>(), [&Act::Explore]);
        // Allowed after all.
        s.hear(Event::Waiting(vec![]));
        assert_eq!(step(&s), Some(Step::Connect));
        let mut s = scene("welcome-denied");
        s.welcome_act(&Act::Explore, &mut Tx::default());
        s.hear(Event::Denied);
        assert_eq!(step(&s), Some(Step::Explore), "and it isn't brought up again");
    }

    #[test]
    fn it_picks_up_where_it_was_left() {
        for (left, now, expected) in [
            // macOS opens the app again when its permission changes.
            (Step::Bluetooth, Event::Waiting(vec![]), Step::Connect),
            (Step::Bluetooth, Event::Denied, Step::Bluetooth),
            (Step::Connect, connected(), Step::Explore),
            (Step::Connect, Event::Unasked, Step::Bluetooth),
            (Step::Explore, Event::Unasked, Step::Explore),
        ] {
            let mut s = State::launch(Prefs::default(), Progress::At(left).start(|| true));
            s.hear(now.clone());
            assert_eq!(step(&s), Some(expected), "{left:?} {now:?}");
        }
    }

    #[test]
    fn skipping_is_for_good() {
        for left in ["welcome", "welcome-bluetooth", "welcome-asking", "welcome-denied", "welcome-pair", "welcome-explore"] {
            let mut s = scene(left);
            assert!(s.welcome_key(&KeyEvent { key: Key::Escape, mods: Mods::default() }, &mut Tx::default()));
            assert!(s.welcome.is_none());
            assert_eq!(s.prefs.welcome.start(|| false), None, "{left}");
            assert!(!go_on(&mut s), "Return is the app's again");
        }
    }

    #[test]
    fn skipping_bluetooth_leaves_it_to_ask_for_later() {
        let mut s = scene("welcome");
        s.leave_welcome();
        assert!(matches!(s.status, Status::Unasked));
        s.ask();
        assert!(matches!(s.status, Status::Asking));
    }

    #[test]
    fn seeing_it_again_changes_nothing() {
        let mut s = scene("hero");
        s.prefs.welcome = Progress::Done;
        s.welcome_again();
        assert_eq!(step(&s), Some(Step::Hello));
        go_on(&mut s);
        assert_eq!((step(&s), s.prefs.welcome), (Some(Step::Explore), Progress::Done));
    }

    #[test]
    fn trying_things_out_checks_them_off() {
        let mut s = scene("welcome-explore");
        let mut tx = Tx::default();
        assert!(!s.notice(&mut tx));
        s.scene.orbit(40.0, 0.0);
        assert!(s.notice(&mut tx));
        s.act(Action::Cushion(Side::Left));
        assert!(s.notice(&mut tx));
        assert_eq!(title(&s), "Now try them out");
        // On the headphones themselves, too.
        s.set_mode(NoiseMode::Off);
        assert!(s.notice(&mut tx));
        assert_eq!(title(&s), "That's all there is to it");
    }

    #[test]
    fn each_can_be_shown_instead() {
        for name in ["welcome-explore", "welcome-alone"] {
            let mut s = scene(name);
            for what in s.tries() {
                s.show_me(what);
                s.notice(&mut Tx::default());
                assert!(s.welcome.as_ref().unwrap().tried.contains(&what), "{name} {what:?}");
            }
        }
    }

    #[test]
    fn the_model_is_only_to_look_at_until_the_last_step() {
        let mut s = scene("welcome");
        let shot = s.scene.distance.target;
        s.act(Action::Flat);
        s.front();
        assert!(!s.scene.flat && s.scene.distance.target == shot);
    }

    #[test]
    fn the_paired_headphones_are_the_ones_shown() {
        let mut s = scene("welcome-asking");
        s.hear(Event::Waiting(vec![Paired { name: "WH-1000XM5".into(), address: String::new() }]));
        assert_eq!(s.scene.generation, Generation::Xm5);
    }

    #[test]
    fn no_picture_is_closer_than_the_model_is_made_for() {
        for step in Step::ALL {
            assert!(step.shot().distance >= CLOSEST, "{step:?}");
        }
    }

    #[test]
    fn the_button_to_hold_is_in_sight() {
        let mut s = scene("welcome-connect");
        for generation in Generation::ALL {
            s.scene.generation = generation;
            s.place_labels(1.0);
            assert!(s.spots.iter().any(|spot| spot.action == Action::Power && spot.shown), "{generation:?}");
        }
    }
}
