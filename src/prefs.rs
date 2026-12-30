//! What the person chose in Settings, kept in the Mac's own defaults.

use objc2_foundation::{NSString, NSUserDefaults};
use rune::ColorScheme;

use crate::language::Language;
use crate::shade::Shade;
use crate::welcome::Progress;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefs {
    pub theme: ColorScheme,
    /// None follows the Mac.
    pub language: Option<Language>,
    /// None follows the headset.
    pub shade: Option<Shade>,
    /// The labels that point at parts of the model.
    pub labels: bool,
    /// The sound waves around the cups.
    pub waves: bool,
    pub menu_bar: bool,
    /// The battery level, next to the menu bar icon.
    pub percentage: bool,
    pub welcome: Progress,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs {
            theme: ColorScheme::System,
            language: None,
            shade: None,
            labels: true,
            waves: true,
            menu_bar: true,
            percentage: true,
            welcome: Progress::New,
        }
    }
}

const THEMES: [(ColorScheme, &str); 3] =
    [(ColorScheme::System, "system"), (ColorScheme::Light, "light"), (ColorScheme::Dark, "dark")];

impl Prefs {
    pub fn load() -> Prefs {
        let defaults = NSUserDefaults::standardUserDefaults();
        Prefs::read(|key| defaults.stringForKey(&NSString::from_str(key)).map(|value| value.to_string()))
    }

    /// Whether to draw dark, given what the Mac is set to.
    pub fn dark(&self, system: bool) -> bool {
        match self.theme {
            ColorScheme::Light => false,
            ColorScheme::Dark => true,
            ColorScheme::System => system,
        }
    }

    pub fn save(&self) {
        let defaults = NSUserDefaults::standardUserDefaults();
        for (key, value) in self.entries() {
            // SAFETY: a string is a property list type, which is all defaults ask for.
            unsafe { defaults.setObject_forKey(Some(&NSString::from_str(value)), &NSString::from_str(key)) };
        }
    }

    /// Anything missing or unknown keeps its default.
    fn read(value: impl Fn(&str) -> Option<String>) -> Prefs {
        let start = Prefs::default();
        let on = |key: &str, default: bool| value(key).map_or(default, |value| value == "on");
        Prefs {
            theme: value("theme")
                .and_then(|id| THEMES.iter().find(|theme| theme.1 == id).map(|theme| theme.0))
                .unwrap_or(start.theme),
            language: value("language").and_then(|tag| Language::ALL.into_iter().find(|language| language.tag() == tag)),
            shade: value("color").and_then(|name| Shade::ALL.into_iter().find(|shade| shade.name() == name)),
            labels: on("labels", start.labels),
            waves: on("waves", start.waves),
            menu_bar: on("menuBar", start.menu_bar),
            percentage: on("percentage", start.percentage),
            welcome: match value("welcome") {
                Some(id) => Progress::ALL.iter().find(|progress| progress.1 == id).map_or(start.welcome, |progress| progress.0),
                // Something was changed in Settings before there was a welcome.
                None if value("theme").is_some() => Progress::Done,
                None => start.welcome,
            },
        }
    }

    fn entries(&self) -> [(&'static str, &'static str); 8] {
        let on = |value: bool| if value { "on" } else { "off" };
        [
            ("theme", THEMES.iter().find(|theme| theme.0 == self.theme).map_or("system", |theme| theme.1)),
            ("language", self.language.map_or("automatic", Language::tag)),
            ("color", self.shade.map_or("automatic", Shade::name)),
            ("labels", on(self.labels)),
            ("waves", on(self.waves)),
            ("menuBar", on(self.menu_bar)),
            ("percentage", on(self.percentage)),
            ("welcome", Progress::ALL.iter().find(|progress| progress.0 == self.welcome).map_or("new", |progress| progress.1)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_comes_back() {
        let mut all: Vec<Prefs> = Shade::ALL.map(|shade| Prefs { shade: Some(shade), ..Prefs::default() }).into();
        all.extend(THEMES.map(|(theme, _)| Prefs { theme, labels: false, waves: false, ..Prefs::default() }));
        all.extend(Language::ALL.map(|language| Prefs { language: Some(language), ..Prefs::default() }));
        all.extend(Progress::ALL.map(|(welcome, _)| Prefs { welcome, ..Prefs::default() }));
        all.push(Prefs { menu_bar: false, percentage: false, ..Prefs::default() });
        for prefs in all {
            let saved = prefs.entries();
            let back = Prefs::read(|key| saved.iter().find(|entry| entry.0 == key).map(|entry| entry.1.to_owned()));
            assert_eq!(back, prefs);
        }
    }

    #[test]
    fn a_picked_theme_wins_over_the_macs() {
        let dark = |theme, system| Prefs { theme, ..Prefs::default() }.dark(system);
        assert!(dark(ColorScheme::Dark, false) && !dark(ColorScheme::Light, true));
        assert!(dark(ColorScheme::System, true) && !dark(ColorScheme::System, false));
    }

    #[test]
    fn those_who_already_use_oto_are_not_welcomed() {
        let before = Prefs::read(|key| (key == "theme").then(|| "dark".to_owned()));
        assert_eq!(before.welcome, Progress::Done);
    }

    #[test]
    fn a_first_launch_or_nonsense_gives_the_defaults() {
        assert_eq!(Prefs::read(|_| None), Prefs::default());
        let odd = Prefs::read(|key| ["theme", "language", "color", "welcome"].contains(&key).then(|| "plaid".to_owned()));
        assert_eq!(odd, Prefs::default());
    }
}
