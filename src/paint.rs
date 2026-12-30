//! Draws the panel into a picture, from the same list of places the mouse uses.
use crate::{layout::{Hit, Item, Layout, Rect, WIDTH, fixable}, look::Look, proto::{Arrived, Device, View}, text::{Lang, text}, win::wide};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};
use winrust_common::style::{self, mix};

pub struct Scene<'a> {
    pub view: &'a View,
    pub layout: &'a Layout,
    pub look: Look,
    pub lang: Lang,
    pub dpi: i32,
    pub hot: Option<Hit>,
    pub key: Option<Hit>, // where the arrow keys are
    pub staged: usize,
    pub arrived: Option<&'a Arrived>,
    pub note: Option<&'a str>,
}

/// A picture without transparency.
struct Canvas { dc: HDC, bitmap: HBITMAP, old: HGDIOBJ, bits: *mut u32, w: i32, h: i32 }

impl Canvas {
    fn new(w: i32, h: i32) -> Option<Canvas> {
        unsafe {
            let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(null_mut(), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() { return None; }
            let dc = CreateCompatibleDC(null_mut());
            Some(Canvas { dc, bitmap, old: SelectObject(dc, bitmap), bits: bits.cast(), w, h })
        }
    }

    /// A filled rectangle with round corners, cut to `clip` (all in pixels).
    fn round(&mut self, r: Rect, radius: f32, color: u32, clip: Rect) {
        unsafe { GdiFlush() }; // the text before this
        let px = unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) };
        let (hw, hh) = (r.w as f32 / 2.0, r.h as f32 / 2.0);
        let radius = radius.min(hw).min(hh);
        for y in r.y.max(clip.y).max(0)..(r.y + r.h).min(clip.y + clip.h).min(self.h) {
            for x in r.x.max(clip.x).max(0)..(r.x + r.w).min(clip.x + clip.w).min(self.w) {
                // how far this pixel is outside of the edge
                let dx = ((x - r.x) as f32 + 0.5 - hw).abs() - hw + radius;
                let dy = ((y - r.y) as f32 + 0.5 - hh).abs() - hh + radius;
                let out = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
                let a = (0.5 - out).clamp(0.0, 1.0);
                if a > 0.0 {
                    let p = &mut px[(y * self.w + x) as usize];
                    let m = |s: u32, c: u32| ((c & 255) as f32 * a + (*p >> s & 255) as f32 * (1.0 - a)).round() as u32;
                    *p = m(16, color) << 16 | m(8, color >> 8) << 8 | m(0, color >> 16);
                }
            }
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct Painter<'a> { c: Canvas, s: &'a Scene<'a>, clip: Rect }

const LEFT: u32 = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;
const CENTER: u32 = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;

impl Painter<'_> {
    fn px(&self, v: i32) -> i32 { v * self.s.dpi / 96 }

    fn rect(&self, r: Rect) -> Rect {
        let (x, y) = (self.px(r.x), self.px(r.y));
        Rect::new(x, y, self.px(r.x + r.w) - x, self.px(r.y + r.h) - y)
    }

    fn fill(&mut self, r: Rect, radius: i32, color: u32) {
        let radius = if self.s.look.square { 0.0 } else { self.px(radius) as f32 };
        let r = self.rect(r);
        self.c.round(r, radius, color, self.clip);
    }

    fn write(&self, t: &str, r: Rect, size: i32, weight: i32, color: u32, how: u32) {
        self.write_in(self.s.look.face, t, r, size, weight, color, how);
    }

    fn glyph(&self, g: char, r: Rect, size: i32, color: u32) {
        self.write_in(style::icon_face(), &g.to_string(), r, size, 400, color, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP);
    }

    #[allow(clippy::too_many_arguments)]
    fn write_in(&self, face: &str, t: &str, r: Rect, size: i32, weight: i32, color: u32, how: u32) {
        let (r, c) = (self.rect(r), self.clip);
        let mut to = RECT { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h };
        unsafe {
            let font = CreateFontW(-self.px(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide(face).as_ptr());
            let old = SelectObject(self.c.dc, font);
            let region = CreateRectRgn(c.x, c.y, c.x + c.w, c.y + c.h);
            SelectClipRgn(self.c.dc, region);
            SetBkMode(self.c.dc, TRANSPARENT as i32);
            SetTextColor(self.c.dc, color);
            let w: Vec<u16> = t.encode_utf16().collect();
            if !w.is_empty() { DrawTextW(self.c.dc, w.as_ptr(), w.len() as i32, &mut to, how | DT_NOPREFIX); }
            SelectClipRgn(self.c.dc, null_mut());
            DeleteObject(region);
            SelectObject(self.c.dc, old);
            DeleteObject(font);
        }
    }

    fn t(&self, key: &str) -> String { text(self.s.lang, key, "") }
    fn is_hot(&self, h: Hit) -> bool { self.s.hot == Some(h) || self.s.key == Some(h) }

    /// A round button with only a picture on it.
    fn small(&mut self, h: Hit, r: Rect, g: char) {
        let l = self.s.look;
        if self.is_hot(h) { self.fill(r, 6, mix(l.bg, l.text, 0.14)); }
        self.glyph(g, r, 14, if self.is_hot(h) { l.text } else { l.dim });
    }

    fn button(&mut self, h: Hit, r: Rect, t: &str, main: bool) {
        let l = self.s.look;
        let (fill, ink) = if main { (l.accent, l.on_accent) } else { (mix(l.card, l.text, 0.10), l.text) };
        if self.s.key == Some(h) {
            self.fill(Rect::new(r.x - 2, r.y - 2, r.w + 4, r.h + 4), 8, l.text);
            self.fill(Rect::new(r.x - 1, r.y - 1, r.w + 2, r.h + 2), 7, l.card);
        }
        self.fill(r, 6, if self.s.hot == Some(h) { mix(fill, ink, 0.12) } else { fill });
        self.write(t, r, 13, 600, ink, CENTER);
    }

    fn face(&mut self, name: &str, x: i32, y: i32) {
        let l = self.s.look;
        let r = Rect::new(x, y, 36, 36);
        self.fill(r, 18, mix(l.card, l.accent, 0.28));
        let first = name.chars().next().map_or("?".into(), |c| c.to_uppercase().to_string());
        self.write(&first, r, 15, 600, l.text, CENTER);
    }

    fn bar(&mut self, x: i32, y: i32, w: i32, part: f32) {
        let l = self.s.look;
        self.fill(Rect::new(x, y, w, 4), 2, mix(l.card, l.text, 0.16));
        let done = (w as f32 * part).round() as i32;
        if done > 0 { self.fill(Rect::new(x, y, done.max(4), 4), 2, l.accent); }
    }

    fn row(&mut self, i: usize, d: &Device, r: Rect) {
        let l = self.s.look;
        let over = matches!(self.s.hot, Some(Hit::Row(n) | Hit::Clipboard(n)) if n == i);
        if self.s.key == Some(Hit::Row(i)) {
            self.fill(r, 8, l.accent);
            self.fill(Rect::new(r.x + 2, r.y + 2, r.w - 4, r.h - 4), 6, l.hover);
        } else {
            self.fill(r, 8, if over { l.hover } else { l.card });
        }
        self.face(&d.name, r.x + 10, r.y + 10);
        let ink = if d.available || d.busy { l.text } else { l.dim };
        let (x, w) = (r.x + 56, r.w - 56 - 46);
        self.write(&d.name, Rect::new(x, r.y + 8, w, 20), 14, 600, ink, LEFT);
        let below = if d.status.is_empty() { d.protocol.clone() } else { format!("{} · {}", d.protocol, d.status) };
        self.write(&below, Rect::new(x, r.y + 27, w, 18), 12, 400, l.dim, LEFT);
        let b = Rect::new(r.x + r.w - 42, r.y + 12, 32, 32);
        if d.busy {
            self.bar(x, r.y + 47, w, d.progress);
            self.small(Hit::Cancel(i), b, '\u{E711}');
        } else if d.available && self.s.staged == 0 {
            self.small(Hit::Clipboard(i), b, '\u{E77F}');
        } else if d.available && over {
            self.glyph('\u{E724}', b, 14, l.accent);
        }
    }

    /// Something that comes in: from whom, what, and two buttons or how far it is.
    fn card(&mut self, r: Rect, name: &str, what: &str, below: Result<[(Hit, String); 2], f32>) {
        let l = self.s.look;
        self.fill(r, 8, l.accent);
        self.fill(Rect::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2), 7, l.card);
        self.face(name, r.x + 10, r.y + 10);
        let (x, w) = (r.x + 56, r.w - 68);
        self.write(name, Rect::new(x, r.y + 8, w, 20), 14, 600, l.text, LEFT);
        self.write(what, Rect::new(x, r.y + 27, w, 18), 12, 400, l.dim, LEFT);
        match below {
            Err(part) => self.bar(r.x + 12, r.y + 68, r.w - 24, part),
            Ok(buttons) => for ((h, t), main) in buttons.into_iter().zip([false, true]) {
                if let Some((_, at)) = self.s.layout.hits.iter().find(|(x, _)| *x == h) { self.button(h, *at, &t, main); }
            },
        }
    }

    fn ask(&mut self, i: usize, d: &Device, r: Rect) {
        let Some(a) = &d.ask else { return };
        if a.receiving { return self.card(r, &d.name, &a.status, Err(a.progress)); }
        let wants = if a.wants.is_empty() { self.t("Wants") } else { a.wants.clone() };
        self.card(r, &d.name, &wants, Ok([(Hit::Decline(i), self.t("Decline")), (Hit::Accept(i), self.t("Accept"))]));
    }

    fn message(&mut self, r: Rect) {
        let l = self.s.look;
        let key = match self.s.view {
            View::Looking => "Looking",
            View::Missing => "Missing",
            View::NoBridge => "NoBridge",
            View::Closed => "Closed",
            View::Off => "Off",
            View::ReadOnly => "ReadOnly",
            View::Failed(_) => "Failed",
            View::Devices(_) => "Nobody",
        };
        self.fill(r, 8, l.card);
        let button = fixable(self.s.view);
        let top = r.y + if button { 14 } else { 46 };
        self.write(&self.t(key), Rect::new(r.x + 12, top, r.w - 24, 22), 15, 600, l.text, CENTER);
        let how = match self.s.view {
            View::Looking => String::new(),
            View::Failed(e) => e.clone(),
            _ => self.t(&format!("{key}How")),
        };
        self.write(&how, Rect::new(r.x + 14, top + 28, r.w - 28, 68), 13, 400, l.dim, DT_CENTER | DT_WORDBREAK | DT_END_ELLIPSIS | DT_EDITCONTROL);
        if button {
            self.button(Hit::Fix, Rect::new(r.x + 50, r.y + r.h - 48, r.w - 100, 34), &self.t(&format!("{key}Fix")), true);
        }
    }

    fn panel(&mut self) {
        let (s, l) = (self.s, self.s.look);
        let whole = self.clip;
        self.c.round(whole, 0.0, l.bg, whole);
        self.write("NekoDrop", Rect::new(20, 9, 200, 30), 16, 600, l.text, LEFT);
        for (h, g) in [(Hit::App, '\u{E8A7}'), (Hit::Close, '\u{E711}')] {
            if let Some((_, r)) = s.layout.hits.iter().find(|(x, _)| *x == h) { self.small(h, *r, g); }
        }
        let none = vec![];
        let devices = if let View::Devices(d) = s.view { d } else { &none };
        let list = s.layout.list.map(|r| self.rect(r));
        for item in &s.layout.items {
            self.clip = match item { Item::Ask(..) | Item::Row(..) => list.unwrap_or(whole), _ => whole };
            match *item {
                Item::Staged(r) => {
                    self.fill(r, 8, mix(l.bg, l.accent, 0.25));
                    let t = if s.staged == 1 { self.t("StagedOne") } else { text(s.lang, "Staged", &s.staged.to_string()) };
                    self.write(&t, Rect::new(r.x + 12, r.y, r.w - 48, r.h), 13, 600, l.text, LEFT);
                    self.small(Hit::Unstage, Rect::new(r.x + r.w - 30, r.y + 4, 26, 26), '\u{E711}');
                }
                Item::Arrived(r) => if let Some(a) = s.arrived {
                    let show = self.t(if a.link { "RevealLink" } else { "Reveal" });
                    self.card(r, &a.peer, &text(s.lang, "Arrived", &a.name), Ok([(Hit::Dismiss, self.t("Dismiss")), (Hit::Reveal, show)]));
                },
                Item::Ask(i, r) => self.ask(i, &devices[i], r),
                Item::Row(i, r) => self.row(i, &devices[i], r),
                Item::Message(r) => self.message(r),
                Item::Note(r) => {
                    let hint = match s.hot {
                        Some(Hit::Clipboard(_)) => "HintClipboard",
                        Some(Hit::Cancel(_)) => "HintCancel",
                        Some(Hit::App) => "HintApp",
                        Some(Hit::Close) => "HintClose",
                        _ => "Hint",
                    };
                    let t = if hint == "Hint" && let Some(n) = s.note { n.to_string() } else { self.t(hint) };
                    self.write(&t, r, 12, 400, l.dim, CENTER);
                }
            }
        }
        self.clip = whole;
    }
}

pub fn paint(to: HDC, s: &Scene) {
    let (w, h) = (WIDTH * s.dpi / 96, s.layout.height * s.dpi / 96);
    let Some(c) = Canvas::new(w, h) else { return };
    let mut p = Painter { c, s, clip: Rect::new(0, 0, w, h) };
    p.panel();
    unsafe { BitBlt(to, 0, 0, w, h, p.c.dc, 0, 0, SRCCOPY) };
}
