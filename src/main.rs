//! Oto: a native Mac app for Sony headphones, with a live 3D model of them.

mod app;
mod bluetooth;
mod demo;
mod model;
mod protocol;
mod render;
mod scene;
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
        .keep_running();
    for item in menus() {
        app = app.menu_item(item);
    }
    let handle = app.handle();
    let mut started = false;
    app.on_ready(move |_| {
        // Once per launch, not per window; and never for a snapshot.
        if std::mem::replace(&mut started, true) || rune::is_headless() {
            return;
        }
        let menu_bar = tray::MenuBar::new(handle.clone());
        // A scene stands in for the headset (`--scene hero`).
        let demo = std::env::args().any(|arg| arg == "--scene");
        let app = handle.clone();
        let link = (!demo).then(|| bluetooth::start(move |event| app.update(move |s, _| s.hear(event))));
        START.with(|start| *start.borrow_mut() = Some((link, menu_bar)));
        handle.update(|s, _| {
            if let Some((link, menu_bar)) = START.with(|start| start.borrow_mut().take()) {
                s.attach(link, menu_bar);
            }
        });
    })
    .run();
}

thread_local! {
    /// The link and the menu bar item on their way to the state. The item can't leave the main
    /// thread, which updates run on but don't promise to.
    static START: std::cell::RefCell<Option<(Option<bluetooth::Link>, Option<tray::MenuBar>)>> = const { std::cell::RefCell::new(None) };
}

fn menus() -> Vec<MenuItem<State>> {
    let item = |menu: &str, title: &str, keys: &str, action: fn(&mut State)| {
        let item = MenuItem::with_action(title, move |s: &mut State, _| action(s)).menu(menu);
        match keys.parse() {
            Ok(shortcut) => item.key_equivalent(shortcut),
            Err(_) => item,
        }
    };
    vec![
        item("Noise", "Noise Canceling", "cmd+1", |s| s.set_mode(NoiseMode::Canceling)),
        item("Noise", "Wind Reduction", "cmd+2", |s| s.set_mode(NoiseMode::Wind)),
        item("Noise", "Ambient Sound", "cmd+3", |s| s.set_mode(NoiseMode::Ambient)),
        item("Noise", "Noise Control Off", "cmd+4", |s| s.set_mode(NoiseMode::Off)),
        item("Model", "Front", "cmd+0", |s| s.scene.set_open(None)),
        item("Model", "Fold or Unfold", "cmd+f", |s| s.act(Action::Flat)),
        item("Model", "Open or Close Left Cushion", "cmd+l", |s| s.act(Action::Cushion(Side::Left))),
        item("Model", "Open or Close Right Cushion", "cmd+r", |s| s.act(Action::Cushion(Side::Right))),
        item("Model", "Black or Silver", "cmd+shift+c", |s| s.scene.finish.target = 1.0 - s.scene.finish.target),
    ]
}
