//! What each setting does, in a sentence or two, for the names that don't say it themselves.

use crate::language::{self, Language};
use crate::portuguese;

/// The help for the setting whose English name is `name`, if it needs any.
pub fn about(name: &str) -> Option<&'static str> {
    let english = english(name)?;
    Some(match language::current() {
        Language::English => english,
        Language::Portuguese => portuguese::about(name).unwrap_or_else(|| language::untranslated(english)),
    })
}

fn english(name: &str) -> Option<&'static str> {
    Some(match name {
        // Noise control.
        "Noise Canceling" => "Blocks as much outside sound as possible.",
        "Wind Reduction" => "Noise canceling with fewer microphones, so wind doesn't rumble in them.",
        "Ambient Sound" => "Lets in what's around you through the microphones.",
        "Noise Control Off" => "Neither blocks sound nor lets it in. Uses the least battery.",
        "Focus on Voice" => "Lets voices through and holds back other noise.",
        // Equalizer.
        "Preset" => "Ready-made equalizer settings. Moving a slider switches to Manual, unless a custom preset is on.",
        "Surround" => {
            "Adds the echo of a venue, so music sounds as if it were played there. The headphones do it themselves, and \
             these are the venues they have."
        }
        "Sound Position" => "Makes the sound come from one direction, as if the speakers were there. Off is normal stereo.",
        // Quality.
        "DSEE HX" => {
            "Rebuilds the high notes that music loses when it's compressed, as in streaming and MP3. It rests over \
             LDAC, and while surround or the equalizer is on."
        }
        "DSEE Extreme" => "Rebuilds the high notes that music loses when it's compressed, as in streaming and MP3.",
        "Prioritize" => {
            "Sound Quality uses the best connection both sides have. Stable Connection sends less data, for fewer dropouts \
             in busy places."
        }
        // Controls.
        "Speak-to-Chat" => "Pauses the music and lets sound in when you start talking.",
        "Touch Panel" => "The swipes and taps on the right cup that change volume and tracks, play and pause.",
        "NC/AMBIENT Button" => "What the button on the left cup does when you press it.",
        // System.
        "NC Optimizer" => {
            "Tunes noise canceling to your head and the air pressure. Put the headphones on first; you'll hear a few test \
             sounds. Worth repeating with glasses, a new hairstyle or on a plane."
        }
        "Voice Guidance" => "The voice that says things like “Bluetooth connected”.",
        "Turn Off" => "When the headphones switch themselves off to save battery.",
        "Firmware" => "The software inside the headphones. Updates come from Sony's app for phones, not from Oto.",
        // Settings.
        "Labels" => "The names and shortcuts that point at parts of the model.",
        "Sound Waves" => "The waves that reach the cups when noise control changes.",
        "Show in Menu Bar" => "The battery and noise control, without opening the window.",
        _ => return None,
    })
}
