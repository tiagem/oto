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
use crate::ui::{BODY, HEADING, Look, MARGIN, PAIRING, PANEL, PRIVACY, SMALL, WINDOW};

/// The words' column, from the window's left edge.
const LEFT: f32 = 48.0;
const WIDTH: f32 = 352.0;
/// Where the words end and the model has the stage to itself.
pub const WORDS: f32 = LEFT + WIDTH;
/// How far right of the middle the model sits, next to the words.
const ASIDE: f32 = 0.42;

/// Going between the welcome and the app, in seconds: what's there leaves, the stage takes its new
/// size, and then the rest comes in.
const CLEARED: f64 = 0.30;
const SETTLED: f64 = 0.70;
/// For this long after a step comes up, a press was meant for the one before.
const FRESH: f64 = 0.5;
/// How long the model stays where it was dragged to, in the steps that show a picture of it.
const STRAY: f64 = 0.8;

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
            (_, Status::Unasked | Status::Asking | Status::Denied | Status::Off) => Step::Bluetooth,
            (_, Status::Connected(_)) => Step::Explore,
            _ => Step::Connect,
        }
    }

    fn shot(self) -> Shot {
        match self {
            Step::Hello => Shot { yaw: 1.2, pitch: -0.12, distance: 27.0, focus: [3.8, -6.2, 0.0], shift: 0.42, mood: 1.0 },
            Step::Bluetooth => Shot { yaw: 0.95, pitch: 0.30, distance: 37.0, focus: [3.0, -5.6, 0.0], shift: 0.42, mood: 1.0 },
            Step::Connect => Shot { yaw: -2.30, pitch: -0.26, distance: 27.0, focus: [-6.4, -7.3, -3.0], shift: 0.47, mood: 1.0 },
            Step::Explore => Shot { yaw: 0.62, pitch: 0.14, distance: 66.0, focus: CENTER, shift: ASIDE, mood: 0.45 },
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
    /// The title and the text a screen reader last heard.
    said: (String, String),
    /// When this step came up.
    since: f64,
    /// Where the camera was dragged to, and when.
    stray: Option<([f32; 3], f64)>,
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
    /// The one Return presses when nothing has the focus. Without it, what the page is waiting for.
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
            said: Default::default(),
            since: self.clock,
            stray: None,
        });
        self.enter(step.fits(&self.status));
    }

    /// Shows it again, from the Help menu.
    pub fn welcome_again(&mut self) {
        self.show_window();
        if self.welcome.is_none() {
            self.pass();
            self.welcome_from(Step::Hello);
        }
    }

    /// Starts the way between the welcome and the app, or is there already with reduced motion.
    fn pass(&mut self) {
        self.abrupt = self.still.get();
        if self.abrupt {
            // The labels are placed before the layout says so.
            let [width, height] = self.stage.get();
            let panel = if self.welcome.is_none() { PANEL + MARGIN } else { -PANEL - MARGIN };
            self.stage.set([width + panel, height]);
        }
        self.passage = if self.still.get() { f64::NEG_INFINITY } else { self.clock };
    }

    fn passed(&self) -> f64 {
        self.clock - self.passage
    }

    /// Whether the panel has its place next to the stage.
    pub fn panel_fits(&self) -> bool {
        self.welcome.is_none() == (self.passed() >= CLEARED)
    }

    /// Whether everything is in place, and what belongs there can come in.
    pub fn arrived(&self) -> bool {
        self.passed() >= SETTLED
    }

    /// Keeps the frames coming on the way. True when the view has something to change.
    pub fn go_through(&mut self, before: f64, tx: &mut Tx) -> bool {
        if std::mem::take(&mut self.abrupt) {
            tx.instant();
        }
        // The stage's edge would cut the waves while there's no panel for them to go behind.
        self.scene.wave_veil.target = if self.arrived() { 1.0 } else { 0.0 };
        let next = [CLEARED, SETTLED].map(|mark| self.passage + mark).into_iter().find(|at| *at > self.clock);
        if let Some(at) = next {
            tx.wake_at(at);
        }
        [CLEARED, SETTLED].iter().any(|mark| (before - self.passage < *mark) != (self.passed() < *mark))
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
            self.point_out();
        }
    }

    /// Lights the button to hold, while there's a reason to.
    fn point_out(&mut self) {
        if self.holding() {
            self.scene.beacon(Region::PowerButton, Side::Left);
        } else if !self.exploring() {
            self.scene.point_at(None);
        }
    }

    /// Whether the welcome is asking to hold the power button.
    pub fn holding(&self) -> bool {
        self.welcome.as_ref().is_some_and(|welcome| welcome.step == Step::Connect) && matches!(self.status, Status::Waiting { .. })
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
        (welcome.since, welcome.stray) = (self.clock, None);
        self.scene.close();
        self.scene.point_at(None);
        self.know_them();
        if step == Step::Explore {
            self.scene.look(View::Hero);
        }
        self.scene.compose(step.shot());
        self.point_out();
        self.keep_progress(Progress::At(step));
        self.follow();
    }

    /// Goes to the app, for good.
    pub fn leave_welcome(&mut self) {
        if self.welcome.is_none() {
            return;
        }
        self.pass();
        self.welcome = None;
        self.keep_progress(Progress::Done);
        self.scene.point_at(None);
        self.scene.set_open(None);
        self.scene.leave_shot();
        self.follow();
    }

    /// Lights the model as the step wants it, whatever the headset says, and gives the waves to go
    /// with it, if it has its own.
    pub fn light(&mut self) -> Option<Waves> {
        let step = self.welcome.as_ref()?.step;
        // Asleep, until they connect.
        self.scene.presence.target = if step == Step::Connect { 0.45 } else { 1.0 };
        match step {
            Step::Bluetooth if !matches!(self.status, Status::Denied | Status::Off) => Some(Waves::Through(0.6)),
            Step::Explore => None,
            _ => Some(Waves::None),
        }
    }

    /// Keeps the model clear of the words: further over in a narrow window, and further away in the
    /// views that would bring it over them.
    pub fn make_room(&mut self) {
        let Some(step) = self.welcome.as_ref().map(|welcome| welcome.step) else { return };
        let shot = step.shot();
        let (distance, shift) = match (step, self.scene.view) {
            (Step::Explore, None) => (self.scene.distance.target.max(44.0), ASIDE),
            (Step::Explore, Some(view)) => room(view),
            _ => (self.scene.distance.target, shot.shift),
        };
        let missing = 1.0 - self.stage.get()[0] / WINDOW.0;
        self.scene.distance.target = distance;
        self.scene.shift.target = shift + 0.6 * missing.max(0.0);
        if step != Step::Explore {
            self.bring_back(shot);
        }
    }

    /// Goes back to the step's picture a moment after the model was dragged away from it.
    fn bring_back(&mut self, shot: Shot) {
        let held = self.handling();
        let Some(welcome) = &mut self.welcome else { return };
        let at = [self.scene.yaw.target, self.scene.pitch.target, self.scene.distance.target];
        if self.scene.shows(shot) {
            welcome.stray = None;
        } else if held || welcome.stray.is_none_or(|(before, _)| before != at) {
            welcome.stray = Some((at, self.clock));
        } else if welcome.stray.is_some_and(|(_, since)| self.clock - since > STRAY) {
            self.scene.compose(shot);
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
        if let (Some(page), Some(welcome)) = (page, &mut self.welcome) {
            let waiting = page.main.err().unwrap_or_default();
            let words =
                (page.title, [page.body, waiting].into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(" "));
            if welcome.said != words {
                // Only what's new.
                let news = if welcome.said.0 == words.0 { words.1.clone() } else { format!("{}. {}", words.0, words.1) };
                tx.announce(news, LiveRegion::Polite);
                welcome.said = words;
                // One set of words for the other, with nothing in between.
                self.abrupt = self.still.get();
            }
        }
        // It has to notice when the model has been left alone.
        if let Some((_, since)) = self.welcome.as_ref().and_then(|welcome| welcome.stray) {
            tx.wake_at(since + STRAY + 0.02);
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
                self.scene.spin(self.still.get());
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
        if self.welcome.as_ref().is_some_and(|welcome| self.clock - welcome.since < FRESH) {
            return;
        }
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

    /// Return and Escape, when nothing has the focus or what has it doesn't want them.
    pub fn welcome_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(page) = self.page() else { return false };
        if tx.key_repeat() {
            return matches!(event.key, Key::Enter | Key::Escape);
        }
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
                "Adjust noise control and the equalizer from your Mac. Turn the model, open the cushions and try the buttons.",
                Ok(button("Get Started", Act::Next)),
                vec![],
            ),
            (Step::Bluetooth, Status::Denied) => page(
                "Oto can't use Bluetooth",
                "Without it, Oto can't reach your headphones. Turn Oto on in System Settings, under Privacy & Security › Bluetooth.",
                Ok(button("Open System Settings", Act::Privacy)),
                vec![later()],
            ),
            (Step::Bluetooth, Status::Off) => page(
                "Turn on Bluetooth on your Mac",
                "Oto needs it to reach your headphones, and carries on as soon as it's on.",
                Ok(button("Open Bluetooth Settings", Act::Pairing)),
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
                "Oto uses Bluetooth to check the battery, adjust sound and control playback. Choose Allow when macOS asks.",
                Ok(button("Continue", Act::Ask)),
                vec![],
            ),
            (Step::Connect, Status::Waiting { paired, failed }) => {
                let body = match failed {
                    Some(name) => fill("{} didn't answer. Check that they're on and close to this Mac.", name),
                    None => tr("On the headphones, hold the power button until they start.").to_owned(),
                };
                let title = tr("Turn them on").to_owned();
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
                Some(Page { title, body: String::new(), main: Err(tr("One Moment…").to_owned()), others: vec![later()] })
            }
            (Step::Explore, _) if self.tries().iter().all(|what| welcome.tried.contains(what)) => page(
                "That's all there is to it",
                "Every label on the model works the same way: press it, or press the part it points at.",
                Ok(button("Start Using Oto", Act::Finish)),
                vec![],
            ),
            (Step::Explore, _) => page(
                "Now try them out",
                "The parts work like the real ones. Try these on the model, or press one here and Oto does it for you.",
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

/// How far the camera is in each view, and how far over, for the model and its waves to be next to
/// the words.
fn room(view: View) -> (f32, f32) {
    match view {
        View::Hero | View::Flat => (66.0, ASIDE),
        View::Buttons => (48.0, 0.50),
        View::Right | View::Port => (50.0, 0.46),
        View::Inside(_) => (65.0, 0.50),
    }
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
    let (welcome, page) = (s.welcome.as_ref().filter(|_| s.arrived())?, s.page()?);
    // With reduced motion the words change at once: two sets would be on top of each other.
    let change = if s.still.get() { Transition::none() } else { Transition::offset(0.0, 14.0).combined(Transition::opacity()) };
    let words = col()
        .key(format!("page-{}", page.title))
        .w_full()
        .gap(12.0)
        .transition(change)
        .children((welcome.step == Step::Explore).then(|| connected(s, look)).flatten())
        .child(
            text(unbroken(&page.title))
                .role("heading")
                .label(page.title)
                .w_full()
                .wrap()
                .text_wrap(TextWrap::Balance)
                .font(TITLE)
                .color(look.ink),
        )
        .children((!page.body.is_empty()).then(|| text(page.body).w_full().wrap().font(TEXT).color(look.soft())));
    let main = match page.main {
        Ok(button) => main_button(&button.label, look).focusable(true).cursor(Cursor::Pointer).on_press(press(button.act)),
        Err(waiting) => waiting_line(&waiting, look),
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
        [(0.0, 1.0), (0.35, 1.0), (0.55, 0.82), (0.75, 0.45), (0.9, 0.12), (1.0, 0.0)]
            .map(|(at, share)| (at, ground(look).alpha(share))),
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

/// What the page is waiting for, in the main button's place.
fn waiting_line(words: &str, look: &Look) -> El {
    let light = el().size(16.0, 16.0).radius(8.0).center().fill(look.accent.alpha(0.24));
    row()
        .key("welcome-waiting")
        .h(40.0)
        .pr(12.0)
        .gap(9.0)
        .items_center()
        .child(light.child(el().size(8.0, 8.0).radius(4.0).fill(look.accent)))
        .child(text(words.to_owned()).font(TextStyle::new(14.0, 500.0)).color(look.ink))
}

/// Keeps names like WH-1000XM3 on one line: a word joiner on each side of a hyphen.
fn unbroken(text: &str) -> String {
    text.replace('-', "\u{2060}-\u{2060}")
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
    use rune::{Env, Mods, Runtime};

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
        State::launch(Prefs::default(), Progress::New.start(|| false), false)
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

    /// Lets a second go by.
    fn wait(s: &mut State) {
        s.tick(s.clock + 1.0, &mut Tx::default());
    }

    /// Presses the main button, as Return does, once the step has been there for a while.
    fn go_on(s: &mut State) -> bool {
        wait(s);
        press_return(s)
    }

    fn press_return(s: &mut State) -> bool {
        s.welcome_key(&KeyEvent { key: Key::Enter, mods: Mods::default() }, &mut Tx::default())
    }

    #[test]
    fn it_shows_on_the_first_launch_only() {
        assert_eq!(Progress::New.start(|| false), Some(Step::Hello));
        assert_eq!(Progress::New.start(|| true), None, "they used Oto before there was a welcome");
        assert_eq!(Progress::Done.start(|| false), None);
        assert!(State::launch(Prefs::default(), None, false).welcome.is_none());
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
        assert_eq!(title(&s), "Oto can't use Bluetooth");
        let page = s.page().unwrap();
        assert_eq!(page.main.ok().map(|button| button.act), Some(Act::Privacy));
        assert_eq!(page.others.iter().map(|button| &button.act).collect::<Vec<_>>(), [&Act::Explore]);
        // Allowed after all.
        s.hear(Event::Waiting(vec![]));
        assert_eq!(step(&s), Some(Step::Connect));
        let mut s = scene("welcome-denied");
        wait(&mut s);
        s.welcome_act(&Act::Explore, &mut Tx::default());
        s.hear(Event::Denied);
        assert_eq!(step(&s), Some(Step::Explore), "and it isn't brought up again");
    }

    #[test]
    fn bluetooth_turned_off_is_not_a_no() {
        let mut s = scene("welcome-off");
        assert_eq!((title(&s).as_str(), step(&s)), ("Turn on Bluetooth on your Mac", Some(Step::Bluetooth)));
        assert_eq!(s.page().unwrap().main.ok().map(|button| button.act), Some(Act::Pairing));
        assert_eq!(title(&scene("welcome-denied")), "Oto can't use Bluetooth");
        s.hear(Event::Waiting(vec![]));
        assert_eq!(step(&s), Some(Step::Connect), "on again");
        // It can go off at any point.
        s.hear(Event::Off);
        assert_eq!(step(&s), Some(Step::Bluetooth));
    }

    #[test]
    fn a_failure_can_be_tried_again() {
        let s = scene("welcome-failed");
        let page = s.page().unwrap();
        assert_eq!(page.main.ok().map(|button| button.label).as_deref(), Some("Try WH-1000XM3 Again"));
        assert!(page.body.contains("didn't answer"));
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
            let mut s = State::launch(Prefs::default(), Progress::At(left).start(|| true), false);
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
    fn a_second_return_does_not_skip_what_it_did_not_see() {
        let mut s = first_launch();
        s.hear(Event::Unasked);
        go_on(&mut s);
        press_return(&mut s);
        assert!(matches!(s.status, Status::Unasked), "nobody has read about Bluetooth yet");
        go_on(&mut s);
        assert!(matches!(s.status, Status::Asking));
    }

    /// The window on a scene, with what `keys` do to it a second later.
    fn typed(name: &str, keys: &[Key]) -> State {
        let mut window = Runtime::new(scene(name), crate::ui::view, crate::ui::WINDOW, Env::default());
        window.frame(0.0);
        window.state.clock = 1.0;
        for key in keys {
            window.key(KeyEvent { key: key.clone(), mods: Mods::default() });
            window.frame(1.0);
        }
        window.state
    }

    #[test]
    fn return_is_for_what_has_the_focus() {
        // Each step's main button is the first Tab gets to.
        let s = typed("welcome-bluetooth", &[Key::Tab, Key::Enter]);
        assert!(matches!(s.status, Status::Asking));
        // Then Skip, or the other way on.
        let s = typed("welcome-bluetooth", &[Key::Tab, Key::Tab, Key::Enter]);
        assert!(s.welcome.is_none() && matches!(s.status, Status::Unasked));
        let s = typed("welcome-denied", &[Key::Tab, Key::Tab, Key::Enter]);
        assert_eq!(step(&s), Some(Step::Explore));
        // The things to try come before the labels on the model.
        let s = typed("welcome-explore", &[Key::Tab, Key::Tab, Key::Enter]);
        assert_eq!((s.scene.open, step(&s)), (Some(Side::Right), Some(Step::Explore)));
    }

    #[test]
    fn the_welcome_leaves_before_the_app_comes_in() {
        let mut s = scene("welcome-explore");
        wait(&mut s);
        assert!(!s.panel_fits() && s.arrived());
        s.leave_welcome();
        assert!(!s.panel_fits() && !s.arrived(), "first the words go");
        s.tick(s.clock + CLEARED + 0.01, &mut Tx::default());
        assert!(s.panel_fits() && !s.arrived(), "then the stage makes room");
        s.tick(s.clock + SETTLED - CLEARED, &mut Tx::default());
        assert!(s.panel_fits() && s.arrived());
        // Nothing moves with reduced motion, so there's nothing to wait for.
        let mut s = scene("welcome-explore");
        wait(&mut s);
        s.still.set(true);
        s.leave_welcome();
        assert!(s.panel_fits() && s.arrived());
    }

    #[test]
    fn the_model_goes_back_after_being_dragged() {
        let mut s = scene("welcome");
        let shot = Step::Hello.shot();
        s.scene.orbit(300.0, 40.0);
        s.tick(s.clock + 0.1, &mut Tx::default());
        assert!(!s.scene.shows(shot));
        wait(&mut s);
        assert!(s.scene.shows(shot));
    }

    #[test]
    fn the_button_is_only_pointed_out_while_it_helps() {
        let mut s = scene("welcome-connect");
        let named = |s: &mut State| {
            s.place_labels(1.0);
            s.spots.iter().any(|spot| spot.action == Action::Power && spot.shown)
        };
        assert!(named(&mut s) && s.scene.hover.is_some());
        s.hear(Event::Connecting("WH-1000XM3".into()));
        assert!(!named(&mut s) && s.scene.hover.is_none());
        s.hear(Event::Failed("WH-1000XM3".into()));
        assert!(named(&mut s) && s.scene.hover.is_some());
    }

    #[test]
    fn a_screen_reader_hears_every_change() {
        let mut s = scene("welcome-bluetooth");
        s.notice(&mut Tx::default());
        let title = s.welcome.as_ref().unwrap().said.0.clone();
        s.ask();
        s.notice(&mut Tx::default());
        let said = &s.welcome.as_ref().unwrap().said;
        assert!(said.0 == title && said.1.contains("Choose Allow in the window"), "{said:?}");
    }

    /// Nothing of the model or its waves is behind the words, from the smallest window up.
    #[test]
    fn the_words_stay_clear() {
        const CLEAR: f32 = 424.0;
        for size in [[900.0, 620.0], [1080.0, 720.0], [1500.0, 860.0]] {
            for generation in Generation::ALL {
                for view in [
                    View::Hero,
                    View::Flat,
                    View::Buttons,
                    View::Right,
                    View::Port,
                    View::Inside(Side::Left),
                    View::Inside(Side::Right),
                ] {
                    let mut s = scene("welcome-explore");
                    s.scene.generation = generation;
                    match view {
                        View::Inside(side) => s.scene.set_open(Some(side)),
                        View::Flat => s.scene.set_flat(true),
                        view => s.scene.look(view),
                    }
                    s.stage.set(size);
                    s.make_room();
                    s.scene.settle();
                    let model = (0..400)
                        .map(|i| [(i % 20) as f32 / 20.0 * CLEAR, (i / 20) as f32 / 19.0 * size[1]])
                        .find(|at| s.scene.pick(*at, size).is_some());
                    let waves = Side::BOTH
                        .into_iter()
                        .flat_map(|side| (0..24).map(move |i| (side, i as f32 / 24.0 * std::f32::consts::TAU)))
                        .map(|(side, turn)| {
                            s.scene.project(side, [4.0 * turn.cos(), 4.8 * turn.sin() - 0.3, 9.0], [0.0, 0.0, 1.0], size).0[0]
                        })
                        .fold(f32::MAX, f32::min);
                    assert!(model.is_none() && waves > CLEAR, "{size:?} {generation:?} {view:?}: {model:?}, waves from {waves}");
                }
            }
        }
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
