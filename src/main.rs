//! Oto: a native Mac app for Sony headphones, with a live 3D model of them.

mod app;
mod bluetooth;
mod demo;
mod help;
mod model;
mod prefs;
mod protocol;
mod render;
mod scene;
mod scripting;
mod settings;
mod shade;
mod symbols;
mod tray;
mod ui;

use app::{Action, State};
use model::Side;
use protocol::NoiseMode;
use rune::{App, AppSpec, MenuItem, Titlebar};

fn main() {
    let spec = AppSpec {
        min_size: Some((900.0, 620.0)),
        families: ("system-ui", "ui-monospace"),
        poll: Some(|s: &mut State, now, tx| s.tick(now, tx)),
        scenes: demo::SCENES,
        ..AppSpec::new("Oto", ui::WINDOW, State::default, ui::view)
    };
    let mut app = App::new(spec)
        .compositor(render::Stage::default())
        .transparent(true)
        .titlebar(Titlebar::new(ui::TITLEBAR))
        // The menu bar item stays when the window closes.
        .keep_running()
        // With only the menu bar item left there's nothing to draw.
        .release_gpu_when_closed();
    for item in menus() {
        app = app.menu_item(item);
    }
    let handle = app.handle();
    // A scene stands in for the headset (`--scene hero`), and a snapshot needs none.
    let live = !rune::is_headless() && !std::env::args().any(|arg| arg == "--scene");
    // Doesn't wait for the window, which takes longer to come up than the headset to answer.
    let mut link = live.then(|| {
        let app = handle.clone();
        bluetooth::start(move |event| app.update(move |s, _| s.hear(event)))
    });
    if !rune::is_headless() {
        // Before the window opens, so it doesn't open in the wrong colors.
        handle.set_color_scheme(prefs::Prefs::load().theme);
    }
    scripting::start(handle.clone());
    let mut started = false;
    app.on_ready(move |_| {
        // Once per launch, not per window; and never for a snapshot.
        if std::mem::replace(&mut started, true) || rune::is_headless() {
            return;
        }
        let (app, link) = (handle.clone(), link.take());
        handle.update(move |s, _| s.attach(app, link));
    })
    .run();
}

fn menus() -> Vec<MenuItem<State>> {
    let item = |menu: &str, title: &str, keys: &str, action: fn(&mut State)| {
        let item = MenuItem::with_action(title, move |s: &mut State, _| action(s)).menu(menu);
        match keys.parse() {
            Ok(shortcut) => item.key_equivalent(shortcut),
            Err(_) => item,
        }
    };
    let settings = MenuItem::with_action("Settings…", settings::open);
    vec![
        match "cmd+,".parse() {
            Ok(shortcut) => settings.key_equivalent(shortcut),
            Err(_) => settings,
        },
        item("Noise", "Noise Canceling", "cmd+1", |s| s.set_mode(NoiseMode::Canceling)),
        item("Noise", "Wind Reduction", "cmd+2", |s| s.set_mode(NoiseMode::Wind)),
        item("Noise", "Ambient Sound", "cmd+3", |s| s.set_mode(NoiseMode::Ambient)),
        item("Noise", "Noise Control Off", "cmd+4", |s| s.set_mode(NoiseMode::Off)),
        item("Model", "Front", "cmd+0", |s| s.scene.set_open(None)),
        item("Model", "Fold or Unfold", "cmd+f", |s| s.act(Action::Flat)),
        item("Model", "Open or Close Left Cushion", "cmd+l", |s| s.act(Action::Cushion(Side::Left))),
        item("Model", "Open or Close Right Cushion", "cmd+r", |s| s.act(Action::Cushion(Side::Right))),
        item("Model", "Next Color", "cmd+shift+c", State::next_shade),
    ]
}
