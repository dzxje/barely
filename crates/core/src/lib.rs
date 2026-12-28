//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod bubble;
pub mod calc;
pub mod claude;
pub mod codes;
pub mod config;
pub mod date;
pub mod edit;
pub mod feeds;
pub mod git;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod looks;
pub mod lunar;
pub mod night;
pub mod notion;
pub mod quickadd;
mod quickadd_vi;
pub mod quota;
pub mod release;
pub mod remind;
pub mod removal;
pub mod search;
pub mod shortcuts;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Barely";
/// What this program was called up to 0.6.0-vi.6, and what the original is still called. Copies from then look for some things under it.
pub const WAS: &str = "Smooth";
