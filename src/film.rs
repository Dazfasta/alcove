//! Pictures of the real window on a hidden screen: ALCOVE_FILM=folder. Not part of the normal build.
use crate::window::Alcove;
use adw::prelude::*;
use gtk::{glib, graphene};
use std::{cell::Cell, io::Write, rc::Rc, time::{Duration, Instant}};

pub fn run(w: &Rc<Alcove>) {
    let Some(dir) = std::env::var_os("ALCOVE_FILM").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut steps: Vec<(u64, Box<dyn Fn(&Rc<Alcove>)>)> = vec![]; let mut at = |t: u64, f: Box<dyn Fn(&Rc<Alcove>)>| steps.push((t, f));
    let s = "ready when you are 😄"; for (i, c) in s.char_indices() { let e = i + c.len_utf8(); at(3000 + 50 * s[..i].chars().count() as u64, Box::new(move |w| w.chat.text.buffer().set_text(&s[..e]))) }
    at(2200, Box::new(|w| w.chat.answer(4))); at(4400, Box::new(|w| w.chat.say())); at(7000, Box::new(|w| w.chat.point(Some(4)))); at(8700, Box::new(|w| w.chat.point(None))); at(8000, Box::new(|w| w.chat.like(100, "❤️", true)));
    at(9000, Box::new(|w| w.go(1))); at(10200, Box::new(|w| w.go(2))); at(11400, Box::new(|w| w.go(0))); at(12600, Box::new(|w| w.look(true))); at(15000, Box::new(|w| w.wide(true))); at(17000, Box::new(|w| w.wide(false)));
    at(18600, Box::new(|w| w.look(false))); at(19600, Box::new(|w| w.lift(&w.sheet, true))); at(20700, Box::new(|w| w.color(2))); at(21600, Box::new(|w| w.color(0))); at(22400, Box::new(|w| w.lift(&w.sheet, false)));
    at(23200, Box::new(|w| w.lift(&w.invite, true)));
    let w2 = w.clone();
    glib::timeout_add_local_once(Duration::from_millis(350), move || {
        for (t, f) in steps { let w = w2.clone(); glib::timeout_add_local_once(Duration::from_millis(t), move || f(&w)); }
        let (t0, n, mut log) = (Instant::now(), Cell::new(0), std::fs::File::create(dir.join("times.txt")).unwrap());
        glib::timeout_add_local(Duration::from_millis(16), move || {
            let k = 1.5f32; let (ww, h) = (w2.win.width() as f32, w2.win.height() as f32); let s = gtk::Snapshot::new(); s.scale(k, k);
            gtk::WidgetPaintable::new(Some(&w2.win)).snapshot(&s, ww as f64, h as f64);
            if let (Some(node), Some(r)) = (s.to_node(), w2.win.native().and_then(|n| n.renderer())) {
                r.render_texture(node, Some(&graphene::Rect::new(0.0, 0.0, ww * k, h * k))).save_to_tiff(dir.join(format!("{:04}.tiff", n.get()))).unwrap();
                writeln!(log, "{:.3}", t0.elapsed().as_secs_f64()).unwrap(); n.set(n.get() + 1);
            }
            if t0.elapsed().as_millis() > 24600 { w2.win.close(); return glib::ControlFlow::Break }
            glib::ControlFlow::Continue
        });
    });
}
