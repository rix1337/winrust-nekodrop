//! Where everything in the panel is, in logical pixels. Drawing and the mouse both go by this list.
use crate::proto::{Device, View};

pub const WIDTH: i32 = 340;
const HEAD: i32 = 48;
const PAD: i32 = 10;
const ROW: i32 = 56;
const ASK: i32 = 96;
const STRIP: i32 = 34;
const GAP: i32 = 4;
const MESSAGE: i32 = 168;
const MAX_LIST: i32 = 400; // more scrolls

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect { Rect { x, y, w, h } }
    pub fn has(self, x: i32, y: i32) -> bool { (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y) }
}

/// What a click hits. The number is the device's place in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Close,
    App,          // opens NekoDrop
    Fix,          // the one button of a message
    Unstage,
    Row(usize),   // send files, or the ones that wait
    Clipboard(usize),
    Cancel(usize),
    Accept(usize),
    Decline(usize),
    Dismiss, // what arrived
    Reveal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item { Staged(Rect), Arrived(Rect), Ask(usize, Rect), Row(usize, Rect), Message(Rect), Note(Rect) }

#[derive(Debug, Default, PartialEq)]
pub struct Layout {
    pub items: Vec<Item>,
    pub hits: Vec<(Hit, Rect)>, // a button before the row it is on
    pub list: Option<Rect>,     // the part that scrolls
    pub height: i32,
    pub scroll: i32, // as far as it goes
}

/// What else there is to show.
#[derive(Clone, Copy, Debug, Default)]
pub struct More {
    pub staged: bool,  // files wait for a device
    pub arrived: bool, // something came in
    pub alert: bool,   // only what comes in, not the devices around
    pub scroll: i32,   // how far the user has scrolled
}

/// The two buttons of a card.
fn pair(r: Rect) -> [Rect; 2] {
    let w = (r.w - 24 - 8) / 2;
    [r.x + 12, r.x + 12 + w + 8].map(|x| Rect::new(x, r.y + 56, w, 30))
}

pub fn layout(view: &View, More { staged, arrived, alert, scroll }: More) -> Layout {
    let mut l = Layout::default();
    l.hits.push((Hit::Close, Rect::new(WIDTH - PAD - 30, 9, 30, 30)));
    l.hits.push((Hit::App, Rect::new(WIDTH - PAD - 64, 9, 30, 30)));
    let mut y = HEAD;
    if staged {
        let r = Rect::new(PAD, y, WIDTH - 2 * PAD, STRIP);
        l.items.push(Item::Staged(r));
        l.hits.push((Hit::Unstage, Rect::new(r.x + r.w - 30, r.y + 4, 26, 26)));
        y += STRIP + GAP;
    }
    if arrived {
        let r = Rect::new(PAD, y, WIDTH - 2 * PAD, ASK);
        l.items.push(Item::Arrived(r));
        let [no, yes] = pair(r);
        l.hits.extend([(Hit::Dismiss, no), (Hit::Reveal, yes)]);
        y += ASK + GAP;
    }
    let none: &[Device] = &[];
    let mut devices = if let View::Devices(d) = view { d.as_slice() } else { none };
    if alert { devices = &devices[..devices.iter().take_while(|d| d.ask.is_some()).count()]; } // they come first
    if alert && devices.is_empty() {
        l.height = y - GAP + PAD;
        return l;
    }
    if devices.is_empty() {
        let r = Rect::new(PAD, y, WIDTH - 2 * PAD, MESSAGE);
        l.items.push(Item::Message(r));
        if fixable(view) {
            l.hits.push((Hit::Fix, Rect::new(r.x + 50, r.y + r.h - 48, r.w - 100, 34)));
        }
        l.height = y + MESSAGE + PAD;
        return l;
    }
    let tall = |d: &Device| if d.ask.is_some() { ASK } else { ROW };
    let all: i32 = devices.iter().map(|d| tall(d) + GAP).sum::<i32>() - GAP;
    let list = Rect::new(PAD, y, WIDTH - 2 * PAD, all.min(MAX_LIST));
    l.scroll = scroll.clamp(0, all - list.h);
    let mut at = y - l.scroll;
    for (i, d) in devices.iter().enumerate() {
        let r = Rect::new(list.x, at, list.w, tall(d));
        at += r.h + GAP;
        if r.y + r.h <= list.y || r.y >= list.y + list.h { continue; }
        let mut hit = |h, b: Rect| {
            let (top, end) = (b.y.max(list.y), (b.y + b.h).min(list.y + list.h)); // not under the header or the footer
            if end > top { l.hits.push((h, Rect { y: top, h: end - top, ..b })); }
        };
        if let Some(a) = &d.ask {
            l.items.push(Item::Ask(i, r));
            if !a.receiving {
                let [no, yes] = pair(r);
                hit(Hit::Decline(i), no);
                hit(Hit::Accept(i), yes);
            }
        } else {
            l.items.push(Item::Row(i, r));
            let button = Rect::new(r.x + r.w - 42, r.y + 12, 32, 32);
            if d.busy {
                hit(Hit::Cancel(i), button);
            } else if d.available {
                if !staged { hit(Hit::Clipboard(i), button); }
                hit(Hit::Row(i), r);
            }
        }
    }
    l.list = Some(list);
    y += list.h;
    if alert {
        l.height = y + PAD;
        return l;
    }
    l.items.push(Item::Note(Rect::new(PAD, y, WIDTH - 2 * PAD, 32)));
    l.height = y + 32;
    l
}

/// The message comes with a button.
pub fn fixable(view: &View) -> bool {
    !matches!(view, View::Looking | View::Devices(_))
}

impl Layout {
    pub fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        self.hits.iter().find(|(_, r)| r.has(x, y)).map(|(h, _)| *h)
    }

    /// The device under a point, for files dropped on it.
    pub fn device(&self, x: i32, y: i32) -> Option<usize> {
        self.hits.iter().find_map(|(h, r)| if let Hit::Row(i) = h { r.has(x, y).then_some(*i) } else { None })
    }

    /// What the arrow keys go through: one stop for each device.
    pub fn stops(&self) -> Vec<Hit> {
        self.hits.iter().map(|h| h.0).filter(|h| matches!(h, Hit::Row(_) | Hit::Cancel(_) | Hit::Accept(_) | Hit::Decline(_) | Hit::Dismiss | Hit::Reveal | Hit::Fix)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::Ask;

    fn some(n: usize) -> View {
        View::Devices((0..n).map(|i| Device { id: i.to_string(), available: true, ..Device::default() }).collect())
    }

    #[test]
    fn a_button_wins_over_its_row() {
        let l = layout(&some(2), More { staged: false, scroll: 0, ..More::default() });
        assert_eq!(l.hit(40, HEAD + 10), Some(Hit::Row(0)));
        assert_eq!(l.hit(WIDTH - PAD - 20, HEAD + ROW + GAP + 20), Some(Hit::Clipboard(1)));
        assert_eq!(l.device(WIDTH - PAD - 20, HEAD + ROW + GAP + 20), Some(1));
        assert_eq!(l.hit(40, HEAD + ROW + 1), None);
        assert_eq!(l.scroll, 0);
    }

    #[test]
    fn staged_files_leave_the_whole_row_to_them() {
        let l = layout(&some(1), More { staged: true, scroll: 0, ..More::default() });
        assert_eq!(l.hit(WIDTH - PAD - 20, HEAD + STRIP + GAP + 20), Some(Hit::Row(0)));
    }

    #[test]
    fn a_long_list_scrolls_to_its_end_and_no_further() {
        let l = layout(&some(20), More { staged: false, scroll: 9999, ..More::default() });
        let list = l.list.unwrap();
        assert_eq!((list.h, l.scroll), (MAX_LIST, 20 * (ROW + GAP) - GAP - MAX_LIST));
        assert_eq!(l.device(40, list.y + list.h - 5), Some(19));
        assert!(l.hits.iter().all(|(h, r)| matches!(h, Hit::Close | Hit::App) || (r.y >= list.y && r.y + r.h <= list.y + list.h)));
        assert_eq!(layout(&some(20), More { staged: false, scroll: -50, ..More::default() }).scroll, 0);
    }

    #[test]
    fn a_request_has_two_buttons_until_it_is_answered() {
        let ask = |receiving| View::Devices(vec![Device { ask: Some(Ask { receiving, ..Ask::default() }), ..Device::default() }]);
        assert_eq!(layout(&ask(false), More { staged: false, scroll: 0, ..More::default() }).stops(), [Hit::Decline(0), Hit::Accept(0)]); // Enter must not accept by accident
        assert_eq!(layout(&ask(true), More { staged: false, scroll: 0, ..More::default() }).stops(), []);
    }

    #[test]
    fn an_alert_shows_only_what_comes_in() {
        let view = View::Devices(vec![Device { ask: Some(Ask::default()), ..Device::default() }, Device { available: true, ..Device::default() }]);
        let l = layout(&view, More { alert: true, ..More::default() });
        assert_eq!((l.stops(), l.height), (vec![Hit::Decline(0), Hit::Accept(0)], HEAD + ASK + PAD));
        let l = layout(&some(3), More { alert: true, arrived: true, ..More::default() });
        assert_eq!((l.stops(), l.height), (vec![Hit::Dismiss, Hit::Reveal], HEAD + ASK + PAD));
        let l = layout(&some(1), More { arrived: true, ..More::default() });
        assert_eq!(l.stops(), [Hit::Dismiss, Hit::Reveal, Hit::Row(0)]);
    }

    #[test]
    fn every_problem_has_a_way_out() {
        for v in [View::Missing, View::NoBridge, View::Closed, View::Off, View::ReadOnly, View::Failed(String::new())] {
            assert_eq!(layout(&v, More { staged: false, scroll: 0, ..More::default() }).stops(), [Hit::Fix], "{v:?}");
        }
        assert_eq!(layout(&View::Looking, More::default()).stops(), []);
    }
}
