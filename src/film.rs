//! Drives the real window for tests, on a hidden screen: ALCOVE_FILM=folder, ALCOVE_ROLE=a or b. Not part of the normal build.
use crate::window::Alcove;
use adw::prelude::*;
use gtk::{glib, graphene};
use std::{fs, path::PathBuf, rc::Rc, time::Duration};

fn shot(w: &Rc<Alcove>, f: PathBuf) -> String { let k = 1.5f32; let (ww, h) = (w.win.width() as f32, w.win.height() as f32); let s = gtk::Snapshot::new(); s.scale(k, k); gtk::WidgetPaintable::new(Some(&w.win)).snapshot(&s, ww as f64, h as f64); if let (Some(n), Some(r)) = (s.to_node(), w.win.native().and_then(|n| n.renderer())) { r.render_texture(n, Some(&graphene::Rect::new(0.0, 0.0, ww * k, h * k))).save_to_png(f).unwrap(); String::new() } else { "again".into() } }
/// Reads lines from ROLE.do: "what text"; answers in ROLE.did.
pub fn run(w: &Rc<Alcove>) {
    let (Some(dir), Ok(me)) = (std::env::var_os("ALCOVE_FILM").map(PathBuf::from), std::env::var("ALCOVE_ROLE")) else { return }; let w = w.clone(); let mut n = 0usize;
    glib::timeout_add_local(Duration::from_millis(60), move || {
        let all = fs::read_to_string(dir.join(format!("{me}.do"))).unwrap_or_default(); if all.ends_with('\n') && let Some(l) = all.lines().nth(n) {
            n += 1; let (what, text) = l.split_once(' ').unwrap_or((l, "")); let r = match what { "shot" => { { let (w2, f) = (w.clone(), dir.join(format!("{text}.png"))); let _ = fs::remove_file(&f); let id = Rc::new(std::cell::Cell::new(None)); let i2 = id.clone(); id.set(w.win.frame_clock().map(|c| c.connect_after_paint(move |c| if shot(&w2, f.clone()).is_empty() && let Some(i) = i2.take() { c.disconnect(i) }))); w.win.queue_draw(); String::new() } } "newest" => w.newest.borrow().clone().unwrap_or_default(), "fresh" => w.fresh.title().to_string(), "said" => w.set.said.subtitle().map(|s| s.to_string()).unwrap_or_default(), "look" => { w.set.look.emit_clicked(); String::new() } "version" => alcove_core::update::VERSION.to_string(), "type" => { w.chat.text.buffer().set_text(text); String::new() } "say" => { w.chat.text.buffer().set_text(text); w.chat.say(); String::new() } "go" => { w.go(text.parse().unwrap()); String::new() } "pop" => { let m = if text.starts_with("board") { &w.call_board() } else if text.starts_with("find") { &w.find_button() } else { &w.call_music() }; if let Some(p) = m.popover() { let s = gtk::Snapshot::new(); s.scale(2.0, 2.0); let (a, b) = (p.width() as f32, p.height() as f32); gtk::WidgetPaintable::new(Some(&p)).snapshot(&s, a as f64, b as f64); if let (Some(n), Some(r)) = (s.to_node(), p.native().and_then(|n| n.renderer())) { r.render_texture(n, Some(&graphene::Rect::new(0.0, 0.0, a * 2.0, b * 2.0))).save_to_png(dir.join(format!("pop-{text}.png"))).unwrap(); } } String::new() } "size" => { if let Some((a, b)) = text.split_once(' ') { w.win.set_default_size(a.parse().unwrap(), b.parse().unwrap()) } format!("{} {}", w.win.width(), w.win.height()) } "quit" => { w.quit(); return glib::ControlFlow::Break } "send" => { w.chat.film_send(text); String::new() } "like" => { w.chat.film_like(text); String::new() } "edit" => { w.chat.film_edit(text); String::new() } "text" => w.chat.film_text(), _ => w.film(what, text) };
            use std::io::Write; writeln!(fs::OpenOptions::new().append(true).create(true).open(dir.join(format!("{me}.did"))).unwrap(), "{n} {r}").unwrap();
        } glib::ControlFlow::Continue
    });
}
