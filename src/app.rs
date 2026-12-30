//! The panel's window, which is also the one behind the tray icon.
use crate::{client::{self, Ask, Client}, icon, layout::{Hit, Layout, More, WIDTH, layout}, look, paint::{self, Scene}, proto::{self, Arrived, Device, Do, Refused, View}, setup::{self, Config}, text::{Lang, text}, win::*};
use std::{cell::RefCell, path::Path, ptr::{null, null_mut}, sync::mpsc::{Sender, channel}, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC},
    System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{Controls::{Dialogs::*, WM_MOUSELEAVE}, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
use winrust_common::style;

const CLASS: &str = "NekoDropBar";
const ID: u32 = 1;
const WM_TRAY: u32 = WM_APP + 1;
const WM_VIEW: u32 = WM_APP + 2; // from the talking thread, lparam: Box<View>
const WM_DONE: u32 = WM_APP + 3; // from the talking thread, lparam: Box<Result<(), Option<String>>>
const WM_NEWS: u32 = WM_APP + 4; // from the talking thread, lparam: Box<Arrived>
const NIN_SELECT: u32 = WM_USER;
const NIN_KEYSELECT: u32 = WM_USER + 1;
const NOTE: usize = 1; // the timer that takes a note away
const NOTE_TIME: u32 = 5000;
const LEAVE: usize = 2; // the timer that closes an alert, or takes away what arrived
const ARRIVED_TIME: u32 = 8000;
const GONE_TIME: u32 = 2500; // after a request: whether it arrived is known a moment later
const SETTLE: Duration = Duration::from_millis(700);
// what a second copy of the program passes on, in WM_COPYDATA
const SHOW: usize = 1;
const QUIT: usize = 2;
const FILES: usize = 3;
const RELEASES: &str = "https://github.com/zheznanohana/nekodrop/releases/latest";

struct App {
    config: Config,
    lang: Lang,
    view: View,
    asks: Sender<Ask>,
    known: Vec<String>, // requests that opened the panel already
    moved: Option<Instant>, // when a request last pushed the rows down
    staged: Vec<String>,
    arrived: Option<Arrived>,
    alert: bool, // opened by itself, and shows only what comes in
    note: Option<(String, Instant)>,
    hot: Option<Hit>,
    key: Option<Hit>,
    scroll: i32,
    anchor: Option<POINT>, // where the tray icon was clicked
    icon: HICON,
    shown: Option<(u32, bool, i32)>, // colour, dot, size of `icon`
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// `None` as well when the app is in use further up the stack: Windows delivers messages from others while a call waits.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

fn say_key(key: &str, arg: &str) -> String {
    with(|a| text(a.lang, key, arg)).unwrap_or_default()
}

impl App {
    fn layout(&self) -> Layout { layout(&self.view, More { staged: !self.staged.is_empty(), arrived: self.arrived.is_some(), alert: self.alert, scroll: self.scroll }) }

    fn device(&self, i: usize) -> Option<&Device> {
        if let View::Devices(d) = &self.view { d.get(i) } else { None }
    }

    fn asking(&self) -> impl Iterator<Item = &Device> {
        let none: &[Device] = &[];
        (if let View::Devices(d) = &self.view { d.as_slice() } else { none }).iter().filter(|d| d.ask.as_ref().is_some_and(|a| !a.receiving))
    }

    /// Somebody wants to send something, or is sending it.
    fn incoming(&self) -> bool {
        matches!(&self.view, View::Devices(d) if d.iter().any(|d| d.ask.is_some()))
    }

    fn tip(&self) -> String {
        if let Some(d) = self.asking().next() { return text(self.lang, "TipAsk", &d.name); }
        match &self.view {
            View::Devices(d) => text(self.lang, "Tip", &d.len().to_string()),
            View::Missing => text(self.lang, "Missing", ""),
            View::NoBridge => text(self.lang, "NoBridge", ""),
            View::Closed => text(self.lang, "Closed", ""),
            View::Off => text(self.lang, "Off", ""),
            View::ReadOnly => text(self.lang, "ReadOnly", ""),
            View::Looking | View::Failed(_) => "AirDrop".into(),
        }
    }

    /// Puts the icon and its tooltip in the tray; a new or restarted tray gets it anew.
    unsafe fn tray(&mut self, h: HWND, new: bool) {
        unsafe {
            let want = (look::ink(), self.asking().next().is_some(), GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()).max(16));
            if self.shown != Some(want) {
                let icon = make_icon(want.2, want.0, want.1);
                if !icon.is_null() {
                    let old = std::mem::replace(&mut self.icon, icon);
                    self.shown = Some(want);
                    if !old.is_null() { DestroyIcon(old); }
                }
            }
            let mut n = notify(h);
            (n.uFlags, n.uCallbackMessage, n.hIcon) = (NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP, WM_TRAY, self.icon);
            let room = n.szTip.len() - 1;
            for (d, s) in n.szTip.iter_mut().zip(self.tip().encode_utf16().take(room)) { *d = s; }
            if (new || Shell_NotifyIconW(NIM_MODIFY, &n) == 0) && Shell_NotifyIconW(NIM_ADD, &n) != 0 {
                n.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                Shell_NotifyIconW(NIM_SETVERSION, &n);
            }
        }
    }
}

/// One icon for NekoDrop on the WinRust bar, not two. The bar looks at its list only when an icon is added, so one that is
/// there already is taken away as well, and asked back when this program goes.
unsafe fn one_icon(on: bool) {
    let on = on && look::winrust();
    let changed = setup::hide_nekodrops_icon(on);
    unsafe {
        if on {
            for h in windows_of("nekodrop.exe") { Shell_NotifyIconW(NIM_DELETE, &notify(h)); } // it uses the number 1, too
        } else if changed {
            let created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            for h in windows_of("nekodrop.exe") { PostMessageW(h, created, 0, 0); }
        }
    }
}

fn notify(h: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: ID, ..Default::default() }
}

unsafe fn make_icon(size: i32, ink: u32, dot: bool) -> HICON {
    unsafe {
        let px = icon::render(size, ink, dot.then_some(0xFF453A));
        let color = CreateBitmap(size, size, 1, 32, px.as_ptr().cast());
        // not used for an icon with an alpha channel, but it has to be there
        let mask = CreateBitmap(size, size, 1, 1, vec![0u8; ((size + 15) / 16 * 2 * size) as usize].as_ptr().cast());
        let icon = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
        DeleteObject(mask);
        DeleteObject(color);
        icon
    }
}

fn visible(h: HWND) -> bool { unsafe { IsWindowVisible(h) != 0 } }
fn redraw(h: HWND) { unsafe { InvalidateRect(h, null(), 0) }; }

/// Beside the tray icon, or in the corner of the work area the bar is at. The edge at the bar stays when the height changes.
unsafe fn place(h: HWND) {
    let Some((height, anchor)) = with(|a| (a.layout().height, a.anchor)) else { return };
    unsafe {
        let at = anchor.unwrap_or(POINT { x: 0, y: 0 });
        let m = MonitorFromPoint(at, if anchor.is_some() { MONITOR_DEFAULTTONEAREST } else { MONITOR_DEFAULTTOPRIMARY });
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(m, &mut i);
        let (mut dpi, mut y) = (96, 96);
        GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut y);
        let px = |v: i32| v * dpi as i32 / 96;
        let (w, tall, gap, r) = (px(WIDTH), px(height), px(10), i.rcWork);
        let at = anchor.unwrap_or(POINT { x: r.right, y: r.bottom });
        let top = at.y < (i.rcMonitor.top + i.rcMonitor.bottom) / 2;
        // a bar that hides does not take from the work area: stay clear of the icon
        let y = if top { r.top.max(at.y.min(r.top + px(60)) + if at.y > r.top { px(16) } else { 0 }) + gap } else { r.bottom.min(if at.y < r.bottom { at.y - px(16) } else { r.bottom }) - gap - tall };
        let x = (at.x - w / 2).min(r.right - gap - w).max(r.left + gap);
        SetWindowPos(h, HWND_TOPMOST, x, y.max(r.top + gap), w, tall, SWP_NOACTIVATE);
        let l = look::now();
        for (attribute, value) in [(33, if l.square { 1 } else { 2 }), (34, l.line)] { // DWMWA_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR
            DwmSetWindowAttribute(h, attribute, (&raw const value).cast(), 4);
        }
    }
}

/// Like AirDrop's: small, with a sound, and without taking the keyboard.
unsafe fn alert(h: HWND) {
    let Some((auto, sound)) = with(|a| (a.config.auto, a.config.sound)) else { return };
    let mut state = 0;
    unsafe { SHQueryUserNotificationState(&mut state) };
    // not over a game or a presentation: the dot on the icon has to do
    if !auto || matches!(state, QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE) { return; }
    unsafe {
        if sound { PlaySoundW(wide("Notification.Default").as_ptr(), null_mut(), SND_ALIAS | SND_ASYNC); }
        if !visible(h) {
            with(|a| a.alert = true);
            show(h, false);
        }
    }
}

/// All of the panel, also when an alert is open.
unsafe fn show_all(h: HWND) {
    with(|a| a.alert = false);
    unsafe { show(h, true) };
}

/// Closes an alert when there is nothing more to it. `wait`: how long that takes.
unsafe fn leave(h: HWND, wait: u32) {
    unsafe { SetTimer(h, LEAVE, wait, None) };
}

unsafe fn show(h: HWND, activate: bool) {
    unsafe {
        place(h);
        ShowWindow(h, if activate { SW_SHOW } else { SW_SHOWNOACTIVATE });
        if activate { SetForegroundWindow(h); }
    }
    with(|a| a.asks.send(Ask::Open(true)));
}

unsafe fn hide(h: HWND) {
    unsafe { ShowWindow(h, SW_HIDE) };
    with(|a| {
        (a.hot, a.key, a.note, a.scroll) = (None, None, None, 0);
        a.staged.clear();
        (a.arrived, a.alert) = (None, false);
        a.asks.send(Ask::Open(false))
    });
}

unsafe fn note(h: HWND, t: String) {
    with(|a| a.note = Some((t, Instant::now())));
    unsafe { SetTimer(h, NOTE, NOTE_TIME, None) };
    redraw(h);
}

/// After a change of what is in the panel.
unsafe fn changed(h: HWND) {
    if visible(h) { unsafe { place(h) }; }
    redraw(h);
}

unsafe fn send(h: HWND, device: String, paths: Vec<String>) {
    match proto::check(&paths, |p| Path::new(p).is_dir()) {
        Ok(()) => {
            with(|a| {
                a.staged.clear();
                a.asks.send(Ask::Do(Do::Files { device, paths }))
            });
        }
        Err(e) => unsafe { refuse(h, e) },
    }
    unsafe { changed(h) };
}

unsafe fn refuse(h: HWND, e: Refused) {
    unsafe { note(h, say_key(match e { Refused::TooMany => "TooMany", Refused::Folder => "Folder", Refused::Path => "Path" }, "")) };
}

/// Files that wait for a click on a device.
unsafe fn stage(h: HWND, paths: Vec<String>) {
    match proto::check(&paths, |p| Path::new(p).is_dir()) {
        Ok(()) => { with(|a| a.staged = paths); }
        Err(e) => unsafe { refuse(h, e) },
    }
    unsafe { changed(h) };
}

/// The dialog runs its own message loop, so the app must not be borrowed here.
unsafe fn pick(h: HWND, title: &str) -> Vec<String> {
    let mut b = vec![0u16; 32768];
    let title = wide(title);
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: h,
        lpstrFile: b.as_mut_ptr(),
        nMaxFile: b.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_ALLOWMULTISELECT | OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut o) } == 0 { return vec![]; }
    // one path, or a folder and the names in it
    let mut parts: Vec<String> = b.split(|&c| c == 0).take_while(|p| !p.is_empty()).map(String::from_utf16_lossy).collect();
    if parts.len() < 2 { return parts; }
    let dir = parts.remove(0);
    parts.iter().map(|n| Path::new(&dir).join(n).to_string_lossy().into_owned()).collect()
}

unsafe fn open_nekodrop(h: HWND) {
    let own = with(|a| a.config.folder.clone()).unwrap_or_default();
    let exe = client::folder(&own).map(|d| d.join("nekodrop.exe")).filter(|e| e.is_file());
    if !open(&exe.map_or(RELEASES.into(), |e| e.to_string_lossy().into_owned())) {
        unsafe { note(h, say_key("Closed", "")) };
    }
    with(|a| a.asks.send(Ask::Now));
}

unsafe fn click(h: HWND, hit: Hit) {
    let act = |d: Option<Do>| if let Some(d) = d { with(|a| a.asks.send(Ask::Do(d))); };
    let id = |i| with(|a| a.device(i).map(|d| d.id.clone())).flatten();
    let request = |i| with(|a| a.device(i).and_then(|d| d.ask.as_ref()).map(|k| k.id.clone())).flatten();
    unsafe {
        match hit {
            Hit::Close => hide(h),
            Hit::App => open_nekodrop(h),
            Hit::Fix => match with(|a| matches!(a.view, View::Missing | View::NoBridge)) {
                Some(true) => { open(RELEASES); }
                _ => open_nekodrop(h),
            },
            Hit::Unstage => {
                with(|a| a.staged.clear());
                changed(h);
            }
            Hit::Row(i) => {
                let Some(Some((device, name, staged))) = with(|a| a.device(i).map(|d| (d.id.clone(), d.name.clone(), a.staged.clone()))) else { return };
                let paths = if staged.is_empty() { pick(h, &say_key("Pick", &name)) } else { staged };
                if !paths.is_empty() { send(h, device, paths); }
            }
            Hit::Clipboard(i) => act(id(i).map(|device| Do::Clipboard { device })),
            Hit::Cancel(i) => act(id(i).map(|device| Do::Cancel { device })),
            Hit::Dismiss | Hit::Reveal => {
                let what = with(|a| a.arrived.take()).flatten().filter(|_| hit == Hit::Reveal);
                act(what.map(Do::Reveal));
                if with(|a| a.alert && !a.incoming()) == Some(true) { hide(h) } else { changed(h) }
            }
            Hit::Accept(i) => act(request(i).map(|request| Do::Answer { request, accept: true })),
            Hit::Decline(i) => act(request(i).map(|request| Do::Answer { request, accept: false })),
        }
    }
}

unsafe fn key(h: HWND, k: u16) {
    let step = |by: isize| {
        with(|a| {
            let stops = a.layout().stops();
            if stops.is_empty() { return; }
            let next = match a.key.and_then(|k| stops.iter().position(|s| *s == k)) {
                Some(i) => (i as isize + by).rem_euclid(stops.len() as isize) as usize,
                None => if by > 0 { 0 } else { stops.len() - 1 },
            };
            a.key = Some(stops[next]);
        });
        redraw(h);
    };
    unsafe {
        match k {
            VK_ESCAPE => hide(h),
            VK_DOWN | VK_RIGHT => step(1),
            VK_UP | VK_LEFT => step(-1),
            VK_TAB => step(if GetKeyState(VK_SHIFT as i32) < 0 { -1 } else { 1 }),
            VK_RETURN | VK_SPACE => if let Some(Some(k)) = with(|a| a.key) { click(h, k) },
            // Ctrl+V: the clipboard to the chosen device
            0x56 if GetKeyState(VK_CONTROL as i32) < 0 => if let Some(Some(Hit::Row(i))) = with(|a| a.key) { click(h, Hit::Clipboard(i)) },
            _ => {}
        }
    }
}

unsafe fn menu(h: HWND, x: i32, y: i32) {
    let Some((lang, auto, sound, single)) = with(|a| (a.lang, a.config.auto, a.config.sound, a.config.single)) else { return };
    let t = |k: &str| wide(&text(lang, k, ""));
    unsafe {
        style::set_menu_theme(look::is_light(look::now().bg));
        let m = CreatePopupMenu();
        let row = |id: usize, key: &str, on: bool| AppendMenuW(m, MF_STRING | if on { MF_CHECKED } else { 0 }, id, t(key).as_ptr());
        let line = || AppendMenuW(m, MF_SEPARATOR, 0, null());
        row(1, "MenuPanel", false);
        row(2, "HintApp", false);
        SetMenuDefaultItem(m, 1, 0);
        line();
        row(3, "MenuAuto", auto);
        if auto { row(8, "MenuSound", sound); }
        if look::winrust() { row(9, "MenuSingle", single); }
        row(4, "Startup", setup::starts_with_windows());
        if setup::has_winrust() { row(5, "Search", setup::has_commands()); }
        line();
        row(6, "About", false);
        row(7, "Exit", false);
        SetForegroundWindow(h); // or the menu stays open when the user clicks elsewhere
        let right = if GetSystemMetrics(SM_MENUDROPALIGNMENT) != 0 { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
        let id = TrackPopupMenuEx(m, right | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY, x, y, h, null());
        PostMessageW(h, WM_NULL, 0, 0);
        DestroyMenu(m);
        match id {
            1 => show_all(h),
            2 => open_nekodrop(h),
            3 => { with(|a| { a.config.auto = !auto; setup::save(&a.config) }); }
            9 => {
                with(|a| { a.config.single = !single; setup::save(&a.config) });
                one_icon(!single);
            }
            8 => { with(|a| { a.config.sound = !sound; setup::save(&a.config) }); }
            4 => setup::set_start_with_windows(!setup::starts_with_windows()),
            5 => setup::set_commands(!setup::has_commands()),
            6 => { say(null_mut(), concat!("NekoDrop Bar ", env!("CARGO_PKG_VERSION"), "\n\nhttps://github.com/rix1337/winrust-nekodrop\nMIT / Apache-2.0"), MB_ICONINFORMATION); }
            7 => { DestroyWindow(h); }
            _ => {}
        }
    }
}

unsafe fn new_view(h: HWND, v: View) {
    let open = with(|a| {
        a.view = v;
        let now: Vec<String> = a.asking().filter_map(|d| d.ask.as_ref()).map(|k| k.id.clone()).collect();
        let new = now.iter().any(|k| !a.known.contains(k));
        a.known = now;
        if new { a.moved = Some(Instant::now()); }
        // the list may have moved under the keyboard: a request must not get an Enter meant for something else
        a.key = None;
        unsafe { a.tray(h, false) };
        (new, a.alert && !a.incoming() && a.arrived.is_none())
    });
    unsafe {
        let Some((new, over)) = open else { return };
        if new { alert(h); }
        if over { leave(h, GONE_TIME) }
        changed(h);
        // the mouse has not moved, but what is under it may have
        let mut p = POINT::default();
        if visible(h) && GetCursorPos(&mut p) != 0 && WindowFromPoint(p) == h { ScreenToClient(h, &mut p); hover(h, p) }
    }
}

unsafe fn news(h: HWND, what: Arrived) {
    let same = with(|a| {
        a.moved = Some(Instant::now());
        a.arrived = Some(what);
        a.alert // it was asked for a moment ago, with a sound
    });
    unsafe {
        if same != Some(true) { alert(h); }
        if visible(h) { leave(h, ARRIVED_TIME) } else { with(|a| a.arrived = None); }
        changed(h);
    }
}

fn logical(h: HWND, p: POINT) -> (i32, i32) {
    let dpi = unsafe { GetDpiForWindow(h) }.max(96) as i32;
    (p.x * 96 / dpi, p.y * 96 / dpi)
}

fn hover(h: HWND, p: POINT) {
    let (x, y) = logical(h, p);
    let new = with(|a| {
        let hot = a.layout().hit(x, y);
        std::mem::replace(&mut a.hot, hot) != hot
    });
    if new == Some(true) { redraw(h); }
}

fn point(l: LPARAM) -> POINT { POINT { x: l as i16 as i32, y: (l >> 16) as i16 as i32 } }

unsafe fn dropped(h: HWND, d: HDROP) {
    unsafe {
        let mut p = POINT::default();
        DragQueryPoint(d, &mut p);
        let paths = (0..DragQueryFileW(d, u32::MAX, null_mut(), 0)).map(|i| {
            let mut b = vec![0u16; DragQueryFileW(d, i, null_mut(), 0) as usize + 1];
            DragQueryFileW(d, i, b.as_mut_ptr(), b.len() as u32);
            from_wide(&b)
        }).collect();
        DragFinish(d);
        let (x, y) = logical(h, p);
        match with(|a| a.layout().device(x, y).and_then(|i| a.device(i)).map(|d| d.id.clone())).flatten() {
            Some(device) => send(h, device, paths),
            None => stage(h, paths),
        }
    }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    thread_local! { static CREATED: u32 = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) }; }
    unsafe {
        match m {
            WM_TRAY => {
                let at = point(w as LPARAM);
                match l as u32 & 0xFFFF {
                    NIN_SELECT | NIN_KEYSELECT => {
                        with(|a| a.anchor = Some(at));
                        if visible(h) && with(|a| a.alert) != Some(true) { hide(h) } else { show_all(h) }
                    }
                    WM_CONTEXTMENU => {
                        with(|a| a.anchor = Some(at));
                        hide(h); // the menu would open behind it
                        menu(h, at.x, at.y);
                    }
                    _ => {}
                }
            }
            WM_VIEW => new_view(h, *Box::from_raw(l as *mut View)),
            WM_NEWS => news(h, *Box::from_raw(l as *mut Arrived)),
            WM_DONE => {
                let r = *Box::from_raw(l as *mut Result<(), Option<String>>);
                match r {
                    Ok(()) => note(h, say_key("Sent", "")),
                    Err(e) => note(h, e.unwrap_or_else(|| say_key("Off", ""))),
                }
            }
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                with(|a| {
                    let l = a.layout();
                    a.scroll = l.scroll;
                    let note = a.note.as_ref().map(|n| n.0.as_str());
                    paint::paint(dc, &Scene { view: &a.view, layout: &l, look: look::now(), lang: a.lang, dpi: GetDpiForWindow(h) as i32, hot: a.hot, key: a.key, staged: a.staged.len(), arrived: a.arrived.as_ref(), note });
                });
                EndPaint(h, &p);
            }
            WM_ERASEBKGND => return 1,
            WM_TIMER if w == NOTE => {
                KillTimer(h, NOTE);
                with(|a| a.note.take_if(|n| n.1.elapsed() >= Duration::from_millis(NOTE_TIME as u64 - 100)));
                redraw(h);
            }
            WM_TIMER if w == LEAVE => {
                let mut p = POINT::default();
                if GetCursorPos(&mut p) != 0 && WindowFromPoint(p) == h { return 0; } // somebody is reading: try again
                KillTimer(h, LEAVE);
                match with(|a| (a.alert, a.incoming())) {
                    Some((true, false)) => hide(h),
                    Some((_, _)) => {
                        with(|a| a.arrived = None);
                        changed(h);
                    }
                    None => {}
                }
            }
            WM_MOUSEMOVE => {
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
                hover(h, point(l));
            }
            WM_MOUSELEAVE => {
                with(|a| a.hot = None);
                redraw(h);
            }
            WM_LBUTTONUP => {
                let (x, y) = logical(h, point(l));
                // a click meant for a device must not accept what has just taken its place
                let hit = with(|a| a.layout().hit(x, y).filter(|_| a.moved.is_none_or(|m| m.elapsed() >= SETTLE)));
                if let Some(Some(hit)) = hit { click(h, hit) }
            }
            WM_MOUSEWHEEL => {
                with(|a| a.scroll = (a.layout().scroll - (w >> 16) as i16 as i32 / 2).max(0));
                redraw(h);
            }
            WM_KEYDOWN => key(h, w as u16),
            WM_DROPFILES => dropped(h, w as HDROP),
            WM_COPYDATA => {
                let c = &*(l as *const COPYDATASTRUCT);
                let t = if c.lpData.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(c.lpData.cast::<u16>(), c.cbData as usize / 2)) };
                match c.dwData {
                    SHOW => show_all(h),
                    QUIT => { PostMessageW(h, WM_CLOSE, 0, 0); }
                    FILES => {
                        show_all(h);
                        stage(h, t.lines().map(String::from).collect());
                    }
                    _ => {}
                }
                return 1;
            }
            WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                with(|a| a.tray(h, false));
                changed(h);
            }
            WM_DESTROY => {
                Shell_NotifyIconW(NIM_DELETE, &notify(h));
                one_icon(false);
                APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.take())); // ends the thread, and with it the bridge
                PostQuitMessage(0);
            }
            _ if m == style::msg() => {
                style::reload();
                with(|a| {
                    a.lang = setup::language();
                    a.tray(h, false);
                });
                changed(h);
            }
            _ if m == CREATED.with(|c| *c) && m != 0 => {
                if let Some(single) = with(|a| { a.tray(h, true); a.config.single }) { one_icon(single) }
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
        0
    }
}

/// Hands something to the copy that runs already.
unsafe fn pass(to: HWND, what: usize, t: &str) {
    let t: Vec<u16> = t.encode_utf16().collect();
    let c = COPYDATASTRUCT { dwData: what, cbData: (t.len() * 2) as u32, lpData: t.as_ptr() as *mut _ };
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(to, &mut pid);
        AllowSetForegroundWindow(pid);
        SendMessageW(to, WM_COPYDATA, 0, &raw const c as LPARAM);
    }
}

pub fn run() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let at = |a: &str| args.iter().position(|x| x.eq_ignore_ascii_case(a));
    let has = |a: &str| at(a).is_some();
    let loaded = setup::load();
    let config = loaded.clone().unwrap_or(Config { auto: true, sound: true, single: true, ..Config::default() });
    if let Some(i) = at("--check") {
        // for bug reports: what the panel would show, without names
        let v = match Client::new(config.folder).look() { View::Devices(d) => format!("Devices: {}", d.len()), v => format!("{v:?}") };
        _ = std::fs::write(args.get(i + 1).map_or("nekodrop-bar.txt", |f| f), v + "\n");
        return;
    }
    let absolute = |p: &String| std::path::absolute(p).map_or(p.clone(), |p| p.to_string_lossy().into_owned());
    let files: Vec<String> = at("--send").map(|i| args[i + 1..].iter().map(absolute).collect()).unwrap_or_default();
    unsafe {
        let class = wide(CLASS);
        let mut running = FindWindowW(class.as_ptr(), null());
        if has("--uninstall") || has("--quit") {
            if !running.is_null() { pass(running, QUIT, ""); }
            if has("--uninstall") {
                setup::set_start_with_windows(false);
                setup::set_commands(false);
                setup::hide_nekodrops_icon(false);
            }
            return;
        }
        if running.is_null() && setup::started_again_as_user(&args) { return; }
        // Windows closes it with the process. Another copy may be starting right now and have no window yet.
        CreateMutexW(null(), 0, wide("Local\\NekoDropBar").as_ptr());
        let second = GetLastError() == ERROR_ALREADY_EXISTS;
        for _ in 0..50 {
            if !second || !running.is_null() { break; }
            std::thread::sleep(Duration::from_millis(100));
            running = FindWindowW(class.as_ptr(), null());
        }
        if !running.is_null() {
            return if files.is_empty() { pass(running, SHOW, "") } else { pass(running, FILES, &files.join("\n")) };
        }

        // no window after 5 s: the other copy was on its way out
        let inst = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW { style: CS_DROPSHADOW, lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: LoadIconW(inst, std::ptr::without_provenance(1)), ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_ACCEPTFILES, class.as_ptr(), wide("NekoDrop Bar").as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
        if h.is_null() { return; }
        let (tx, rx) = channel();
        let folder = config.folder.clone();
        APP.set(Some(App { config, lang: setup::language(), view: View::Looking, asks: tx, known: vec![], moved: None, staged: vec![], arrived: None, alert: false, note: None, hot: None, key: None, scroll: 0, anchor: None, icon: null_mut(), shown: None }));
        if let Some(single) = with(|a| { a.tray(h, true); a.config.single }) { one_icon(single) }
        let win = h as usize;
        let talk = std::thread::spawn(move || {
            let post = |m, p: *mut core::ffi::c_void| { PostMessageW(win as HWND, m, 0, p as LPARAM); };
            client::run(folder, rx, |v| post(WM_VIEW, Box::into_raw(Box::new(v)).cast()), |a| post(WM_NEWS, Box::into_raw(Box::new(a)).cast()), |r| post(WM_DONE, Box::into_raw(Box::new(r)).cast()));
        });
        setup::refresh();
        if loaded.is_none() {
            with(|a| setup::save(&a.config));
            if !has("--quiet") && say(h, &say_key("Welcome", ""), MB_YESNO | MB_ICONQUESTION) == IDYES {
                setup::set_start_with_windows(true);
                if setup::has_winrust() { setup::set_commands(true); }
            }
        }
        if has("--show") || !files.is_empty() { show(h, true); }
        if !files.is_empty() { stage(h, files); }
        let mut m = MSG::default();
        loop {
            match GetMessageW(&mut m, null_mut(), 0, 0) {
                0 => break,
                -1 => continue, // a UAC prompt can fail one call
                _ => { TranslateMessage(&m); DispatchMessageW(&m); }
            }
        }
        _ = talk.join(); // it stops the bridge
    }
}
