//! The Settings window.

use rune::{Color, ColorScheme, Cursor, Cx, El, Key, SharedWindowSpec, Titlebar, Tx, WindowOptions, col, el, row, text};
use rune_kit::SegmentedControl;

use crate::app::State;
use crate::language::{Language, tr};
use crate::prefs::Prefs;
use crate::shade::Shade;
use crate::ui::{BODY, HEADING, Look, SMALL, push_button, section, setting, switch};

const WIDTH: f32 = 460.0;
/// The title and the window's buttons sit in the middle of this strip.
const TITLEBAR: f32 = 44.0;

pub fn window() -> SharedWindowSpec<State> {
    SharedWindowSpec::new("settings", tr("Settings"), (WIDTH, 500.0), view)
        .options(WindowOptions::default().resizable(false))
        .titlebar(Titlebar::new(TITLEBAR))
        .fit_content_height()
        .on_key(|_, event, tx| {
            let close = event.key == Key::Escape;
            if close {
                tx.close_window();
            }
            close
        })
        .on_close(|s, _| s.settings = None)
        .on_open_failed(|s, _, _| s.settings = None)
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let look = Look::new(s.prefs.dark(cx.system_dark()));
    cx.help_look(look.help());
    let ground = if look.dark { Color::srgb(0x1e_1e20) } else { Color::srgb(0xf0_f0f2) };
    let title =
        row().key("title").w_full().h(TITLEBAR).center().window_drag().child(text(tr("Settings")).font(HEADING).color(look.ink));
    let groups = col()
        .key("groups")
        .w_full()
        .padding(20.0)
        .pt(8.0)
        .gap(20.0)
        .children(appearance(&s.prefs, &look))
        .children(model(&s.prefs, &look))
        .children(general(s, &look));
    col().key("settings").w_full().fill(ground).child(title).child(groups)
}

fn appearance(prefs: &Prefs, look: &Look) -> Option<El> {
    const THEMES: [(ColorScheme, &str); 3] =
        [(ColorScheme::System, "System"), (ColorScheme::Light, "Light"), (ColorScheme::Dark, "Dark")];
    let theme = SegmentedControl::new(&THEMES.map(|theme| tr(theme.1)), THEMES.iter().position(|theme| theme.0 == prefs.theme))
        .key("theme")
        .label(tr("Theme"))
        .fit()
        .on_pick(|s: &mut State, i, _| s.prefer(|prefs| prefs.theme = THEMES[i].0))
        .build(&look.kit);
    section("appearance", "Appearance", vec![setting("Theme", theme, look)], look)
}

fn model(prefs: &Prefs, look: &Look) -> Option<El> {
    let choices = std::iter::once(None).chain(Shade::ALL.map(Some));
    let swatches = row()
        .key("shades")
        .role("radiogroup")
        .label(tr("Headphone Color"))
        .gap(8.0)
        .children(choices.map(|shade| swatch(shade, prefs.shade == shade, look)));
    let color = row()
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(10.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(tr("Color")).font(BODY).color(look.ink))
                .child(text(tr(prefs.shade.map_or("Same as Yours", Shade::name))).font(SMALL).color(look.soft())),
        )
        .child(swatches);
    let rows = vec![
        color,
        switch("Labels", prefs.labels, |s| s.prefer(|prefs| prefs.labels = !prefs.labels), look),
        switch("Sound Waves", prefs.waves, |s| s.prefer(|prefs| prefs.waves = !prefs.waves), look),
    ];
    section("model", "3D Model", rows, look)
}

/// A color to pick. None is the headset's own, drawn half and half.
fn swatch(shade: Option<Shade>, chosen: bool, look: &Look) -> El {
    const SIZE: f32 = 22.0;
    let name = tr(shade.map_or("Same as Yours", Shade::name));
    let dot = el().size(SIZE, SIZE).radius(SIZE / 2.0).clip_rounded(SIZE / 2.0).border(1.0, look.ink.alpha(0.28));
    let dot = match shade {
        Some(shade) => dot.fill(Color::srgb(shade.swatch())),
        None => dot
            .fill(Color::srgb(Shade::Silver.swatch()))
            .child(el().absolute(0.0, 0.0).size(SIZE / 2.0, SIZE).fill(Color::srgb(Shade::Black.swatch()))),
    };
    el().key(format!("shade-{name}"))
        .role("radio")
        .label(name)
        .checked(chosen)
        .focusable(true)
        .size(SIZE + 8.0, SIZE + 8.0)
        .center()
        .radius(SIZE / 2.0 + 4.0)
        .border(2.0, if chosen { look.accent } else { Color::TRANSPARENT })
        .cursor(Cursor::Pointer)
        .help(name)
        .on_press(move |s: &mut State| s.prefer(|prefs| prefs.shade = shade))
        .child(dot)
}

fn general(s: &State, look: &Look) -> Option<El> {
    let prefs = &s.prefs;
    let mut rows = vec![setting("Language", language(prefs, look), look)];
    if let Some(on) = s.login {
        rows.push(switch("Open at Login", on, State::toggle_login, look));
    }
    rows.push(switch("Show in Menu Bar", prefs.menu_bar, |s| s.prefer(|prefs| prefs.menu_bar = !prefs.menu_bar), look));
    if prefs.menu_bar {
        rows.push(switch("Battery Percentage", prefs.percentage, |s| s.prefer(|prefs| prefs.percentage = !prefs.percentage), look));
    }
    let again = push_button("welcome-again", "Show Again", look)
        // The name of the row isn't part of the button for a screen reader.
        .label(format!("{}, {}", tr("Welcome Tour"), tr("Show Again")))
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.welcome_again();
            // It would be in front of the tour.
            tx.close_window();
        });
    rows.push(setting("Welcome Tour", again, look));
    section("general", "General", rows, look)
}

/// Each language goes by its own name, for whoever ends up in one they can't read.
fn language(prefs: &Prefs, look: &Look) -> El {
    const CHOICES: [Option<Language>; 3] = [None, Some(Language::English), Some(Language::Portuguese)];
    let names = CHOICES.map(|choice| choice.map_or_else(|| tr("Automatic"), Language::name));
    SegmentedControl::new(&names, CHOICES.iter().position(|choice| *choice == prefs.language))
        .key("language")
        .label(tr("Language"))
        .fit()
        .on_pick(|s: &mut State, i, tx| {
            s.prefer(|prefs| prefs.language = CHOICES[i]);
            tx.set_title(tr("Settings"));
        })
        .build(&look.kit)
}

/// Opens Settings, or brings it forward.
pub fn open(s: &mut State, tx: &mut Tx) {
    match &s.settings {
        Some(window) => window.open(),
        None => s.settings = Some(tx.open_shared_window(window())),
    }
    s.check_login();
}

#[cfg(test)]
mod tests {
    use rune::{Env, KeyEvent, Mods, Runtime};

    use super::*;
    use crate::demo;
    use crate::welcome::{Progress, Step};

    #[test]
    fn the_welcome_can_be_seen_again_with_the_keyboard() {
        let mut state = State::default();
        demo::SCENES.iter().find(|(name, _)| *name == "hero").expect("a known scene").1(&mut state);
        state.prefer(|prefs| (prefs.shade, prefs.welcome) = (Some(Shade::Green), Progress::Done));
        let prefs = state.prefs;
        let mut window = Runtime::new(state, view, (WIDTH, 900.0), Env::default());
        window.frame(0.0);
        let press = |window: &mut Runtime<State>, key| {
            window.key(KeyEvent { key, mods: Mods::default() });
            window.frame(0.0);
        };
        let reached = (0..40).any(|_| {
            press(&mut window, Key::Tab);
            window.elements().iter().any(|element| element.path.ends_with("/welcome-again") && element.focused)
        });
        assert!(reached, "Tab gets to it");
        press(&mut window, Key::Text(" ".into()));
        let step = |window: &Runtime<State>| window.state.welcome.as_ref().map(|welcome| welcome.step);
        assert_eq!(step(&window), Some(Step::Hello));
        assert_eq!(window.state.prefs, prefs, "nothing is forgotten, nor welcomed again at the next launch");
        assert!(window.state.headset().is_some());
        // With the tour already on, it stays where it is.
        window.state.welcome_from(Step::Explore);
        press(&mut window, Key::Text(" ".into()));
        assert_eq!(step(&window), Some(Step::Explore));
    }
}
