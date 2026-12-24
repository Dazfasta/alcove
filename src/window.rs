//! The window around the conversation: the friend, the channels, the code, settings.
use crate::{chat::{Chat, ROOMS}, face::Face, kit::*, motion::{Motion, Pose}, words::{t, t1}};
use adw::prelude::*;
use alcove_core::{keys::Code, link::Step, node::{Do, News, Node, Options}};
use gtk::{gdk, gio, glib};
use std::{cell::{Cell, RefCell}, rc::Rc, time::Duration};

const ROW: f64 = 38.0;
const COLORS: [(&str, &str); 5] = [("Blue", "#6f86ff"), ("Mint", "#35c79a"), ("Rose", "#f0709b"), ("Amber", "#f0a24a"), ("Violet", "#a77bf3")];
const GONE: Pose = Pose { open: 1.0, x: 0.0, y: 0.0, scale: 0.2, alpha: 0.0 };
const HIGH: Pose = Pose { open: 1.0, x: 0.0, y: 20.0, scale: 1.07, alpha: 0.0 };

/// The pages of "add a friend".
pub struct Meet { all: Motion, pages: gtk::Stack, name: gtk::Entry, code: gtk::Label, copy: gtk::Button, paste: gtk::Entry, wrong: gtk::Label, step: gtk::Label, number: gtk::Label, about: gtk::Label, shut: gtk::Button }
pub struct Alcove {
    pub win: adw::ApplicationWindow, pub chat: Rc<Chat>, node: RefCell<Option<Node>>, tell: crate::chat::Tell,
    pill: Motion, chans: Vec<gtk::Button>, news: Vec<Motion>, name: gtk::Label, title: Motion, talk: Motion, empty: Motion, who: gtk::Button, rail: Motion, side: Motion, people: Motion, top: Motion, folk: Cell<bool>,
    dot: gtk::Box, state: gtk::Label, lock: gtk::Button, lock_text: gtk::Label, friend_name: gtk::Label, mate: gtk::Overlay, mate_letter: gtk::Label, me_faces: Vec<Face>, me_names: Vec<gtk::Label>, their_face: Face, their_name: gtk::Label, their_state: gtk::Label, their_row: gtk::Box,
    room: Motion, sheet: Motion, meet: Meet, shade: Motion, tint: gtk::CssProvider, colors: Vec<gtk::Button>, set_name: gtk::Entry, seen: gtk::Label, vault: gtk::Label, forget: gtk::Button,
    friend: RefCell<Option<(String, String, bool)>>, me: RefCell<String>, new_one: Cell<bool>, online: Cell<bool>, broken: adw::Banner, waiting: Cell<Option<bool>>, begin: gtk::Button, wait_note: gtk::Box,
}

impl Alcove {
    pub fn new(app: &adw::Application, home: std::path::PathBuf, keyring: bool, setup: fn() -> alcove_core::link::Setup) -> Rc<Self> {
        let size_file = home.join("window"); let node = Node::start(Options { dir: home, keyring, setup }); let (tell, hear) = (node.tell.clone(), node.hear.clone()); let chat = Chat::new(tell.clone()); let (mut me_faces, mut me_names) = (vec![], vec![]);
        // ---- friends, furthest to the left
        let rail = col(10, "rail"); rail.set_width_request(68);
        let one = |inner: &gtk::Widget, on: bool| { let o = gtk::Overlay::new(); let b = gtk::Button::new(); b.add_css_class("mate"); if on { b.add_css_class("on") } b.set_child(Some(inner)); b.set_halign(gtk::Align::Center); o.set_child(Some(&b)); let p = row(0, if on { "tab on" } else { "tab" }); p.set_halign(gtk::Align::Start); p.set_valign(gtk::Align::Center); p.set_can_target(false); o.add_overlay(&p); (o, b) };
        let space = gtk::WindowHandle::new(); space.set_height_request(6); rail.append(&space); let mate_letter = label("", "mateletter"); mate_letter.set_xalign(0.5); let (mate, _) = one(mate_letter.upcast_ref(), true); rail.append(&mate);
        let (plus_o, plus) = one(gtk::Image::from_icon_name("list-add-symbolic").upcast_ref(), false); plus.add_css_class("plus"); plus.set_tooltip_text(Some(t("Add a friend"))); rail.append(&plus_o); let rail = Motion::new(&rail).sideways();
        // ---- channels
        let side = col(0, "side"); side.set_width_request(238); let head = col(0, ""); head.set_margin_start(18); head.set_margin_end(10); head.set_height_request(62); head.set_valign(gtk::Align::Center); let friend_name = label("Alcove", "title"); friend_name.set_ellipsize(gtk::pango::EllipsizeMode::End); friend_name.set_margin_top(12); head.append(&friend_name);
        let sr = row(8, ""); let dot = row(0, "dot"); dot.set_valign(gtk::Align::Center); sr.append(&dot); let state = label("", "quiet"); state.set_ellipsize(gtk::pango::EllipsizeMode::End); sr.append(&state); head.append(&sr); let grip = gtk::WindowHandle::new(); grip.set_child(Some(&head)); side.append(&grip);
        side.append(&label(t("Channels"), "heading")); let pill = Motion::new(&{ let b = row(0, "pill"); b.set_height_request(ROW as i32 - 4); b }); pill.set_valign(gtk::Align::Start); pill.set_margin_top(2);
        let rows = col(0, ""); let (mut chans, mut news) = (vec![], vec![]);
        for c in ROOMS { let b = gtk::Button::new(); b.add_css_class("chan"); b.set_height_request(ROW as i32); let r = row(9, ""); r.append(&label("#", "hash")); r.append(&label(t(c), "")); let n = Motion::new(&row(0, "new")); n.set_valign(gtk::Align::Center); n.set_halign(gtk::Align::End); n.set_hexpand(true); n.set_pose(GONE); r.append(&n); b.set_child(Some(&r)); rows.append(&b); chans.push(b); news.push(n); }
        let menu = gtk::Overlay::new(); menu.set_child(Some(&pill)); menu.add_overlay(&rows); menu.set_measure_overlay(&rows, true); menu.set_margin_start(10); menu.set_margin_end(10); side.append(&menu); let space = row(0, ""); space.set_vexpand(true); side.append(&space);
        let me = row(10, "me"); let f = Face::new(32, "", ME); me.append(&f); me_faces.push(f); let l = label("", "who"); l.set_hexpand(true); l.set_ellipsize(gtk::pango::EllipsizeMode::End); me.append(&l); me_names.push(l); let cog = icon("emblem-system-symbolic", t("Settings")); me.append(&cog); side.append(&me); let side = Motion::new(&side).sideways();
        // ---- the bar above
        let bar = row(12, "headbar"); let name = label("", "name"); let title = Motion::new(&name); bar.append(&title); let lock = gtk::Button::new(); lock.add_css_class("lock"); let lr = row(6, ""); lr.append(&gtk::Image::from_icon_name("changes-prevent-symbolic")); let lock_text = label(t("Encrypted"), ""); lr.append(&lock_text); lock.set_child(Some(&lr)); lock.set_valign(gtk::Align::Center); bar.append(&lock); let gap = row(0, ""); gap.set_hexpand(true); bar.append(&gap);
        let who = icon("system-users-symbolic", t("People")); bar.append(&who); bar.append(&gtk::WindowControls::new(gtk::PackType::End)); let grip = gtk::WindowHandle::new(); grip.set_child(Some(&bar)); let top = Motion::new(&grip);
        let broken = adw::Banner::new(""); let talk = Motion::new(&chat.all); talk.set_vexpand(true);
        // ---- before there is a friend
        let e = col(10, "empty"); e.set_halign(gtk::Align::Center); e.set_valign(gtk::Align::Center); e.append(&gtk::Image::builder().icon_name("io.github.dazfasta.Alcove").pixel_size(112).build()); let l = label(t("A private place for two"), "bigtitle"); l.set_halign(gtk::Align::Center); e.append(&l); let l = label(t("No server, no account, no ads, no previews. Only you and your friend can read what you write."), "quiet"); l.set_wrap(true); l.set_justify(gtk::Justification::Center); l.set_xalign(0.5); l.set_max_width_chars(46); e.append(&l); let begin = gtk::Button::with_label(t("Add a friend")); begin.add_css_class("main"); begin.set_halign(gtk::Align::Center); begin.set_margin_top(10); e.append(&begin); let wait_note = row(10, ""); wait_note.set_halign(gtk::Align::Center); let d = row(0, "dot seeking"); d.set_valign(gtk::Align::Center); wait_note.append(&d); wait_note.append(&label(t("Waiting for your friend"), "who")); e.append(&wait_note); let empty = Motion::new(&e); empty.set_vexpand(true); empty.set_visible(false);
        let mid = col(0, ""); mid.set_hexpand(true); mid.append(&top); mid.append(&broken); mid.append(&empty); mid.append(&talk);
        // ---- who is here
        let folk = col(0, "people"); folk.append(&label(t("People"), "heading")); let person = |c| { let r = row(11, "person"); let f = Face::new(34, "", c); r.append(&f); let v = col(0, ""); let n = label("", "who"); n.set_ellipsize(gtk::pango::EllipsizeMode::End); v.append(&n); let s = label("", "quiet"); v.append(&s); r.append(&v); (r, f, n, s) };
        let (their_row, their_face, their_name, their_state) = person(FRIEND); folk.append(&their_row); let (r, f, n, s) = person(ME); s.set_text(t("You")); me_faces.push(f); me_names.push(n); folk.append(&r); let people = Motion::new(&folk).sideways();
        let all = row(0, "room"); all.append(&rail); all.append(&side); all.append(&mid); all.append(&people); let room = Motion::new(&all);
        // ---- on top
        let (sheet, colors, still, shut, set_name, seen, vault, forget) = settings(); let meet = meet(&tell); let shade = Motion::new(&row(0, "shade")); shade.set_pose(Pose { alpha: 0.0, ..Pose::REST }); shade.set_can_target(false);
        let top_of = gtk::Overlay::new(); top_of.set_child(Some(&room)); top_of.add_overlay(&shade); for m in [&sheet, &meet.all] { m.set_pose(HIGH); m.set_can_target(false); m.set_visible(false); top_of.add_overlay(m) }
        let win = adw::ApplicationWindow::builder().application(app).title("Alcove").default_width(1180).default_height(780).width_request(640).height_request(480).content(&top_of).build(); win.add_css_class("alcove");
        let tint = gtk::CssProvider::new(); gtk::style_context_add_provider_for_display(&gdk::Display::default().expect("a screen"), &tint, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION - 1);

        let w = Rc::new(Alcove { win, chat, node: Some(node).into(), tell, pill, chans, news, name, title, talk, empty, who, rail, side, people, top, folk: Cell::new(true), dot, state, lock, lock_text, friend_name, mate, mate_letter, me_faces, me_names, their_face, their_name, their_state, their_row, room, sheet, meet, shade, tint, colors, set_name, seen, vault, forget, friend: RefCell::default(), me: RefCell::default(), new_one: Cell::new(false), online: Cell::new(false), broken, waiting: Cell::new(None), begin, wait_note });
        // the window opens as big as it was last time
        let old: Vec<i32> = std::fs::read_to_string(&size_file).unwrap_or_default().split_whitespace().filter_map(|x| x.parse().ok()).collect(); if let [a, b, max] = old[..] { w.win.set_default_size(a.clamp(640, 16000), b.clamp(480, 16000)); if max == 1 { w.win.maximize() } }
        w.color(0); w.mark(0); let on = |b: &gtk::Button, f: fn(&Rc<Self>)| { let w = Rc::downgrade(&w); b.connect_clicked(move |_| if let Some(w) = w.upgrade() { f(&w) }); };
        for (i, b) in w.chans.iter().enumerate() { let x = Rc::downgrade(&w); b.connect_clicked(move |_| if let Some(w) = x.upgrade() { w.go(i) }); }
        on(&w.who, |w| { w.folk.set(!w.folk.get()); w.people.spring(if w.folk.get() { Pose::REST } else { Pose { open: 0.0, x: 26.0, alpha: 0.0, ..Pose::REST } }, 1.0, 260.0) }); on(&cog, |w| w.lift(&w.sheet, true)); on(&shut, |w| w.close_sheets()); on(&plus, Self::add_friend); on(&w.begin, Self::add_friend); on(&w.meet.shut, |w| w.close_sheets()); on(&w.lock, |w| if w.friend.borrow().is_some() { w.meet.pages.set_visible_child_name("number"); w.lift(&w.meet.all, true) });
        for (i, b) in w.colors.iter().enumerate() { let x = Rc::downgrade(&w); b.connect_clicked(move |_| if let Some(w) = x.upgrade() { w.color(i); let _ = w.tell.send(Do::Color(i as u8)); }); }
        still.connect_active_notify(|s| if let Some(g) = gtk::Settings::default() { g.set_gtk_enable_animations(!s.is_active()) });
        let x = Rc::downgrade(&w); w.set_name.connect_apply_or_leave(move |n| if let Some(w) = x.upgrade() { w.rename(&n) });
        let (x, sure) = (Rc::downgrade(&w), Cell::new(false)); w.forget.connect_clicked(move |b| if !sure.replace(true) { b.set_label(t("Really? The whole conversation is deleted")); } else if let Some(w) = x.upgrade() { sure.set(false); b.set_label(t("Remove")); let _ = w.tell.send(Do::Forget); w.friend.replace(None); w.chat.start(vec![]); w.close_sheets(); w.whole() });
        // ---- the pages of adding a friend
        let x = Rc::downgrade(&w); w.meet.act(move |a| if let Some(w) = x.upgrade() { w.meet_does(a) });
        let k = gtk::EventControllerKey::new(); let x = Rc::downgrade(&w); k.set_propagation_phase(gtk::PropagationPhase::Capture);
        k.connect_key_pressed(move |_, key, _, m| { let Some(w) = x.upgrade() else { return glib::Propagation::Proceed }; let (ctrl, alt) = (m.contains(gdk::ModifierType::CONTROL_MASK), m.contains(gdk::ModifierType::ALT_MASK));
            match key { gdk::Key::Escape if w.sheet.is_visible() || w.meet.all.is_visible() => w.close_sheets(), gdk::Key::comma if ctrl => w.lift(&w.sheet, true), gdk::Key::Down if alt => w.go((w.chat.at() + 1) % 3), gdk::Key::Up if alt => w.go((w.chat.at() + 2) % 3), _ => return glib::Propagation::Proceed } glib::Propagation::Stop });
        w.win.add_controller(k); let x = Rc::downgrade(&w); w.win.connect_close_request(move |win| { let (a, b) = win.default_size(); let _ = std::fs::write(&size_file, format!("{a} {b} {}", win.is_maximized() as u8)); win.set_visible(false); if let Some(w) = x.upgrade() { w.node.take(); } glib::Propagation::Proceed });
        // the parts of the window arrive one after another
        for (i, (m, x, y)) in [(&w.rail, -30.0, 0.0), (&w.side, -26.0, 0.0), (&w.top, 0.0, -14.0), (&w.talk, 0.0, 22.0), (&w.people, 26.0, 0.0)].into_iter().enumerate() { m.set_pose(Pose { x, y, alpha: 0.0, ..Pose::REST }); let m = m.clone(); glib::timeout_add_local_once(Duration::from_millis(60 + 70 * i as u64), move || m.spring(Pose::REST, 0.85, 170.0)); }
        let x = Rc::downgrade(&w); glib::spawn_future_local(async move { while let Ok(n) = hear.recv().await { let Some(w) = x.upgrade() else { break }; w.hear(n) } }); w.whole(); w
    }

    /// What the engine has to tell.
    fn hear(self: &Rc<Self>, n: News) {
        match n {
            News::Ready { name, color, friend, msgs, delivered, keyring, code } => { if let Some((c, made)) = code { self.waiting.set(Some(made)); self.meet.code.set_text(if made { &c } else { "" }); } let lone = friend.is_none(); self.me.replace(name.clone()); self.set_name.set_text(&name); self.meet.name.set_text(&name); self.color(color as usize); self.friend.replace(friend); self.vault.set_text(t(if keyring { "Encrypted. The key is in your system's keyring" } else { "Encrypted, but the key lies in a file, as there is no keyring here" })); self.chat.delivered(delivered); self.whole(); self.chat.start(msgs); if !lone { self.look(t("Looking"), true) } self.chat.text.grab_focus(); }
            News::Broken(e) => { self.broken.set_title(&format!("{}: {}", t("Something is wrong"), t_any(&e))); self.broken.set_revealed(true) }
            News::Code(c) => { self.waiting.set(Some(true)); self.whole(); self.meet.code.set_text(&c); self.meet.pages.set_visible_child_name("code") }
            News::Dot(s) => { let words = t(match s { Step::Starting => "Starting", Step::Looking { seen_from_outside: false, .. } => "Looking (is the internet on?)", Step::Looking { .. } => "Looking", Step::Knocking => "Connecting", Step::Connected => "Connected" }); self.meet.step.set_text(&if s == Step::Knocking { t("Found! Connecting").into() } else { t("Waiting for your friend").to_string() }); if s != Step::Connected { self.look(words, true) } }
            News::Away => { self.online.set(false); if self.friend.borrow().is_some() { self.look(t("Looking"), true); self.their_state.set_text(t("Not here")) } }
            News::Friend { name, number, compared } => { let fresh = self.friend.borrow().is_none(); self.friend.replace(Some((name, number, compared))); self.online.set(true); self.whole(); self.look(t("Connected"), false); self.their_state.set_text(t("Here")); if fresh { self.new_one.set(false); self.meet.pages.set_visible_child_name("number"); if !self.meet.all.is_visible() { self.lift(&self.meet.all, true) } } }
            News::Changed(c, m) => { let new = matches!(c, alcove_core::talk::Change::New(_)) && m.as_ref().is_some_and(|m| !m.mine); if new { self.chat.types(false) } if let Some(r) = self.chat.hear(c, m) { self.news[r].spring(Pose::REST, 0.45, 400.0) } if new && !self.win.is_active() { self.knock() } }
            News::Delivered(n) => self.chat.delivered(n), News::Typing(y) => self.chat.types(y), News::Seen(a) => self.seen.set_text(&a.unwrap_or_else(|| "–".into())), News::File(h, b) => self.chat.file(h, b), News::Progress(..) => {} News::Call(_) | News::Old | News::Ping(_) => {} News::TooBig => self.chat.too_big(),
        }
    }
    /// The notification says who, never what: it may show on a locked screen.
    fn knock(&self) { let n = gio::Notification::new(&self.friend.borrow().as_ref().map_or(String::new(), |f| f.0.clone())); n.set_body(Some(t("New message"))); if let Some(a) = self.win.application() { a.send_notification(Some("message"), &n) } }
    fn look(&self, s: &str, seeking: bool) { if seeking { self.dot.add_css_class("seeking") } else { self.dot.remove_css_class("seeking") } self.state.set_text(s) }
    /// Draws everything that depends on who the two of you are.
    fn whole(self: &Rc<Self>) {
        let f = self.friend.borrow().clone(); let me = self.me.borrow().clone(); let me = if me.is_empty() { t("You").to_string() } else { me }; let (name, number, compared) = f.clone().unwrap_or_default(); let name = if name.is_empty() { t("Friend").to_string() } else { name }; let has = f.is_some();
        self.me_faces.iter().for_each(|x| x.name(&me)); self.me_names.iter().for_each(|x| x.set_text(&me)); self.their_face.name(&name); self.their_name.set_text(&name); self.mate_letter.set_text(&name.chars().next().unwrap_or('?').to_uppercase().to_string()); self.friend_name.set_text(if has { &name } else { "Alcove" });
        for x in [self.talk.upcast_ref::<gtk::Widget>(), self.lock.upcast_ref(), self.who.upcast_ref(), self.title.upcast_ref(), self.mate.upcast_ref(), self.their_row.upcast_ref(), self.dot.upcast_ref(), self.state.upcast_ref()] { x.set_visible(has) } self.empty.set_visible(!has); if has { self.waiting.set(None) } let w = self.waiting.get(); self.wait_note.set_visible(w.is_some()); self.begin.set_label(t(match w { None => "Add a friend", Some(true) => "Show the code", Some(false) => "Show" })); self.side.set_visible(has); self.people.set_visible(has); self.forget.set_sensitive(has);
        self.lock_text.set_text(t(if compared { "Encrypted" } else { "Compare the number" })); if compared { self.lock.remove_css_class("ask") } else { self.lock.add_css_class("ask") } self.lock.set_tooltip_text(Some(t(if compared { "Only the two of you can read this" } else { "Encrypted. Compare the number once to be sure that nobody sits in between" }))); self.meet.number.set_text(&number); self.meet.about.set_text(&t1("Read it out to {}, for example in a call. It has to be the same on both sides.", &name)); self.chat.names(&me, &name);
    }
    fn rename(self: &Rc<Self>, n: &str) { let n = n.trim(); if n.is_empty() || *self.me.borrow() == n { return } self.me.replace(n.into()); self.set_name.set_text(n); self.meet.name.set_text(n); let _ = self.tell.send(Do::Name(n.into())); self.whole() }
    fn add_friend(self: &Rc<Self>) { self.meet.wrong.set_text(""); self.meet.paste.set_text(""); self.meet.pages.set_visible_child_name(if self.friend.borrow().is_some() { "full" } else if self.waiting.get().is_some() { "code" } else { "start" }); self.lift(&self.meet.all, true); if self.me.borrow().is_empty() { self.meet.name.grab_focus(); } }
    pub fn code_ready(self: &Rc<Self>, name: String) { let w = self.clone(); glib::timeout_add_local_once(Duration::from_millis(900), move || if w.friend.borrow().is_none() && w.waiting.get().is_none() { if !name.is_empty() { w.meet.name.set_text(&name) } w.add_friend(); w.meet_does(Act::Make) }); }
    fn meet_does(self: &Rc<Self>, a: Act) {
        let named = || { let n = self.meet.name.text().trim().to_string(); if n.is_empty() { self.meet.name.add_css_class("error"); self.meet.name.grab_focus(); false } else { self.meet.name.remove_css_class("error"); self.rename(&n); true } };
        match a {
            Act::Make => if named() { let _ = self.tell.send(Do::Invite); } Act::Have => if named() { self.meet.pages.set_visible_child_name("paste"); self.meet.paste.grab_focus(); }
            Act::Join => match Code::read(&self.meet.paste.text()) { Some(c) => { self.meet.wrong.set_text(""); self.meet.step.set_text(t("Waiting for your friend")); let _ = self.tell.send(Do::Join(c)); self.waiting.set(Some(false)); self.whole(); self.meet.code.set_text(""); self.meet.pages.set_visible_child_name("code") } None => self.meet.wrong.set_text(t("That is not a whole code. Copy all of it and try again.")) },
            Act::Cancel => { self.waiting.set(None); let _ = self.tell.send(Do::Stop); self.meet.code.set_text(""); self.whole(); self.meet.pages.set_visible_child_name("start") }
            Act::Same(y) => { if y { if let Some(f) = &mut *self.friend.borrow_mut() { f.2 = true } let _ = self.tell.send(Do::Compared(true)); self.whole() } self.close_sheets() }
        }
    }
    fn mark(&self, to: usize) { for (i, b) in self.chans.iter().enumerate() { if i == to { b.add_css_class("on") } else { b.remove_css_class("on") } } self.name.set_text(&format!("# {}", t(ROOMS[to]))); if self.news[to].pose() != GONE { self.news[to].ease(GONE, 160, || ()) } }
    pub fn go(self: &Rc<Self>, to: usize) { if self.chat.at() == to { return } self.chat.go(to); self.mark(to); self.pill.spring(Pose { y: to as f64 * ROW, ..Pose::REST }, 0.7, 380.0); self.title.set_pose(Pose { y: 8.0, alpha: 0.0, ..Pose::REST }); self.title.spring(Pose::REST, 0.8, 320.0); }
    fn close_sheets(self: &Rc<Self>) { self.lift(&self.sheet, false); self.lift(&self.meet.all, false) }
    /// A sheet comes forward and the room behind it takes a small step back.
    pub fn lift(self: &Rc<Self>, m: &Motion, on: bool) {
        if !on && !m.is_visible() { return } m.set_can_target(on); self.shade.set_can_target(on); self.room.spring(if on { Pose { scale: 0.955, ..Pose::REST } } else { Pose::REST }, 0.9, 260.0); self.shade.spring(Pose { alpha: on as u8 as f64, ..Pose::REST }, 1.0, 260.0);
        if on { m.set_visible(true); m.spring(Pose::REST, 0.8, 300.0) } else { let x = m.clone(); m.ease(HIGH, 170, move || if !x.can_target() { x.set_visible(false) }); self.chat.text.grab_focus(); }
    }
    pub fn color(&self, i: usize) { let i = i.min(COLORS.len() - 1); self.tint.load_from_string(&format!("@define-color alcove {};", COLORS[i].1)); for (k, b) in self.colors.iter().enumerate() { if k == i { b.add_css_class("on") } else { b.remove_css_class("on") } } }
    #[cfg(feature = "film")] pub fn film(self: &Rc<Self>, what: &str, text: &str) -> String { match what { "add" => self.add_friend(), "name" => self.meet.name.set_text(text), "make" => self.meet_does(Act::Make), "have" => self.meet_does(Act::Have), "paste" => { self.meet.paste.set_text(text); self.meet_does(Act::Join) } "code" => return self.meet.code.text().into(), "number" => return self.meet.number.text().into(), "same" => self.meet_does(Act::Same(true)), "settings" => self.lift(&self.sheet, true), "close" => self.close_sheets(), "online" => return self.online.get().to_string(), _ => panic!("{what}") } String::new() }
}

/// The engine's few error texts, in the user's language where there is one.
fn t_any(s: &str) -> String { match s { "the key to your history is not in the keyring" => t("the key to your history is not in the keyring").into(), "the history cannot be opened with this key" => t("the history cannot be opened with this key").into(), _ => s.into() } }
trait Leave { fn connect_apply_or_leave(&self, f: impl Fn(String) + Clone + 'static); }
impl Leave for gtk::Entry { fn connect_apply_or_leave(&self, f: impl Fn(String) + Clone + 'static) { let g = f.clone(); self.connect_activate(move |e| g(e.text().into())); let k = gtk::EventControllerFocus::new(); let e = self.downgrade(); k.connect_leave(move |_| if let Some(e) = e.upgrade() { f(e.text().into()) }); self.add_controller(k) } }

fn head(title: &str) -> (gtk::Box, gtk::Button) { let r = row(0, ""); let l = label(title, "bigtitle"); l.set_hexpand(true); r.append(&l); let b = icon("window-close-symbolic", t("Close")); r.append(&b); (r, b) }
fn choice(title: &str, sub: &gtk::Label, w: &impl IsA<gtk::Widget>) -> gtk::Box { let r = row(14, "choice"); let v = col(1, ""); v.set_hexpand(true); v.append(&label(title, "who")); sub.set_wrap(true); v.append(sub); r.append(&v); w.as_ref().set_valign(gtk::Align::Center); r.append(w); r }
type Set = (Motion, Vec<gtk::Button>, gtk::Switch, gtk::Button, gtk::Entry, gtk::Label, gtk::Label, gtk::Button);
fn settings() -> Set {
    let q = |s: &str| label(s, "quiet"); let yes = || { let v = gtk::Label::new(Some("✓")); v.add_css_class("yes"); v }; let c = col(9, "sheet"); c.set_width_request(540); let (h, b) = head(t("Settings")); c.append(&h);
    let name = gtk::Entry::builder().max_length(32).width_chars(16).build(); c.append(&choice(t("Your name"), &q(t("What your friend sees")), &name));
    let r = row(9, ""); let mut colors = vec![]; for (i, (n, x)) in COLORS.iter().enumerate() { let b = gtk::Button::new(); b.add_css_class("color"); b.set_tooltip_text(Some(t(n))); let p = gtk::CssProvider::new(); p.load_from_string(&format!(".c{i} {{ background: {x}; }}")); gtk::style_context_add_provider_for_display(&gdk::Display::default().expect("a screen"), &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1); b.add_css_class(&format!("c{i}")); r.append(&b); colors.push(b) } c.append(&choice(t("Colour"), &q(t("For buttons and what is chosen")), &r));
    let still = gtk::Switch::new(); c.append(&choice(t("Keep still"), &q(t("No animations")), &still)); let seen = label("–", "mono"); seen.set_selectable(true); c.append(&choice(t("Your address"), &q(t("This is what your friend can see. Turn on a VPN first if you want to hide it")), &seen));
    let vault = q(""); c.append(&choice(t("Your history"), &vault, &yes())); c.append(&choice(t("Links"), &q(t("Always only text. No previews, and nothing is contacted until you click")), &yes()));
    let forget = gtk::Button::with_label(t("Remove")); forget.add_css_class("danger"); c.append(&choice(t("Remove the friend"), &q(t("Deletes the friend and the whole conversation on this computer")), &forget));
    let m = Motion::new(&c); m.set_halign(gtk::Align::Center); m.set_valign(gtk::Align::Center); (m, colors, still, b, name, seen, vault, forget)
}

#[derive(Clone, Copy)]
enum Act { Make, Have, Join, Same(bool), Cancel }
thread_local! { static ACTS: RefCell<Vec<(gtk::Button, Act)>> = const { RefCell::new(vec![]) }; }
impl Meet { fn act(&self, f: impl Fn(Act) + 'static) { let f = Rc::new(f); for (b, a) in ACTS.take() { let f = f.clone(); b.connect_clicked(move |_| f(a)); } let f2 = f.clone(); self.paste.connect_activate(move |_| f2(Act::Join)); let _ = &self.copy; } }
fn meet(_tell: &crate::chat::Tell) -> Meet {
    let c = col(14, "sheet"); c.set_width_request(480); let (h, shut) = head(t("Add a friend")); c.append(&h); let pages = gtk::Stack::builder().transition_type(gtk::StackTransitionType::SlideLeftRight).transition_duration(260).interpolate_size(true).vhomogeneous(false).build(); c.append(&pages);
    let text = |s: &str| { let l = label(s, "quiet"); l.set_wrap(true); l.set_max_width_chars(50); l }; let act = |s: &str, class: &str, a: Act| { let b = gtk::Button::with_label(s); b.add_css_class(class); ACTS.with_borrow_mut(|v| v.push((b.clone(), a))); b }; let page = |n: &str| { let p = col(12, ""); pages.add_named(&p, Some(n)); p };
    let p = page("start"); p.append(&text(t("What should your friend call you?"))); let name = gtk::Entry::builder().max_length(32).placeholder_text(t("Your name")).build(); p.append(&name); p.append(&text(t("One of you makes a code and sends it to the other. You only need it once."))); let r = row(10, ""); r.set_homogeneous(true); r.append(&act(t("Make a code"), "main", Act::Make)); r.append(&act(t("I have a code"), "second", Act::Have)); p.append(&r);
    let p = page("code"); let cr = row(8, "code"); let code = label("", "mono"); code.set_hexpand(true); code.set_selectable(true); code.set_wrap(true); code.set_wrap_mode(gtk::pango::WrapMode::Char); code.set_max_width_chars(28); cr.append(&code); let copy = icon("edit-copy-symbolic", t("Copy")); cr.append(&copy); p.append(&cr); code.bind_property("label", &cr, "visible").transform_to(|_, s: String| Some(!s.is_empty())).sync_create().build();
    let k = code.clone(); copy.connect_clicked(move |b| { b.clipboard().set_text(&k.text()); b.set_icon_name("object-select-symbolic"); b.add_css_class("done"); let b = b.clone(); glib::timeout_add_local_once(Duration::from_millis(1400), move || { b.set_icon_name("edit-copy-symbolic"); b.remove_css_class("done") }); });
    let l = text(t("Send the code to your friend, and only to your friend. The code works until you have found each other, also if you close Alcove in between.")); code.bind_property("label", &l, "visible").transform_to(|_, s: String| Some(!s.is_empty())).sync_create().build(); p.append(&l); let l = text(t("Looking for the one who made the code. Your friend has to have Alcove open too.")); code.bind_property("label", &l, "visible").transform_to(|_, s: String| Some(s.is_empty())).sync_create().build(); p.append(&l); let r = row(12, "waiting"); let d = row(0, "dot seeking"); d.set_valign(gtk::Align::Center); r.append(&d); let step = label(t("Waiting for your friend"), "who"); step.set_hexpand(true); r.append(&step); r.append(&act(t("Cancel the code"), "danger", Act::Cancel)); p.append(&r);
    let p = page("paste"); p.append(&text(t("Paste the code you got"))); let paste = gtk::Entry::builder().placeholder_text("alcove-…").build(); p.append(&paste); let wrong = label("", "wrong"); wrong.set_wrap(true); p.append(&wrong); p.append(&act(t("Connect"), "main", Act::Join));
    let p = page("number"); let l = label(t("Compare this number"), "who"); p.append(&l); let number = label("", "number"); number.set_xalign(0.5); p.append(&number); let about = text(""); p.append(&about); p.append(&text(t("If it is different, somebody sits in between. Remove the friend and start again."))); let r = row(10, ""); r.set_homogeneous(true); r.append(&act(t("It is the same"), "main", Act::Same(true))); r.append(&act(t("Later"), "second", Act::Same(false))); p.append(&r);
    let p = page("full"); p.append(&text(t("Alcove is made for two. Remove your friend in the settings if you want to add somebody else.")));
    let all = Motion::new(&c); all.set_halign(gtk::Align::Center); all.set_valign(gtk::Align::Center); Meet { all, pages, name, code, copy, paste, wrong, step, number, about, shut }
}
