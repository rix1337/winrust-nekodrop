//! The colours and fonts: the WinRust bar's own where there is one, else Windows' light or dark.
use crate::win::user_dword;
use windows_sys::{Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::FindWindowW}, w};
use winrust_common::style;

/// COLORREFs.
#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    pub bg: u32,
    pub line: u32,
    pub hover: u32,
    pub text: u32,
    pub dim: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub card: u32,
    pub square: bool,
    pub face: &'static str,
}

const fn rgb(v: u32) -> u32 { (v & 255) << 16 | (v & 0xFF00) | v >> 16 }

/// The WinRust bar is there.
pub fn winrust() -> bool {
    unsafe { !FindWindowW(w!("topbar"), std::ptr::null()).is_null() }
}

fn windows_light(name: &str) -> bool {
    user_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", name) == Some(1)
}

pub fn is_light(c: u32) -> bool {
    (c & 255) * 299 + (c >> 8 & 255) * 587 + (c >> 16 & 255) * 114 > 128_000
}

pub fn now() -> Look {
    if style::high_contrast() {
        let c = |i| unsafe { GetSysColor(i) };
        let (bg, text) = (c(COLOR_WINDOW), c(COLOR_WINDOWTEXT));
        return Look { bg, line: text, hover: bg, text, dim: text, accent: c(COLOR_HIGHLIGHT), on_accent: c(COLOR_HIGHLIGHTTEXT), card: bg, square: false, face: "Segoe UI" };
    }
    if winrust() {
        let p = style::pal();
        return Look { bg: p.bg, line: p.line, hover: p.hover, text: p.text, dim: p.dim, accent: p.accent, on_accent: style::on_accent(), card: style::card(), square: style::style().square(), face: style::ui_face() };
    }
    let [bg, line, hover, text, dim, accent, on_accent, card] = if windows_light("AppsUseLightTheme") {
        [0xF3F3F3, 0xD6D6D6, 0xE9E9E9, 0x1B1B1B, 0x5F5F5F, 0x0067C0, 0xFFFFFF, 0xFFFFFF]
    } else {
        [0x202020, 0x3A3A3A, 0x343434, 0xFFFFFF, 0xB4B4B4, 0x4CC2FF, 0x000000, 0x2B2B2B]
    }.map(rgb);
    Look { bg, line, hover, text, dim, accent, on_accent, card, square: false, face: "Segoe UI" }
}

/// The tray icon's colour (0xRRGGBB).
pub fn ink() -> u32 {
    if winrust() { rgb(style::icon_ink()) } else if windows_light("SystemUsesLightTheme") { 0x1F1F1F } else { 0xFFFFFF }
}
