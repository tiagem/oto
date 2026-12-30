//! The interface's language: the Mac's if Oto speaks it, or English, unless one is picked in
//! Settings.
//!
//! The code says everything in English. [`tr`] turns it into the current language where it's shown.

use std::cell::Cell;

use crate::portuguese;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    /// European Portuguese, for every Portuguese speaker.
    Portuguese,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::Portuguese];

    /// Its name for itself, which is how someone who reads it finds it.
    pub const fn name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Portuguese => "Português",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Portuguese => "pt-PT",
        }
    }

    /// The first of `preferred`, as BCP 47 tags, that Oto speaks, wherever it's spoken. English if
    /// it speaks none.
    fn best<S: AsRef<str>>(preferred: &[S]) -> Language {
        let speaks = |tag: &str| match tag.split(['-', '_']).next()?.to_ascii_lowercase().as_str() {
            "en" => Some(Language::English),
            "pt" => Some(Language::Portuguese),
            _ => None,
        };
        preferred.iter().find_map(|tag| speaks(tag.as_ref())).unwrap_or_default()
    }
}

thread_local! {
    /// The interface lives on the main thread, and each test on its own.
    static CURRENT: Cell<Language> = const { Cell::new(Language::English) };
}

/// Switches to the language picked, or to the Mac's. True when that's a change, which menus have to
/// be told about.
pub fn adopt(picked: Option<Language>) -> bool {
    let next = picked.unwrap_or_else(|| Language::best(&rune::system_languages()));
    if CURRENT.replace(next) == next {
        return false;
    }
    rune::set_labels(move |label| match next {
        Language::English => None,
        Language::Portuguese => portuguese::label(label),
    });
    true
}

pub fn current() -> Language {
    CURRENT.get()
}

/// `english` in the current language.
pub fn tr(english: &str) -> &str {
    match current() {
        Language::English => english,
        Language::Portuguese => portuguese::text(english).unwrap_or_else(|| untranslated(english)),
    }
}

/// `english` in the current language, with `value` where it says `{}`.
pub fn fill(english: &str, value: impl std::fmt::Display) -> String {
    tr(english).replacen("{}", &value.to_string(), 1)
}

/// Shows the English to people, and fails the tests.
pub fn untranslated(english: &str) -> &str {
    #[cfg(test)]
    panic!("no {} for {english:?}", current().name());
    #[cfg(not(test))]
    english
}

#[cfg(test)]
mod tests {
    use rune::{Env, Runtime};

    use super::*;
    use crate::app::{State, mode_name};
    use crate::protocol::{self as sony, NoiseMode, Optimizer};
    use crate::shade::Shade;
    use crate::{demo, menus, settings, tray, ui};

    #[test]
    fn it_follows_the_mac_and_falls_back_to_english() {
        let best = |tags: &[&str]| Language::best(tags);
        for tags in [["pt-PT", "en-US"], ["pt-BR", "en-US"], ["pt", "en"], ["fr-FR", "pt-BR"]] {
            assert_eq!(best(&tags), Language::Portuguese, "{tags:?}");
        }
        for tags in [["en-US", "pt-PT"], ["en-GB", "fr"], ["fr-FR", "de"]] {
            assert_eq!(best(&tags), Language::English, "{tags:?}");
        }
        assert_eq!(best(&[]), Language::English);
    }

    #[test]
    fn a_value_goes_in_its_place() {
        assert_eq!(fill("Connect {}", "WH-1000XM3"), "Connect WH-1000XM3");
        CURRENT.set(Language::Portuguese);
        assert_eq!(fill("Connect {}", "WH-1000XM3"), "Ligar WH-1000XM3");
    }

    /// Goes over everything the app can show. `untranslated` panics at what was forgotten.
    #[test]
    fn everything_has_a_portuguese_translation() {
        CURRENT.set(Language::Portuguese);
        for (_, set) in demo::SCENES {
            for view in [ui::view, settings::view] {
                let mut state = State::default();
                set(&mut state);
                Runtime::new(state, view, ui::WINDOW, Env::default()).frame(0.0);
            }
        }
        for state in [Optimizer::Idle, Optimizer::MeasuringFit, Optimizer::MeasuringPressure, Optimizer::Finishing] {
            tr(ui::optimizer_label(state));
        }
        let choices: [&[(u8, &str)]; 8] = [
            &sony::PRESETS,
            &sony::SURROUND,
            &sony::SOUND_POSITION,
            &sony::POWER_OFF_TIMERS,
            &sony::POWER_OFF_WORN,
            &sony::BUTTON_ACTION,
            &sony::BUTTON_CYCLE,
            &sony::PRIORITY,
        ];
        for (_, name) in choices.into_iter().flatten() {
            tr(name);
        }
        for id in 0..=u8::MAX {
            tr(sony::preset_name(id));
        }
        for name in Shade::ALL.map(Shade::name).into_iter().chain(Language::ALL.map(Language::name)) {
            tr(name);
        }
        for mode in [NoiseMode::Canceling, NoiseMode::Wind, NoiseMode::Ambient, NoiseMode::Off] {
            tr(mode_name(mode));
        }
        menus::items();
        tray::menu(&[]);
        for text in [
            "Looking for your headphones…",
            "That's all there is to it",
            "Every label on the model works the same way: press it, or press the part it points at.",
        ] {
            tr(text);
        }
        // Only shown for a moment, or in a menu that opens.
        for text in ["Other", "Pause", "Play", "Next Track", "Previous Track", "Touch Panel Off", "Touch Panel On"] {
            tr(text);
        }
        for text in ["Volume {}", "{}% Charged", "Turn Off {}", "Case {}%", "Connecting to {}…", "Try {} Again"] {
            assert!(tr(text).contains("{}"), "{text}");
        }
        for text in
            ["{} didn't answer. Are they on?", "Disconnect from This Mac", "Connecting…", "Looking…", "L", "R", "Help", "done"]
        {
            tr(text);
        }
    }
}
