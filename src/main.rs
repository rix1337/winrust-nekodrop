//! NekoDrop Bar: the devices NekoDrop finds, in a panel at the WinRust bar or the Windows taskbar.
#![windows_subsystem = "windows"]
#![cfg_attr(not(windows), allow(dead_code))]

mod icon;
mod layout;
mod proto;
mod text;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod client;
#[cfg(windows)]
mod look;
#[cfg(windows)]
mod paint;
#[cfg(windows)]
mod setup;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("NekoDrop Bar runs on Windows.");
}
