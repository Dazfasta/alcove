//! The friend's stream above the chat, and the sheet where you choose how to stream yourself.
use crate::{face::Face, kit::*, motion::{Motion, Pose}, screen::{Caster, Viewer}, sound, words::t};
use adw::prelude::*;
use alcove_core::{film::Film, keys::Public};
use gtk::glib;
use std::{cell::{Cell, RefCell}, rc::Rc, time::Duration};

pub const SHUT: Pose = Pose { open: 0.0, x: 0.0, y: 0.0, scale: 0.94, alpha: 0.0 };
/// The heights to choose between. The first means as it is.
pub const HEIGHTS: [u32; 4] = [9999, 1440, 1080, 720]; const RATES: [u32; 2] = [60, 30];
pub struct Stage {
    pub all: Motion, frame: gtk::Overlay, pub pic: gtk::Picture, pub tag: gtk::Label, glass: Vec<gtk::Widget>, pub mic: gtk::Button, pub volume: gtk::Scale, pub quality: gtk::DropDown, pub full: gtk::Button, pub shut: gtk::Button, pub my_face: Face, pub faces: gtk::Box,
    pub bar: Motion, pub bar_text: gtk::Label, pub watch: gtk::Button, pub viewer: Rc<Viewer>, pub watching: Cell<Option<Public>>, pub wide: Cell<bool>, /// Whose stream the bar offers.
    pub offer: Cell<Option<Public>>, pub caster: RefCell<Option<Rc<Caster>>>, pub watched: Cell<u32>, pub viewers: RefCell<Vec<Public>>, pub closed: RefCell<Option<gtk::gio::SignalSubscription>>, awake: Cell<u32>, pub fps: Cell<u32>, pub turn: Cell<u32>, idle: Cell<u32>,
    pub sheet: Motion, pub sheet_shut: gtk::Button, pub go: gtk::Button, heights: gtk::DropDown, rates: gtk::DropDown, sounds: gtk::DropDown, names: RefCell<Vec<String>>, keep: std::path::PathBuf, pub sound: RefCell<Option<Option<String>>>,
}
impl Stage {
    pub fn new(film: Film, keep: std::path::PathBuf) -> Self {
        let frame = gtk::Overlay::new(); frame.add_css_class("stream"); frame.set_overflow(gtk::Overflow::Hidden); frame.set_size_request(-1, 210); let pic = gtk::Picture::new(); pic.set_content_fit(gtk::ContentFit::Contain); pic.set_can_shrink(true); pic.set_vexpand(true); pic.set_hexpand(true); frame.set_child(Some(&pic));
        let tag = label("", "tag over"); tag.set_halign(gtk::Align::Start); tag.set_valign(gtk::Align::Start); tag.set_margin_start(14); tag.set_margin_top(14); frame.add_overlay(&tag);
        let faces = row(8, "glass faces over"); faces.set_halign(gtk::Align::End); faces.set_valign(gtk::Align::Start); faces.set_margin_end(14); faces.set_margin_top(14); let my_face = Face::new(28, "", ME); faces.append(&my_face); frame.add_overlay(&faces);
        let glass = row(4, "glass over"); glass.set_halign(gtk::Align::Center); glass.set_valign(gtk::Align::End); glass.set_margin_bottom(14); let mic = icon("audio-input-microphone-symbolic", t("Mute")); glass.append(&mic); glass.append(&gtk::Image::builder().icon_name("audio-volume-high-symbolic").margin_start(8).build()); let volume = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.5, 0.01); volume.set_value(1.0); volume.set_draw_value(false); volume.set_size_request(110, -1); volume.set_tooltip_text(Some(t("Volume of the stream"))); glass.append(&volume);
        let quality = gtk::DropDown::from_strings(&[t("Best"), "1440p", "1080p", "720p"]); quality.set_tooltip_text(Some(t("Quality. Choose a lower one if it stutters"))); quality.set_valign(gtk::Align::Center); glass.append(&quality); let full = icon("view-fullscreen-symbolic", t("Full screen")); glass.append(&full); let shut = icon("window-close-symbolic", t("Stop watching")); shut.add_css_class("hang"); glass.append(&shut); frame.add_overlay(&glass);
        let all = Motion::new(&frame); all.set_pose(SHUT); all.set_visible(false);
        let b = row(12, "streambar"); let d = label(t("LIVE"), "live"); d.set_valign(gtk::Align::Center); b.append(&d); let bar_text = label("", "who"); bar_text.set_hexpand(true); bar_text.set_ellipsize(gtk::pango::EllipsizeMode::End); b.append(&bar_text); let watch = gtk::Button::with_label(t("Watch")); watch.add_css_class("main"); watch.add_css_class("slim"); b.append(&watch); let bar = Motion::new(&b); bar.set_pose(SHUT); bar.set_visible(false);
        // ---- how to stream
        let c = col(12, "sheet"); c.set_width_request(460); let r = row(0, ""); let l = label(t("Stream"), "bigtitle"); l.set_hexpand(true); r.append(&l); let sheet_shut = icon("window-close-symbolic", t("Close")); r.append(&sheet_shut); c.append(&r);
        let q = label(t("You choose a screen or a window in the next step. Nothing is sent until somebody watches."), "quiet"); q.set_wrap(true); q.set_max_width_chars(50); c.append(&q); let one = |a: &str, b: &str, w: &gtk::DropDown| { let r = row(14, "choice"); let v = col(1, ""); v.set_hexpand(true); v.append(&label(a, "who")); let s = label(b, "quiet"); s.set_wrap(true); v.append(&s); r.append(&v); w.set_valign(gtk::Align::Center); r.append(w); c.append(&r) };
        let old: Vec<u32> = std::fs::read_to_string(&keep).unwrap_or_default().split_whitespace().filter_map(|x| x.parse().ok()).collect(); let at = |i: usize, n: u32| old.get(i).copied().unwrap_or(0).min(n - 1);
        let heights = gtk::DropDown::from_strings(&[t("As it is"), "1440p", "1080p", "720p"]); heights.set_selected(at(0, 4)); one(t("Quality"), t("Higher is sharper, and needs faster internet"), &heights); let rates = gtk::DropDown::from_strings(&["60 fps", "30 fps"]); rates.set_selected(at(1, 2)); one(t("Movement"), t("60 for games, 30 is enough for text"), &rates); let sounds = gtk::DropDown::from_strings(&[]); one(t("Sound"), t("The voices of the others are never sent back"), &sounds);
        let go = gtk::Button::with_label(t("Choose what to show")); go.add_css_class("main"); go.set_margin_top(4); c.append(&go); let sheet = Motion::new(&c); sheet.set_halign(gtk::Align::Center); sheet.set_valign(gtk::Align::Center);
        let s = Stage { all, frame: frame.clone(), pic, tag: tag.clone(), glass: vec![tag.upcast(), faces.clone().upcast(), glass.upcast()], mic, volume, quality, full, shut, my_face, faces, bar, bar_text, watch, viewer: Viewer::new(film), watching: Cell::new(None), wide: Cell::new(false), offer: Cell::new(None), caster: RefCell::default(), watched: Cell::new(0), viewers: RefCell::default(), closed: RefCell::default(), awake: Cell::new(0), fps: Cell::new(0), turn: Cell::new(0), idle: Cell::new(0), sheet, sheet_shut, go, heights, rates, sounds, names: RefCell::default(), keep, sound: RefCell::default() }; s.fill_sounds(old.get(2) == Some(&1)); s
    }
    /// The sheet lists what can be heard right now.
    pub fn fill_sounds(&self, none: bool) { let mut n: Vec<String> = sound::apps().into_iter().map(|a| a.name).collect(); n.sort(); n.dedup(); let mut v = vec![t("Everything I hear").to_string(), t("No sound").to_string()]; v.extend(n.iter().cloned()); let v: Vec<&str> = v.iter().map(|s| s.as_str()).collect(); self.sounds.set_model(Some(&gtk::StringList::new(&v))); self.sounds.set_selected(none as u32); self.names.replace(n); }
    pub fn no_sound(&self) -> bool { self.sounds.selected() == 1 }
    /// Height, pictures per second, and what is heard. Remembered for next time.
    pub fn chosen(&self) -> (u32, u32, Option<Option<String>>) { let (h, r, s) = (self.heights.selected(), self.rates.selected(), self.sounds.selected()); let _ = std::fs::write(&self.keep, format!("{h} {r} {}", (s == 1) as u8)); (HEIGHTS[h.min(3) as usize], RATES[r.min(1) as usize], match s { 0 => Some(None), 1 => None, n => Some(self.names.borrow().get(n as usize - 2).cloned()) }) }
    pub fn show(&self, m: &Motion, on: bool) { if on { m.set_visible(true); m.spring(Pose::REST, 0.84, 220.0); m.set_widget_name("in") } else { m.set_widget_name("out"); let x = m.clone(); m.ease(SHUT, 240, move || if x.widget_name() == "out" { x.set_visible(false) }) } }
    /// The buttons show while the mouse moves, and go away when it rests.
    pub fn wake(&self, me: &std::rc::Weak<impl HasStage + 'static>) { for g in &self.glass { g.add_css_class("seen") } self.frame.set_cursor(None); let n = self.awake.get() + 1; self.awake.set(n); let me = me.clone(); glib::timeout_add_local_once(Duration::from_millis(2600), move || if let Some(w) = me.upgrade() { let s = w.stage(); if s.awake.get() == n { for g in &s.glass { g.remove_css_class("seen") } if s.wide.get() { s.frame.set_cursor_from_name(Some("none")) } } }); }
    pub fn listen(&self, me: std::rc::Weak<impl HasStage + 'static>) { let c = gtk::EventControllerMotion::new(); let (m, last) = (me.clone(), Cell::new((0.0, 0.0))); c.connect_motion(move |_, x, y| if (x, y) != last.replace((x, y)) && let Some(w) = m.upgrade() { w.stage().wake(&m) }); self.frame.add_controller(c); let c = gtk::GestureClick::new(); let m = me.clone(); c.connect_pressed(move |_, n, _, _| if n == 2 && let Some(w) = m.upgrade() { w.wide(!w.stage().wide.get()) }); self.pic.add_controller(c); }
    pub fn frame_class(&self, on: bool) { if on { self.frame.add_css_class("full") } else { self.frame.remove_css_class("full"); self.frame.set_cursor(None) } self.full.set_icon_name(if on { "view-restore-symbolic" } else { "view-fullscreen-symbolic" }) }
    /// No screen saver in the middle of a film.
    pub fn hold(&self, win: &adw::ApplicationWindow, on: bool) { if let Some(a) = win.application() { let old = self.idle.replace(0); if old != 0 { a.uninhibit(old) } if on { self.idle.set(a.inhibit(Some(win), gtk::ApplicationInhibitFlags::IDLE, Some(t("Watching a stream")))) } } }
}
pub trait HasStage { fn stage(&self) -> &Stage; fn wide(self: &Rc<Self>, on: bool); }
