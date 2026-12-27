//! The night light of Windows. It has no public interface, so this changes what Windows has written down about it, in the
//! place where its own settings page does, and Windows follows. `smooth_core::night` knows the form.
use crate::util::{now, reg_bytes, reg_set_bytes};
use smooth_core::night;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Night {
    pub on: bool,
    /// Kelvin.
    pub warmth: u16,
}

const STATE: &str = "bluelightreductionstate";
const SETTINGS: &str = "settings";
fn key(what: &str) -> String {
    let name = format!("windows.data.bluelightreduction.{what}");
    format!(r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default${name}\{name}")
}
fn kept(what: &str) -> Option<Vec<u8>> {
    reg_bytes(HKEY_CURRENT_USER, &key(what), "Data")
}

/// How it is now. `None` where Windows keeps it in a way we do not know; then it must not be touched.
pub fn read() -> Option<Night> {
    let on = night::is_on(&kept(STATE)?)?;
    // Nobody has ever changed the warmth: Windows writes this down later than the rest.
    let warmth = kept(SETTINGS).and_then(|s| night::warmth(&s)).unwrap_or(night::USUAL);
    Some(Night { on, warmth })
}
/// Whether that has been written down.
pub fn switch(on: bool) -> bool {
    kept(STATE).and_then(|s| night::switched(&s, on, now())).is_some_and(|b| reg_set_bytes(HKEY_CURRENT_USER, &key(STATE), "Data", &b).is_ok())
}
/// `moving`: somebody is still choosing. Windows shows that at once, but it has to be told when it is over.
pub fn warm(kelvin: u16, moving: bool) -> bool {
    kept(SETTINGS).and_then(|s| night::warmed(&s, kelvin, moving, now())).is_some_and(|b| reg_set_bytes(HKEY_CURRENT_USER, &key(SETTINGS), "Data", &b).is_ok())
}
