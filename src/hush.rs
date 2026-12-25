//! A line on top while you sit in the lounge and nobody can hear you: the microphone is off, or nothing at all comes from it.
use crate::{kit::*, words::t};
use gtk::{glib, prelude::*};
use std::{cell::Cell, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq)]
pub enum Why { Off, Dead }
/// A microphone that works always hisses a little. This long without any of that, and something is wrong.
const LONG: Duration = Duration::from_secs(5);

pub struct Hush { pub all: gtk::Revealer, text: gtk::Label, pub act: gtk::Button, pub shut: gtk::Button, icon: gtk::Image, /// What it says now, and what was closed by hand.
    pub says: Cell<Option<Why>>, closed: Cell<Option<Why>>, alive: Cell<Instant>, looks: Cell<bool> }
impl Hush {
    pub fn new() -> Self {
        let r = row(10, "hush"); let icon = gtk::Image::new(); r.append(&icon); let text = label("", ""); text.set_wrap(true); text.set_hexpand(true); r.append(&text); let act = gtk::Button::new(); act.set_valign(gtk::Align::Center); r.append(&act); let shut = crate::kit::icon("window-close-symbolic", t("Close")); shut.set_valign(gtk::Align::Center); r.append(&shut);
        let all = gtk::Revealer::builder().transition_type(gtk::RevealerTransitionType::SlideDown).child(&r).build(); Hush { all, text, act, shut, icon, says: Cell::new(None), closed: Cell::new(None), alive: Cell::new(Instant::now()), looks: Cell::new(false) }
    }
    /// Something came from the microphone. True: that was news.
    pub fn heard(&self) -> bool { self.alive.set(Instant::now()); if self.closed.get() == Some(Why::Dead) { self.closed.set(None) } self.says.get() == Some(Why::Dead) }
    /// From the beginning: just sat down, or pressed the button.
    pub fn anew(&self) { self.alive.set(Instant::now()); self.closed.set(None) }
    /// Looks once a second as long as `go` says so, and never twice at a time.
    pub fn each_second(&self, go: impl Fn() -> bool + 'static) { if !self.looks.replace(true) { glib::timeout_add_seconds_local(1, move || if go() { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }); } }
    pub fn rest(&self) { self.looks.set(false) }
    pub fn close(&self) { self.closed.set(self.says.get()); self.all.set_reveal_child(false) }
    pub fn look(&self, inside: bool, muted: bool) {
        let why = if !inside { None } else if muted { Some(Why::Off) } else if self.alive.get().elapsed() > LONG { Some(Why::Dead) } else { None };
        if let Some(y) = why && self.says.get() != why { let (i, a, b) = match y { Why::Off => ("microphone-disabled-symbolic", "Your microphone is off. Nobody hears you", "Turn on"), Why::Dead => ("dialog-warning-symbolic", "Nothing is heard from your microphone. Is it plugged in, and switched on?", "Choose microphone") }; self.icon.set_icon_name(Some(i)); self.text.set_text(t(a)); self.act.set_label(t(b)); }
        self.says.set(why); let on = why.is_some() && self.closed.get() != why; if self.all.reveals_child() != on { self.all.set_reveal_child(on) }
    }
    /// For tests.
    #[cfg(feature = "film")] pub fn film(&self) -> String { if self.all.reveals_child() { self.text.text().into() } else { String::new() } }
}
