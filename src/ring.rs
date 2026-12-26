//! Ringing: one button that asks the others to come to the lounge, and the page that shows when somebody asks you.
use crate::{face::Face, kit::*, window::Alcove, words::{t, t1}};
use adw::prelude::*;
use alcove_core::{keys::Public, node::Do};
use gtk::{gio, glib};
use std::{cell::{Cell, RefCell}, rc::Rc, time::Duration};

/// This long it rings, then nobody was there.
const LONG: u32 = 30;
pub struct Ring { pub button: gtk::Button, sheet: adw::Dialog, face: Face, name: gtk::Label, yes: gtk::Button, no: gtk::Button, /// Whom I ring, and who rings me.
    pub out: RefCell<Vec<Public>>, pub from: Cell<Option<Public>>, turn: Cell<u32>, pub said: RefCell<String> }
impl Ring {
    pub fn new() -> Self {
        let button = icon("call-start-symbolic", t("Ring")); let v = col(6, ""); v.set_margin_top(30); v.set_margin_bottom(26); v.set_margin_start(24); v.set_margin_end(24); let face = Face::new(88, "", ME); face.set_halign(gtk::Align::Center); v.append(&face);
        let name = label("", "title-2"); name.set_xalign(0.5); name.set_margin_top(12); name.set_ellipsize(gtk::pango::EllipsizeMode::End); v.append(&name); let l = label(t("is ringing you"), "dim-label"); l.set_xalign(0.5); v.append(&l);
        let b = row(12, ""); b.set_halign(gtk::Align::Center); b.set_margin_top(20); let make = |s: &str, i: &str, class: &str| { let b = gtk::Button::builder().child(&adw::ButtonContent::builder().icon_name(i).label(s).build()).build(); b.add_css_class("pill"); b.add_css_class(class); b }; let no = make(t("Decline"), "call-stop-symbolic", "destructive-action"); let yes = make(t("Answer"), "call-start-symbolic", "answer"); b.append(&no); b.append(&yes); v.append(&b);
        let sheet = adw::Dialog::builder().title(t("Ring")).child(&v).content_width(360).build(); sheet.set_default_widget(Some(&yes)); Ring { button, sheet, face, name, yes, no, out: RefCell::default(), from: Cell::new(None), turn: Cell::new(0), said: RefCell::default() }
    }
}
/// The notification about a ring has its own place, so that a missed one takes the place of the ringing one.
const NOTE: &str = "ring";
impl Alcove {
    pub fn ring_ready(self: &Rc<Self>) {
        let on = |b: &gtk::Button, f: fn(&Rc<Self>)| { let w = Rc::downgrade(self); b.connect_clicked(move |_| if let Some(w) = w.upgrade() { f(&w) }); }; on(&self.ring.button, Self::ring_or_stop); on(&self.ring.yes, Self::answer); on(&self.ring.no, Self::decline);
        let x = Rc::downgrade(self); self.ring.sheet.connect_closed(move |s| { s.set_widget_name("out"); if let Some(w) = x.upgrade() { w.decline() } });
        if let Some(a) = self.win.application() { for (n, f) in [("answer", Self::answer as fn(&Rc<Self>)), ("decline", Self::decline)] { let g = gio::SimpleAction::new(n, None); let x = Rc::downgrade(self); g.connect_activate(move |_, _| if let Some(w) = x.upgrade() { f(&w) }); a.add_action(&g) } }
    }
    fn ring_or_stop(self: &Rc<Self>) {
        if !self.ring.out.borrow().is_empty() { return self.ring_ends(true) } let v = self.can_ring(); if v.is_empty() { return } if !self.inside() { self.join(); if !self.inside() { return } }
        for w in &v { let _ = self.tell.send(Do::Ring(*w, true)); } self.ring.said.take(); self.ring.out.replace(v); let turn = self.ring.turn.get() + 1; self.ring.turn.set(turn); self.draw_call(); self.ring_tone(); let (x, n) = (Rc::downgrade(self), Cell::new(0));
        glib::timeout_add_seconds_local(3, move || { let Some(w) = x.upgrade().filter(|w| w.ring.turn.get() == turn && !w.ring.out.borrow().is_empty()) else { return glib::ControlFlow::Break }; n.set(n.get() + 3); if n.get() >= LONG { w.ring_ends(true); w.say_short(t("Nobody answered")); return glib::ControlFlow::Break } w.ring_tone(); glib::ControlFlow::Continue });
    }
    /// What the one who rings hears meanwhile.
    fn ring_tone(&self) { self.call.sound.tone("calling") }
    pub fn ring_ends(self: &Rc<Self>, tell: bool) { let v = self.ring.out.take(); if v.is_empty() { return } if tell { for w in v { let _ = self.tell.send(Do::Ring(w, false)); } } self.draw_call() }
    /// They came, they went, or they cannot: one less to ring.
    pub fn ring_less(self: &Rc<Self>, w: &Public) -> bool { let was = { let mut v = self.ring.out.borrow_mut(); let n = v.len(); v.retain(|x| x != w); n != v.len() }; if was { self.draw_call() } was }

    pub fn rung(self: &Rc<Self>, w: Public, on: bool) {
        if !on { if self.ring.from.get() == Some(w) { return self.missed() } if self.ring_less(&w) { self.say_short(&t1("{} cannot talk right now", &self.name_of(&w))) } return }
        if self.inside() || self.ring.from.get().is_some() { return } let Some((n, c)) = self.looks_of(&w) else { return }; self.ring.from.set(Some(w)); self.ring.name.set_text(&n); self.ring.face.name(&n); self.ring.face.tint(c); self.ring.face.whose(Some(w)); self.lift(&self.ring.sheet, true); self.ring_sound(true);
        let g = gio::Notification::new(&n); g.set_body(Some(t("is ringing you"))); g.set_priority(gio::NotificationPriority::Urgent); g.add_button(t("Answer"), "app.answer"); g.add_button(t("Decline"), "app.decline"); self.note(Some(&g));
        let turn = self.ring.turn.get() + 1; self.ring.turn.set(turn); let x = Rc::downgrade(self); glib::timeout_add_local_once(Duration::from_secs(LONG as u64 + 8), move || if let Some(w) = x.upgrade().filter(|w| w.ring.turn.get() == turn && w.ring.from.get().is_some()) { w.missed() });
    }
    fn note(&self, n: Option<&gio::Notification>) { if let Some(a) = self.win.application() { match n { Some(n) => a.send_notification(Some(NOTE), n), None => a.withdraw_notification(NOTE) } } }
    /// It stops ringing here, whatever the reason.
    pub fn ring_quiet(self: &Rc<Self>) -> Option<Public> { let w = self.ring.from.take()?; self.ring_sound(false); self.note(None); self.lift(&self.ring.sheet, false); Some(w) }
    fn missed(self: &Rc<Self>) { if let Some(w) = self.ring_quiet() { let g = gio::Notification::new(&self.name_of(&w)); g.set_body(Some(t("You missed a call"))); self.note(Some(&g)) } }
    pub fn answer(self: &Rc<Self>) { if self.ring_quiet().is_some() { self.win.present(); if !self.inside() { self.join() } } }
    pub fn decline(self: &Rc<Self>) { if let Some(w) = self.ring_quiet() { let _ = self.tell.send(Do::Ring(w, false)); } }
}
