//! Sony's headphone control protocol, in both its dialects. Nothing here touches Bluetooth.

mod command;
mod frame;
mod headset;
mod session;

pub use command::Command;
pub use headset::*;
pub use session::Session;
