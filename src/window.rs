//! The window around the conversation: friends, channels, the call, the stream, settings.
//! The friend and the messages are made up until the real connection exists.
use crate::{chat::{Chat, ROOMS}, face::Face, kit::*, motion::{Motion, Pose}, words::{t, t1}};
use adw::prelude::*;
use gtk::{gdk, glib};
use std::{cell::Cell, rc::Rc, time::Duration};

const ROW: f64 = 38.0;
const COLORS: [(&str, &str); 5] = [("Blue", "#6f86ff"), ("Mint", "#35c79a"), ("Rose", "#f0709b"), ("Amber", "#f0a24a"), ("Violet", "#a77bf3")];

pub struct Alcove {
    pub win: adw::ApplicationWindow, pub chat: Rc<Chat>,
    pill: Motion, chans: Vec<gtk::Button>, news: Vec<Motion>, name: gtk::Label, title: Motion,
    stream: Motion, stage: gtk::Overlay, over: Vec<gtk::Widget>, watch: gtk::Button, talk: Motion, rail: Motion, side: Motion, people: Motion, top: Motion, open: Cell<bool>, folk: Cell<bool>,
    voice: Motion, line: Motion, calling: Cell<bool>, mine: Vec<Face>, theirs: Vec<Face>, mics: Vec<gtk::Button>, muted: Cell<bool>, deaf: Cell<bool>, ears: gtk::Button,
    room: Motion, pub sheet: Motion, pub invite: Motion, shade: Motion, tint: gtk::CssProvider,
}

impl Alcove {
    pub fn new(app: &adw::Application) -> Rc<Self> {
        let (you, friend) = (t("You"), t("Friend")); let chat = Chat::new(); let (mut mine, mut theirs) = (vec![], vec![]);
        // ---- friends, furthest to the left
        let rail = col(10, "rail"); rail.set_width_request(68);
        let one = |inner: &gtk::Widget, tip: &str, on: bool| { let o = gtk::Overlay::new(); let b = gtk::Button::new(); b.add_css_class("mate"); if on { b.add_css_class("on") } b.set_child(Some(inner)); b.set_tooltip_text(Some(tip)); b.set_halign(gtk::Align::Center); o.set_child(Some(&b));
            let p = row(0, if on { "tab on" } else { "tab" }); p.set_halign(gtk::Align::Start); p.set_valign(gtk::Align::Center); p.set_can_target(false); o.add_overlay(&p); (o, b) };
        let space = gtk::WindowHandle::new(); space.set_height_request(6); rail.append(&space);
        rail.append(&one({ let l = label("F", "mateletter"); l.set_xalign(0.5); l }.upcast_ref(), friend, true).0);
        let (o, plus) = one(gtk::Image::from_icon_name("list-add-symbolic").upcast_ref(), t("Add a friend"), false); plus.add_css_class("plus"); rail.append(&o);
        let rail = Motion::new(&rail).sideways();
        // ---- channels
        let side = col(0, "side"); side.set_width_request(238);
        let head = row(9, ""); head.set_margin_start(18); head.set_height_request(54); head.append(&label(friend, "title"));
        let dot = row(0, "dot"); dot.set_valign(gtk::Align::Center); head.append(&dot); head.append(&label(t("Connected"), "quiet")); let grip = gtk::WindowHandle::new(); grip.set_child(Some(&head)); side.append(&grip);
        side.append(&label(t("Text"), "heading"));
        let pill = Motion::new(&{ let b = row(0, "pill"); b.set_height_request(ROW as i32 - 4); b }); pill.set_valign(gtk::Align::Start); pill.set_margin_top(2);
        let rows = col(0, ""); let (mut chans, mut news) = (vec![], vec![]);
        for c in ROOMS {
            let b = gtk::Button::new(); b.add_css_class("chan"); b.set_height_request(ROW as i32); let r = row(9, ""); r.append(&label("#", "hash")); r.append(&label(t(c), ""));
            let n = Motion::new(&row(0, "new")); n.set_valign(gtk::Align::Center); n.set_halign(gtk::Align::End); n.set_hexpand(true); if c != "games" { n.set_pose(GONE) } r.append(&n); b.set_child(Some(&r)); rows.append(&b); chans.push(b); news.push(n);
        }
        let menu = gtk::Overlay::new(); menu.set_child(Some(&pill)); menu.add_overlay(&rows); menu.set_measure_overlay(&rows, true); menu.set_margin_start(10); menu.set_margin_end(10); side.append(&menu);
        side.append(&label(t("Voice"), "heading"));
        let lounge = gtk::Button::new(); lounge.add_css_class("chan"); lounge.set_height_request(ROW as i32); lounge.set_margin_start(10); lounge.set_margin_end(10); let r = row(9, ""); r.append(&gtk::Image::from_icon_name("audio-volume-high-symbolic")); r.append(&label(t("Lounge"), "")); lounge.set_child(Some(&r)); lounge.set_tooltip_text(Some(t("Join"))); side.append(&lounge);
        let watch = gtk::Button::with_label(t("Watch")); watch.add_css_class("watch"); watch.set_valign(gtk::Align::Center); watch.set_hexpand(true); watch.set_halign(gtk::Align::End);
        let person = |f: &Face, n: &str| { let r = row(10, "talker"); r.append(f); r.append(&label(n, "")); r };
        let f = Face::new(26, friend, FRIEND); let r = person(&f, friend); theirs.push(f); let l = label("LIVE", "live"); l.set_valign(gtk::Align::Center); r.append(&l); r.append(&watch); side.append(&r);
        let f = Face::new(26, you, ME); let r = person(&f, you); mine.push(f); let voice = Motion::new(&r); side.append(&voice);
        let space = row(0, ""); space.set_vexpand(true); side.append(&space);
        let note = label(t("Preview: the friend is made up, and nothing is sent yet"), "note"); note.set_wrap(true); note.set_margin_start(18); note.set_margin_end(14); side.append(&note);
        // the call and yourself share one card, like a little remote control
        let card = col(0, "me"); let lr = row(10, "line"); let sig = row(0, "dot"); sig.set_valign(gtk::Align::Center); lr.append(&sig); let lv = col(0, ""); lv.set_hexpand(true); lv.append(&label(t("In voice"), "callname")); lv.append(&label(&format!("{} · 24 ms", t("Lounge")), "quiet")); lr.append(&lv);
        let share = icon("video-display-symbolic", t("Share your screen")); lr.append(&share); let hang = icon("call-stop-symbolic", t("Leave")); hang.add_css_class("hang"); lr.append(&hang); let line = Motion::new(&lr); card.append(&line);
        let me = row(9, ""); let f = Face::new(32, you, ME); me.append(&f); mine.push(f); let mv = col(0, ""); mv.set_hexpand(true); mv.append(&label(you, "who")); mv.append(&label(t("Online"), "quiet")); me.append(&mv);
        let mic = icon("audio-input-microphone-symbolic", t("Mute")); me.append(&mic); let ears = icon("audio-headphones-symbolic", t("Turn off all sound")); me.append(&ears); let cog = icon("emblem-system-symbolic", t("Settings")); me.append(&cog); card.append(&me); side.append(&card);
        let side = Motion::new(&side).sideways();
        // ---- the bar above
        let bar = row(12, "headbar"); let name = label("", "name"); let title = Motion::new(&name); bar.append(&title);
        let lock = row(6, "lock"); lock.append(&gtk::Image::from_icon_name("changes-prevent-symbolic")); lock.append(&label(t("Encrypted"), "")); lock.set_valign(gtk::Align::Center); lock.set_tooltip_text(Some(t("Only the two of you can read this"))); lock.set_hexpand(true); lock.set_halign(gtk::Align::Start); bar.append(&lock);
        let who = icon("system-users-symbolic", t("People")); bar.append(&who); bar.append(&gtk::WindowControls::new(gtk::PackType::End)); let grip = gtk::WindowHandle::new(); grip.set_child(Some(&bar)); let top = Motion::new(&grip);
        // ---- the stream
        let stage = gtk::Overlay::new(); stage.add_css_class("stream"); stage.set_overflow(gtk::Overflow::Hidden); stage.set_size_request(-1, 150);
        let pic = gtk::Picture::new(); pic.set_content_fit(gtk::ContentFit::Contain); pic.set_can_shrink(true); pic.set_paintable(Some(&picture())); pic.set_vexpand(true); stage.set_child(Some(&pic));
        let tag = label(&format!("{} · 1440p · 60 fps", t1("{} is streaming", friend)), "tag over"); tag.set_halign(gtk::Align::Start); tag.set_valign(gtk::Align::Start); tag.set_margin_start(14); tag.set_margin_top(14); stage.add_overlay(&tag);
        let tiles = row(8, "glass faces"); tiles.set_halign(gtk::Align::End); tiles.set_valign(gtk::Align::Start); tiles.set_margin_end(14); tiles.set_margin_top(14); let a = Face::new(30, friend, FRIEND); let b = Face::new(30, you, ME); tiles.append(&a); tiles.append(&b); theirs.push(a); mine.push(b); stage.add_overlay(&tiles);
        let glass = row(4, "glass over"); glass.set_halign(gtk::Align::Center); glass.set_valign(gtk::Align::End); glass.set_margin_bottom(14);
        let mic2 = icon("audio-input-microphone-symbolic", t("Mute")); glass.append(&mic2); glass.append(&gtk::Image::builder().icon_name("audio-volume-high-symbolic").margin_start(8).build()); let vol = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0); vol.set_value(80.0); vol.set_draw_value(false); vol.set_tooltip_text(Some(t("Volume"))); glass.append(&vol);
        let q = gtk::DropDown::from_strings(&[t("Native"), "1440p", "1080p", "720p"]); q.set_tooltip_text(Some(t("Quality"))); q.set_valign(gtk::Align::Center); glass.append(&q);
        let full = icon("view-fullscreen-symbolic", t("Full screen")); glass.append(&full); let stop = icon("window-close-symbolic", t("Stop watching")); stop.add_css_class("leave"); glass.append(&stop); stage.add_overlay(&glass);
        let stream = Motion::new(&stage); stream.set_pose(Pose { open: 0.0, scale: 0.92, alpha: 0.0, ..Pose::REST }); stream.set_visible(false);
        let talk = Motion::new(&chat.all); talk.set_vexpand(true); let mid = col(0, ""); mid.set_hexpand(true); mid.append(&top); mid.append(&stream); mid.append(&talk);
        // ---- who is here
        let folk = col(0, "people"); let h = label(&format!("{} · 2", t("Online")), "heading"); folk.append(&h);
        for (n, c, s) in [(friend, FRIEND, t("Streaming")), (you, ME, t("In voice"))] {
            let r = row(11, "person"); let f = Face::new(34, n, c); r.append(&f); if n == you { mine.push(f) } else { theirs.push(f) } let v = col(0, ""); v.append(&label(n, "who")); v.append(&label(s, "quiet")); r.append(&v); folk.append(&r);
        }
        let people = Motion::new(&folk).sideways();
        let all = row(0, "room"); all.append(&rail); all.append(&side); all.append(&mid); all.append(&people); let room = Motion::new(&all);
        // ---- on top: settings and adding a friend
        let (sheet, colors, still, shut) = settings(); let (invite, close) = invite();
        let shade = Motion::new(&row(0, "shade")); shade.set_pose(Pose { alpha: 0.0, ..Pose::REST }); shade.set_can_target(false);
        let top_of = gtk::Overlay::new(); top_of.set_child(Some(&room)); top_of.add_overlay(&shade); for m in [&sheet, &invite] { m.set_pose(HIGH); m.set_can_target(false); m.set_visible(false); top_of.add_overlay(m) }
        let win = adw::ApplicationWindow::builder().application(app).title("Alcove").default_width(1280).default_height(820).width_request(640).height_request(480).content(&top_of).build(); win.add_css_class("alcove");
        let tint = gtk::CssProvider::new(); gtk::style_context_add_provider_for_display(&gdk::Display::default().expect("a screen"), &tint, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION - 1);

        let w = Rc::new(Alcove { win, chat, pill, chans, news, name, title, stream, stage, over: vec![tag.upcast(), glass.upcast(), tiles.upcast()], watch, talk, rail, side, people, top, open: Cell::new(false), folk: Cell::new(true),
            voice, line, calling: Cell::new(true), mine, theirs, mics: vec![mic, mic2], muted: Cell::new(false), deaf: Cell::new(false), ears, room, sheet, invite, shade, tint });
        w.color(0); w.mark(0);
        let on = |b: &gtk::Button, f: fn(&Rc<Self>)| { let w = Rc::downgrade(&w); b.connect_clicked(move |_| if let Some(w) = w.upgrade() { f(&w) }); };
        for (i, b) in w.chans.iter().enumerate() { let x = Rc::downgrade(&w); b.connect_clicked(move |_| if let Some(w) = x.upgrade() { w.go(i) }); }
        on(&w.watch, |w| w.look(!w.open.get())); on(&stop, |w| { if w.win.is_fullscreen() { w.wide(false) } w.look(false) }); on(&full, |w| w.wide(!w.win.is_fullscreen()));
        on(&who, |w| { w.folk.set(!w.folk.get()); w.fold(&w.people, w.folk.get(), 26.0) }); for m in &w.mics { on(m, Self::mute) } on(&w.ears, |w| { let d = !w.deaf.get(); w.deaf.set(d); if d { w.ears.add_css_class("off"); w.theirs.iter().for_each(|f| f.voice(0.0)) } else { w.ears.remove_css_class("off") } });
        on(&hang, |w| w.call(false)); on(&lounge, |w| w.call(true)); on(&cog, |w| w.lift(&w.sheet, true)); on(&shut, |w| w.lift(&w.sheet, false)); on(&plus, |w| w.lift(&w.invite, true)); on(&close, |w| w.lift(&w.invite, false));
        for (i, b) in colors.iter().enumerate() { let (x, all) = (Rc::downgrade(&w), colors.clone()); b.connect_clicked(move |b| if let Some(w) = x.upgrade() { all.iter().for_each(|o| o.remove_css_class("on")); b.add_css_class("on"); w.color(i) }); }
        still.connect_active_notify(|s| if let Some(g) = gtk::Settings::default() { g.set_gtk_enable_animations(!s.is_active()) });
        let k = gtk::EventControllerKey::new(); let x = Rc::downgrade(&w); k.set_propagation_phase(gtk::PropagationPhase::Capture);
        k.connect_key_pressed(move |_, key, _, m| { let Some(w) = x.upgrade() else { return glib::Propagation::Proceed }; let (ctrl, alt) = (m.contains(gdk::ModifierType::CONTROL_MASK), m.contains(gdk::ModifierType::ALT_MASK));
            match key { gdk::Key::Escape if w.sheet.is_visible() || w.invite.is_visible() => { w.lift(&w.sheet, false); w.lift(&w.invite, false) } gdk::Key::Escape if w.win.is_fullscreen() => w.wide(false),
                gdk::Key::comma if ctrl => w.lift(&w.sheet, true), gdk::Key::Down if alt => w.go((w.chat.at() + 1) % 3), gdk::Key::Up if alt => w.go((w.chat.at() + 2) % 3), gdk::Key::M | gdk::Key::m if ctrl => w.mute(), _ => return glib::Propagation::Proceed } glib::Propagation::Stop });
        w.win.add_controller(k);
        let m = gtk::EventControllerMotion::new(); let (a, b, z) = (w.over.clone(), w.over.clone(), w.over.clone());
        m.connect_enter(move |_, _, _| a.iter().for_each(|o| o.add_css_class("seen"))); m.connect_motion(move |_, _, _| z.iter().for_each(|o| o.add_css_class("seen"))); m.connect_leave(move |_| b.iter().for_each(|o| o.remove_css_class("seen"))); w.stage.add_controller(m);
        let x = Rc::downgrade(&w); let _ = w.chat.on_news.replace(Box::new(move |c| if let Some(w) = x.upgrade() { w.news[c].spring(Pose::REST, 0.45, 400.0) }));
        // the parts of the window arrive one after another
        for (i, (m, x, y)) in [(&w.rail, -30.0, 0.0), (&w.side, -26.0, 0.0), (&w.top, 0.0, -14.0), (&w.talk, 0.0, 22.0), (&w.people, 26.0, 0.0)].into_iter().enumerate() { m.set_pose(Pose { x, y, alpha: 0.0, ..Pose::REST }); let m = m.clone(); glib::timeout_add_local_once(Duration::from_millis(60 + 70 * i as u64), move || m.spring(Pose::REST, 0.85, 170.0)); }
        w.chatter(); let c = w.chat.clone(); glib::idle_add_local_once(move || { c.text.grab_focus(); }); w
    }

    fn mark(&self, to: usize) { for (i, b) in self.chans.iter().enumerate() { if i == to { b.add_css_class("on") } else { b.remove_css_class("on") } } self.name.set_text(&format!("# {}", t(ROOMS[to]))); if self.news[to].pose() != GONE { self.news[to].ease(GONE, 160, || ()) } }
    pub fn go(self: &Rc<Self>, to: usize) {
        if self.chat.at() == to { return } self.chat.go(to); self.mark(to); self.pill.spring(Pose { y: to as f64 * ROW, ..Pose::REST }, 0.7, 380.0); self.title.set_pose(Pose { y: 8.0, alpha: 0.0, ..Pose::REST }); self.title.spring(Pose::REST, 0.8, 320.0);
    }
    fn fold(&self, m: &Motion, open: bool, dx: f64) { m.spring(if open { Pose::REST } else { Pose { open: 0.0, x: dx, alpha: 0.0, ..Pose::REST } }, 1.0, 260.0) }
    pub fn look(self: &Rc<Self>, on: bool) {
        self.open.set(on); self.watch.set_label(t(if on { "Stop" } else { "Watch" })); if on && !self.calling.get() { self.call(true) }
        if on { self.stream.set_visible(true); self.stream.spring(Pose::REST, 0.84, 210.0) } else { let w = Rc::downgrade(self); self.stream.ease(Pose { open: 0.0, scale: 0.92, alpha: 0.0, ..Pose::REST }, 280, move || if let Some(w) = w.upgrade() && !w.open.get() { w.stream.set_visible(false) }) }
    }
    /// Full screen: everything around the stream folds away.
    pub fn wide(self: &Rc<Self>, on: bool) {
        if std::env::var_os("ALCOVE_FILM").is_none() { if on { self.win.fullscreen() } else { self.win.unfullscreen() } } if on { self.stage.add_css_class("full") } else { self.stage.remove_css_class("full") }
        self.fold(&self.rail, !on, -30.0); self.fold(&self.side, !on, -40.0); self.fold(&self.people, !on && self.folk.get(), 40.0); let to = if on { Pose { open: 0.0, alpha: 0.0, ..Pose::REST } } else { Pose::REST }; self.top.spring(to, 1.0, 260.0); self.talk.spring(to, 1.0, 260.0); self.stream.set_vexpand(on); self.talk.set_vexpand(!on);
    }
    pub fn call(self: &Rc<Self>, on: bool) { self.calling.set(on); if !on { if self.open.get() { self.look(false) } self.mine.iter().for_each(|f| f.voice(0.0)) } let to = if on { Pose::REST } else { Pose { open: 0.0, y: 10.0, alpha: 0.0, scale: 0.96, x: 0.0 } }; self.line.spring(to, 0.78, 300.0); self.voice.spring(to, 0.78, 300.0) }
    fn mute(self: &Rc<Self>) { let m = !self.muted.get(); self.muted.set(m); if m { self.mine.iter().for_each(|f| f.voice(0.0)) } for b in &self.mics { if m { b.add_css_class("off") } else { b.remove_css_class("off") } b.set_icon_name(if m { "microphone-disabled-symbolic" } else { "audio-input-microphone-symbolic" }); b.set_tooltip_text(Some(t(if m { "Unmute" } else { "Mute" }))) } }
    /// A sheet comes forward and the room behind it takes a small step back.
    pub fn lift(self: &Rc<Self>, m: &Motion, on: bool) {
        if !on && !m.is_visible() { return } m.set_can_target(on); self.shade.set_can_target(on); self.room.spring(if on { Pose { scale: 0.955, ..Pose::REST } } else { Pose::REST }, 0.9, 260.0); self.shade.spring(Pose { alpha: on as u8 as f64, ..Pose::REST }, 1.0, 260.0);
        if on { m.set_visible(true); m.spring(Pose::REST, 0.8, 300.0) } else { let x = m.clone(); m.ease(HIGH, 170, move || if !x.can_target() { x.set_visible(false) }); self.chat.text.grab_focus(); }
    }
    pub fn color(&self, i: usize) { self.tint.load_from_string(&format!("@define-color alcove {};", COLORS[i].1)) }

    /// Two made-up voices taking turns, so the rings have something to follow.
    fn chatter(self: &Rc<Self>) {
        let (w, n) = (Rc::downgrade(self), Cell::new(0u32));
        glib::timeout_add_local(Duration::from_millis(90), move || { let Some(w) = w.upgrade() else { return glib::ControlFlow::Break }; let i = n.get(); n.set(i + 1); let s = i % 150;
            let wave = |k: f64| { let x = i as f64; (0.55 + 0.3 * (x * k).sin() + 0.2 * (x * k * 2.7).sin()).clamp(0.12, 1.0) }; if !w.calling.get() { return glib::ControlFlow::Continue }
            let l = if (10..70).contains(&s) && s % 23 < 19 && !w.deaf.get() { wave(0.9) } else { 0.0 }; w.theirs.iter().filter(|f| f.is_mapped()).for_each(|f| f.voice(l)); let l = if (82..125).contains(&s) && s % 17 < 14 && !w.muted.get() { wave(1.1) } else { 0.0 }; w.mine.iter().filter(|f| f.is_mapped()).for_each(|f| f.voice(l)); glib::ControlFlow::Continue });
    }
}
const GONE: Pose = Pose { open: 1.0, x: 0.0, y: 0.0, scale: 0.2, alpha: 0.0 };
const HIGH: Pose = Pose { open: 1.0, x: 0.0, y: 20.0, scale: 1.07, alpha: 0.0 };

fn head(title: &str) -> (gtk::Box, gtk::Button) { let r = row(0, ""); let l = label(title, "bigtitle"); l.set_hexpand(true); r.append(&l); let b = icon("window-close-symbolic", t("Close")); r.append(&b); (r, b) }
fn choice(title: &str, sub: &str, w: &impl IsA<gtk::Widget>) -> gtk::Box { let r = row(14, "choice"); let v = col(1, ""); v.set_hexpand(true); v.append(&label(title, "who")); let s = label(sub, "quiet"); s.set_wrap(true); v.append(&s); r.append(&v); w.as_ref().set_valign(gtk::Align::Center); r.append(w); r }
fn settings() -> (Motion, Vec<gtk::Button>, gtk::Switch, gtk::Button) {
    let c = col(10, "sheet"); c.set_width_request(520); let (h, b) = head(t("Settings")); c.append(&h);
    let r = row(9, ""); let mut colors = vec![]; for (i, (n, x)) in COLORS.iter().enumerate() { let b = gtk::Button::new(); b.add_css_class("color"); b.set_tooltip_text(Some(t(n))); if i == 0 { b.add_css_class("on") } let p = gtk::CssProvider::new(); p.load_from_string(&format!(".c{i} {{ background: {x}; }}")); gtk::style_context_add_provider_for_display(&gdk::Display::default().expect("a screen"), &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1); b.add_css_class(&format!("c{i}")); r.append(&b); colors.push(b) }
    c.append(&choice(t("Colour"), t("For buttons and what is chosen"), &r)); let still = gtk::Switch::new(); c.append(&choice(t("Keep still"), t("No animations"), &still));
    let noise = gtk::Switch::builder().active(true).build(); c.append(&choice(t("Remove noise"), t("Takes away fans and keyboards from your microphone"), &noise));
    let v = gtk::Label::new(Some("✓")); v.add_css_class("yes"); c.append(&choice(t("Links"), t("Always only text. No previews, and nothing is contacted until you click"), &v));
    let m = Motion::new(&c); m.set_halign(gtk::Align::Center); m.set_valign(gtk::Align::Center); (m, colors, still, b)
}
fn invite() -> (Motion, gtk::Button) {
    let c = col(12, "sheet"); c.set_width_request(460); let (h, b) = head(t("Add a friend")); c.append(&h); let l = label(t("Send this code to your friend. You only need it once."), "quiet"); l.set_wrap(true); c.append(&l);
    let r = row(8, "code"); let k = label("alcove-7F3K-PLUM-29XD", "mono"); k.set_hexpand(true); k.set_selectable(true); r.append(&k); let copy = icon("edit-copy-symbolic", t("Copy")); r.append(&copy);
    copy.connect_clicked(|b| { b.clipboard().set_text("alcove-7F3K-PLUM-29XD"); b.set_icon_name("object-select-symbolic"); b.add_css_class("done"); let b = b.clone(); glib::timeout_add_local_once(Duration::from_millis(1400), move || { b.set_icon_name("edit-copy-symbolic"); b.remove_css_class("done") }); }); c.append(&r);
    c.append(&label(t("Or paste the code you got"), "quiet")); let e = gtk::Entry::builder().placeholder_text("alcove-…").build(); c.append(&e); let m = Motion::new(&c); m.set_halign(gtk::Align::Center); m.set_valign(gtk::Align::Center); (m, b)
}

/// What the made-up friend is streaming.
fn picture() -> gdk::Paintable {
    if let Some(p) = std::env::var_os("ALCOVE_PICTURE").and_then(|f| gdk::Texture::from_filename(f).ok()) { return p.upcast() }
    let s = gtk::Snapshot::new(); let r = gtk::graphene::Rect::new(0.0, 0.0, 1600.0, 900.0); let c = |a: f32, b: f32, d: f32| gdk::RGBA::new(a, b, d, 1.0);
    s.append_linear_gradient(&r, &gtk::graphene::Point::new(0.0, 0.0), &gtk::graphene::Point::new(1600.0, 900.0), &[gtk::gsk::ColorStop::new(0.0, c(0.2, 0.16, 0.5)), gtk::gsk::ColorStop::new(0.55, c(0.75, 0.33, 0.5)), gtk::gsk::ColorStop::new(1.0, c(1.0, 0.65, 0.42))]); s.to_paintable(None).expect("a picture")
}
