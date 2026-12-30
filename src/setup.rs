//! Settings, starting with Windows, and the commands in WinRust's search card. All of it per user.
use crate::{text::Lang, win::*};
use std::path::{Path, PathBuf};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "NekoDrop Bar";

#[derive(Clone, Default)]
pub struct Config {
    pub auto: bool,     // alert when somebody wants to send something, and when it has arrived
    pub sound: bool,    // with a sound
    pub single: bool,   // on the WinRust bar, hide NekoDrop's own icon while this one is there
    pub folder: String, // NekoDrop's, when it is not where its setup puts it
}

fn appdata() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default()
}

fn settings_file() -> PathBuf {
    appdata().join(r"NekoDrop Bar\nekodrop-bar.ini")
}

/// `None`: the first start.
pub fn load() -> Option<Config> {
    let t = std::fs::read_to_string(settings_file()).ok()?;
    let get = |k: &str| t.lines().find_map(|l| l.trim_start_matches('\u{feff}').split_once('=').filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()));
    Some(Config { auto: get("Alert") != Some("0"), sound: get("Sound") != Some("0"), single: get("OneIcon") != Some("0"), folder: get("NekoDropFolder").unwrap_or_default().into() })
}

pub fn save(c: &Config) {
    let f = settings_file();
    _ = f.parent().map(std::fs::create_dir_all);
    _ = std::fs::write(f, format!("; NekoDropFolder: only when NekoDrop is not where its setup puts it\nAlert={}\nSound={}\nOneIcon={}\nNekoDropFolder={}\n", c.auto as u8, c.sound as u8, c.single as u8, c.folder));
}

/// The Windows language, or the one picked in WinRust.
pub fn language() -> Lang {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    let winrust = std::env::var_os("ProgramData").and_then(|p| std::fs::read_to_string(Path::new(&p).join(r"WinRust\lang.txt")).ok()).filter(|s| !s.trim().is_empty());
    Lang::from_code(&winrust.unwrap_or_else(|| {
        let mut b = [0u16; 85];
        unsafe { GetUserDefaultLocaleName(b.as_mut_ptr(), b.len() as i32) };
        from_wide(&b)
    }))
}

fn quoted() -> String {
    format!("\"{}\"", std::env::current_exe().unwrap_or_default().display())
}

pub fn starts_with_windows() -> bool { user_text(RUN, NAME).is_some() }

pub fn set_start_with_windows(on: bool) {
    if on { set_user_text(RUN, NAME, &quoted()); } else { delete_user_value(RUN, NAME); }
}

fn commands_file() -> PathBuf { appdata().join(r"WinRust\mods\nekodrop-bar.txt") }

pub fn has_winrust() -> bool { appdata().join("WinRust").is_dir() }

pub fn has_commands() -> bool { commands_file().is_file() }

/// A WinRust command mod: rows in the search card that call this program.
pub fn set_commands(on: bool) {
    let file = commands_file();
    if !on {
        _ = std::fs::remove_file(file);
        return;
    }
    let q = quoted();
    _ = file.parent().map(std::fs::create_dir_all);
    _ = std::fs::write(file, format!(
        "# name: NekoDrop Bar\n# author: rix1337\n# github: https://github.com/rix1337/winrust-nekodrop\n# description: nearby devices, sending and receiving with NekoDrop\n\
         command AirDrop: nearby devices = {q} --show\ncommand AirDrop: close = {q} --quit\n"
    ));
}

const OURS: &str = "nekodrop.exe # hidden by NekoDrop Bar";

/// The list of icons the WinRust bar leaves out. Only our own line in it is ever touched. Tells whether that changed it.
pub fn hide_nekodrops_icon(on: bool) -> bool {
    let file = appdata().join("topbar-hide-tray-icons.txt");
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    let new = hidden_list(&old, on);
    if new == old { return false; }
    if new.is_empty() { std::fs::remove_file(file).is_ok() } else { std::fs::write(file, new).is_ok() }
}

fn hidden_list(old: &str, on: bool) -> String {
    let has = old.lines().any(|l| l.trim() == OURS);
    if has == on { return old.into(); }
    if on { return format!("{old}{}{OURS}\n", if old.is_empty() || old.ends_with('\n') { "" } else { "\n" }); }
    old.lines().filter(|l| l.trim() != OURS).map(|l| format!("{l}\n")).collect()
}

/// The program may have been moved since: what was switched on points to where it is now.
pub fn refresh() {
    if starts_with_windows() { set_start_with_windows(true); }
    if has_commands() { set_commands(true); }
}

/// Started by an administrator's installer or console, a program gets their rights: NekoDrop, which
/// answers only programs of the same sign-in, would not talk to it, and Explorer drops no files on it.
/// So this starts itself again with the user's normal rights. `true`: it did, and this copy has to end. With UAC off
/// there are no others, and it stays as it is.
pub fn started_again_as_user(args: &[String]) -> bool {
    use winrust_common::{launch, proc};
    const AGAIN: &str = "--as-user"; // never more than once
    if args.iter().any(|a| a == AGAIN) || !proc::elevated() || !launch::has_session_user_token() {
        return false;
    }
    let args: Vec<&str> = args.iter().map(String::as_str).chain([AGAIN]).collect();
    std::env::current_exe().is_ok_and(|exe| launch::session_user_args(&exe, &args))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_hidden_icons_keeps_what_the_user_put_there() {
        let mine = "steam.exe\n# a note";
        let with = hidden_list(mine, true);
        assert_eq!(with, format!("steam.exe\n# a note\n{OURS}\n"));
        assert_eq!(hidden_list(&with, true), with);
        assert_eq!(hidden_list(&with, false), "steam.exe\n# a note\n");
        assert_eq!(hidden_list(&hidden_list("", true), false), "");
        assert_eq!(hidden_list("nekodrop.exe\n", false), "nekodrop.exe\n"); // the user's own line
    }
}
