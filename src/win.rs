//! Small Win32 helpers: wide strings, registry values, message boxes, the settings file.
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    System::Registry::*,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn from_wide(w: &[u16]) -> String {
    String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())])
}

fn reg_text(root: HKEY, key: &str, name: &str, view: u32) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    let r = unsafe { RegGetValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ | view, null_mut(), b.as_mut_ptr().cast(), &mut n) };
    (r == 0).then(|| from_wide(&b))
}

pub fn user_text(key: &str, name: &str) -> Option<String> { reg_text(HKEY_CURRENT_USER, key, name, 0) }

/// A 32-bit setup writes to the other half of the registry.
pub fn machine_text(key: &str, name: &str) -> Option<String> {
    [RRF_SUBKEY_WOW6464KEY, RRF_SUBKEY_WOW6432KEY].into_iter().find_map(|v| reg_text(HKEY_LOCAL_MACHINE, key, name, v))
}

pub fn user_dword(key: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut v).cast(), &mut n) };
    (r == 0).then_some(v)
}

pub fn set_user_text(key: &str, name: &str, value: &str) {
    let v = wide(value);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32) };
}

pub fn delete_user_value(key: &str, name: &str) {
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr()) };
}

pub fn say(owner: HWND, text: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(owner, wide(text).as_ptr(), wide("NekoDrop Bar").as_ptr(), flags | MB_SETFOREGROUND) }
}

/// Opens a program or address the way a double click would.
pub fn open(target: &str) -> bool {
    let r = unsafe { ShellExecuteW(null_mut(), null(), wide(target).as_ptr(), null(), null(), SW_SHOWNORMAL) };
    r as isize > 32
}

/// The top-level windows of a program, also hidden ones.
pub fn windows_of(exe: &str) -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 {
        let (pids, found) = unsafe { &mut *(l as *mut (Vec<u32>, Vec<HWND>)) };
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, &mut pid) };
        if pids.contains(&pid) { found.push(h); }
        1
    }
    let mut all = (winrust_common::proc::pids(exe), vec![]);
    if !all.0.is_empty() { unsafe { EnumWindows(Some(each), &raw mut all as LPARAM) }; }
    all.1
}
