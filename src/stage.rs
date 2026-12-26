//! The friend's stream above the chat, and the sheet where you choose how to stream yourself.
use crate::{sheets::{combo, dialog}, face::Face, kit::*, motion::{Motion, Pose}, programs::Program, screen::{Caster, Peek, Viewer}, sound::Whose, words::t};
use adw::prelude::*;
use alcove_core::{film::Film, keys::Public};
use gtk::glib;
use std::{cell::{Cell, RefCell}, rc::Rc, time::Duration};

pub const SHUT: Pose = Pose { open: 0.0, x: 0.0, y: 0.0, scale: 0.94, alpha: 0.0 };
/// The heights to choose between. The first means as it is.
pub const HEIGHTS: [u32; 4] = [9999, 1440, 1080, 720]; const RATES: [u32; 3] = [30, 60, 100]; /// The list's places as they are kept on disk, where 0 has meant 60 since the first version.
const KEPT: [u32; 3] = [1, 0, 2];
pub struct Stage {
    pub all: Motion, frame: gtk::Overlay, pub pic: gtk::Picture, pub tag: gtk::Label, pub quality_tag: gtk::Label, glass: Vec<gtk::Widget>, pub mic: gtk::Button, pub volume: gtk::Scale, pub quality: gtk::DropDown, pub full: gtk::Button, pub shut: gtk::Button, pub pop: gtk::Button, pub popped: RefCell<Option<adw::Window>>, pub menu: gtk::Popover, pub hush: gtk::CheckButton, pub away: gtk::Button,  pub my_face: Face, pub faces: gtk::Box,
    pub bar: adw::Banner, pub viewer: Rc<Viewer>, pub watching: Cell<Option<Public>>, pub wide: Cell<bool>, /// Whose stream the bar offers.
    pub offer: Cell<Option<Public>>, pub caster: RefCell<Option<Rc<Caster>>>, pub peek: RefCell<Option<Peek>>, pub watched: Cell<u32>, /// Set while a game is started with its own button: only its sound goes with it.
    pub game: Cell<u32>, pub viewers: RefCell<Vec<Public>>, pub closed: RefCell<Option<gtk::gio::SignalSubscription>>, awake: Cell<u32>, pub fps: Cell<u32>, pub turn: Cell<u32>, /// Which look at the programs that can be heard counts; the ones before it end.
    pub listing: Cell<u32>, idle: Cell<u32>,
    pub sheet: adw::Dialog, pub go: gtk::Button, heights: adw::ComboRow, rates: adw::ComboRow, sounds: adw::ComboRow, programs: RefCell<Vec<Program>>, keep: std::path::PathBuf, pub sound: RefCell<Option<Whose>>,
}
impl Stage {
    pub fn new(film: Film, keep: std::path::PathBuf) -> Self {
        let frame = gtk::Overlay::new(); frame.add_css_class("stream"); frame.set_overflow(gtk::Overflow::Hidden); frame.set_size_request(-1, 210); let pic = gtk::Picture::new(); pic.set_content_fit(gtk::ContentFit::Contain); pic.set_can_shrink(true); pic.set_vexpand(true); pic.set_hexpand(true); frame.set_child(Some(&pic));
        let tag = label("", "tag osd over"); tag.set_halign(gtk::Align::Start); tag.set_valign(gtk::Align::Start); tag.set_margin_start(14); tag.set_margin_top(14); frame.add_overlay(&tag);
        // as on Discord: what the picture is made of, and that it is live, up to the right
        let badge = row(8, "osd over tag"); badge.set_halign(gtk::Align::End); badge.set_valign(gtk::Align::Start); badge.set_margin_end(14); badge.set_margin_top(14); let quality_tag = label("", ""); badge.append(&quality_tag); let on_air = label(t("LIVE"), "live"); on_air.set_valign(gtk::Align::Center); badge.append(&on_air); frame.add_overlay(&badge);
        let faces = row(8, "osd over"); faces.set_halign(gtk::Align::End); faces.set_valign(gtk::Align::Start); faces.set_margin_end(14); faces.set_margin_top(62); let my_face = Face::new(28, "", ME).of(None); faces.append(&my_face); frame.add_overlay(&faces);
        let glass = row(4, "osd over"); glass.set_halign(gtk::Align::Center); glass.set_valign(gtk::Align::End); glass.set_margin_bottom(14); let mic = icon("audio-input-microphone-symbolic", t("Mute")); glass.append(&mic); glass.append(&gtk::Image::builder().icon_name("audio-volume-high-symbolic").margin_start(8).build()); let volume = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.5, 0.01); volume.set_value(1.0); volume.set_draw_value(false); volume.set_size_request(110, -1); volume.set_tooltip_text(Some(t("Volume of the stream"))); glass.append(&volume);
        let quality = gtk::DropDown::from_strings(&[t("Best"), "1440p", "1080p", "720p"]); quality.set_tooltip_text(Some(t("Quality. Choose a lower one if it stutters"))); quality.set_valign(gtk::Align::Center); glass.append(&quality); let pop = icon("window-new-symbolic", t("Watch in its own window")); pop.add_css_class("circular"); glass.append(&pop); let full = icon("view-fullscreen-symbolic", t("Full screen")); glass.append(&full); let shut = icon("window-close-symbolic", t("Stop watching")); shut.remove_css_class("flat"); shut.add_css_class("destructive-action"); for b in [&mic, &full, &shut] { b.add_css_class("circular") } glass.append(&shut); frame.add_overlay(&glass);
        // a right click on the picture: its sound, and where it is shown
        let inner = col(8, ""); inner.set_margin_start(6); inner.set_margin_end(6); inner.set_margin_top(6); inner.set_margin_bottom(6); let hush = gtk::CheckButton::with_label(t("Mute")); inner.append(&hush); let volume2 = gtk::Scale::new(gtk::Orientation::Horizontal, Some(&volume.adjustment())); volume2.set_draw_value(false); volume2.set_size_request(190, -1); volume2.set_tooltip_text(Some(t("Volume of the stream"))); inner.append(&volume2); let away = gtk::Button::with_label(t("Watch in its own window")); inner.append(&away);
        let menu = gtk::Popover::new(); menu.set_child(Some(&inner)); menu.set_parent(&frame); menu.set_halign(gtk::Align::Start);
        { let m = menu.clone(); let c = gtk::GestureClick::builder().button(3).build(); c.connect_pressed(move |_, _, x, y| { m.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1))); m.popup() }); frame.add_controller(c); }
        let all = Motion::new(&frame); all.set_pose(SHUT); all.set_visible(false);
        let bar = adw::Banner::new(""); bar.set_use_markup(false);
        // ---- how to stream
        let c = col(18, ""); c.set_margin_start(24); c.set_margin_end(24); c.set_margin_top(6); c.set_margin_bottom(24); let l = label(t("You choose a screen or a window in the next step. Nothing is sent until somebody watches."), ""); l.set_wrap(true); l.set_justify(gtk::Justification::Center); l.set_xalign(0.5); l.set_max_width_chars(46); c.append(&l);
        let old: Vec<u32> = std::fs::read_to_string(&keep).unwrap_or_default().split_whitespace().filter_map(|x| x.parse().ok()).collect(); let at = |i: usize, n: u32| old.get(i).copied().unwrap_or(0).min(n - 1); let list = gtk::ListBox::new(); list.set_selection_mode(gtk::SelectionMode::None); list.add_css_class("boxed-list"); c.append(&list);
        let heights = combo(t("Quality"), "", &[t("As it is"), "1440p", "1080p", "720p"]); heights.set_subtitle(t("Higher is sharper, and needs faster internet")); heights.set_selected(at(0, 4)); let rates = combo(t("Movement"), "", &["30 fps", "60 fps", "100 fps"]); rates.set_subtitle(t("60 for games, 30 is enough for text")); rates.set_selected(KEPT[at(1, 3) as usize]); let sounds = combo(t("Sound"), "", &[]); sounds.set_subtitle(t("The voices of the others are never sent back")); for r in [&heights, &rates, &sounds] { list.append(r) }
        let go = gtk::Button::with_label(t("Choose what to show")); go.add_css_class("suggested-action"); go.add_css_class("pill"); go.set_halign(gtk::Align::Center); c.append(&go); let sheet = dialog(t("Stream"), 480, &c);
        let s = Stage { all, frame: frame.clone(), pic, tag: tag.clone(), quality_tag, glass: vec![badge.upcast(), tag.upcast(), faces.clone().upcast(), glass.upcast()], mic, volume, quality, full, shut, pop, popped: RefCell::default(), menu, hush, away, my_face, faces, bar, viewer: Viewer::new(film), watching: Cell::new(None), wide: Cell::new(false), offer: Cell::new(None), caster: RefCell::default(), peek: RefCell::default(), watched: Cell::new(0), game: Cell::new(0), viewers: RefCell::default(), closed: RefCell::default(), awake: Cell::new(0), fps: Cell::new(0), turn: Cell::new(0), listing: Cell::new(0), idle: Cell::new(0), sheet, go, heights, rates, sounds, programs: RefCell::default(), keep, sound: RefCell::default() }; s.fill_sounds(vec![]); s.sounds.set_selected((old.get(2) == Some(&1)) as u32); s
    }
    /// The sheet lists every program that can be heard, also the quiet ones. What is chosen stays chosen.
    pub fn fill_sounds(&self, mut new: Vec<Program>) {
        let at = self.sounds.selected(); if at != gtk::INVALID_LIST_POSITION && at > 1 && let Some(p) = self.programs.borrow().get(at as usize - 2) && !new.iter().any(|n| n.name == p.name) { new.push(p.clone()) }
        let same = self.sounds.model().is_some_and(|m| m.n_items() as usize == new.len() + 2) && self.programs.borrow().iter().map(|p| &p.name).eq(new.iter().map(|p| &p.name)); let kept = (at > 1).then(|| self.programs.borrow().get(at as usize - 2).map(|p| p.name.clone())).flatten();
        if !same { let v: Vec<&str> = [t("Everything I hear"), t("No sound")].into_iter().chain(new.iter().map(|p| p.name.as_str())).collect(); self.sounds.set_model(Some(&gtk::StringList::new(&v))); self.sounds.set_selected(match kept { Some(k) => new.iter().position(|p| p.name == k).map_or(0, |i| i as u32 + 2), None => (at == 1) as u32 }) }
        self.programs.replace(new);
    }
    #[cfg(feature = "film")] pub fn set_rate(&self, fps: u32) { if let Some(i) = RATES.iter().position(|r| *r == fps) { self.rates.set_selected(i as u32) } }
    /// For tests: what the list says, and a choice by its name.
    #[cfg(feature = "film")] pub fn film_sounds(&self, pick: &str) -> String { let l = self.sounds.model().and_downcast::<gtk::StringList>().expect("a list"); let v: Vec<String> = (0..l.n_items()).filter_map(|i| l.string(i)).map(|s| s.to_string()).collect(); if let Some(i) = v.iter().position(|x| x == pick) { self.sounds.set_selected(i as u32) } format!("{} | {}", v.get(self.sounds.selected() as usize).cloned().unwrap_or_default(), v.join(", ")) }
    /// Height, pictures per second, and what is heard. Remembered for next time.
    pub fn chosen(&self) -> (u32, u32, Option<Whose>) { let (h, r, s) = (self.heights.selected(), self.rates.selected(), self.sounds.selected()); let _ = std::fs::write(&self.keep, format!("{h} {} {}", KEPT.iter().position(|k| *k == r).unwrap_or(0), (s == 1) as u8)); (HEIGHTS[h.min(3) as usize], RATES[r.min(2) as usize], match s { 0 => Some(Whose::All), 1 => None, n => Some(self.programs.borrow().get(n as usize - 2).cloned().map_or(Whose::All, Whose::Program)) }) }
    pub fn show(&self, m: &Motion, on: bool) { if on { m.set_visible(true); m.spring(Pose::REST, 0.84, 220.0); m.set_widget_name("in") } else { m.set_widget_name("out"); let x = m.clone(); m.ease(SHUT, 240, move || if x.widget_name() == "out" { x.set_visible(false) }) } }
    /// The buttons show while the mouse moves, and go away when it rests.
    pub fn wake(&self, me: &std::rc::Weak<impl HasStage + 'static>) { for g in &self.glass { g.add_css_class("seen") } self.frame.set_cursor(None); let n = self.awake.get() + 1; self.awake.set(n); let me = me.clone(); glib::timeout_add_local_once(Duration::from_millis(2600), move || if let Some(w) = me.upgrade() { let s = w.stage(); if s.awake.get() == n { for g in &s.glass { g.remove_css_class("seen") } if s.wide.get() { s.frame.set_cursor_from_name(Some("none")) } } }); }
    pub fn listen(&self, me: std::rc::Weak<impl HasStage + 'static>) { let c = gtk::EventControllerMotion::new(); let (m, last) = (me.clone(), Cell::new((0.0, 0.0))); c.connect_motion(move |_, x, y| if (x, y) != last.replace((x, y)) && let Some(w) = m.upgrade() { w.stage().wake(&m) }); self.frame.add_controller(c); let c = gtk::GestureClick::new(); let m = me.clone(); c.connect_pressed(move |_, n, _, _| if n == 2 && let Some(w) = m.upgrade() { w.wide(!w.stage().wide.get()) }); self.pic.add_controller(c); }
    /// The picture moves out into a window of its own, and back again.
    pub fn pop_out(&self, title: &str) -> adw::Window {
        let w = adw::Window::builder().title(title).default_width(960).default_height(560).build(); self.all.take(); self.all.set_visible(false); w.set_content(Some(&self.frame)); self.popped.replace(Some(w.clone())); self.pop.set_icon_name("view-restore-symbolic"); for (b, s) in [(&self.pop, t("Back into Alcove")), (&self.away, t("Back into Alcove"))] { b.set_tooltip_text(Some(s)) } self.away.set_label(t("Back into Alcove")); w
    }
    #[cfg(feature = "film")] pub fn frame_in(&self, w: &adw::Window) -> bool { self.frame.root().is_some_and(|r| r.upcast_ref::<gtk::Widget>() == w.upcast_ref::<gtk::Widget>()) }
    pub fn dock(&self) -> bool {
        let Some(w) = self.popped.take() else { return false }; w.set_content(gtk::Widget::NONE); self.all.put(&self.frame); self.pop.set_icon_name("window-new-symbolic"); self.pop.set_tooltip_text(Some(t("Watch in its own window"))); self.away.set_tooltip_text(None); self.away.set_label(t("Watch in its own window")); w.destroy(); true
    }
    pub fn frame_class(&self, on: bool) { if on { self.frame.add_css_class("full") } else { self.frame.remove_css_class("full"); self.frame.set_cursor(None) } self.full.set_icon_name(if on { "view-restore-symbolic" } else { "view-fullscreen-symbolic" }) }
    /// No screen saver in the middle of a film.
    pub fn hold(&self, win: &adw::ApplicationWindow, on: bool) { if let Some(a) = win.application() { let old = self.idle.replace(0); if old != 0 { a.uninhibit(old) } if on { self.idle.set(a.inhibit(Some(win), gtk::ApplicationInhibitFlags::IDLE, Some(t("Watching a stream")))) } } }
}
pub trait HasStage { fn stage(&self) -> &Stage; fn wide(self: &Rc<Self>, on: bool); }
