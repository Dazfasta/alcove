//! What a friend is up to, at a glance: the game under their name, and a small picture of their stream when the mouse rests on LIVE.
use crate::{kit::*, words::{t, t1}};
use adw::prelude::*;
use alcove_core::node::{Game, PICTURE};
use gtk::{gdk, gdk_pixbuf, glib};
use std::{cell::{Cell, RefCell}, rc::Rc, time::Duration};

/// A picture file, made small enough to send.
/// Without see-through, on white: a picture that still has that channel becomes black and white as a JPEG.
fn plain(p: &gdk_pixbuf::Pixbuf) -> Option<gdk_pixbuf::Pixbuf> { let (w, h) = (p.width(), p.height()); let o = gdk_pixbuf::Pixbuf::new(gdk_pixbuf::Colorspace::Rgb, false, 8, w, h)?; o.fill(0xffffffff); p.composite(&o, 0, 0, w, h, 0.0, 0.0, 1.0, 1.0, gdk_pixbuf::InterpType::Nearest, 255); Some(o) }
/// A small square picture from the middle of any picture file, turned the way it was taken.
pub fn look(f: &std::path::Path) -> Option<Vec<u8>> {
    const N: i32 = 256; let (_, w, h) = gdk_pixbuf::Pixbuf::file_info(f)?; if w < 1 || h < 1 { return None } let k = (N as f64 / w.min(h) as f64).min(1.0);
    let p = gdk_pixbuf::Pixbuf::from_file_at_scale(f, ((w as f64 * k).round() as i32).max(1), ((h as f64 * k).round() as i32).max(1), false).ok()?; let p = p.apply_embedded_orientation().unwrap_or(p);
    let n = p.width().min(p.height()); let p = p.new_subpixbuf((p.width() - n) / 2, (p.height() - n) / 2, n, n); let p = plain(&p)?;
    [88, 70, 50].iter().filter_map(|q| p.save_to_bufferv("jpeg", &[("quality", &q.to_string())]).ok()).find(|b| alcove_core::node::is_look(b))
}
pub fn icon(f: &std::path::Path) -> Vec<u8> { gdk_pixbuf::Pixbuf::from_file_at_scale(f, 64, 64, true).ok().and_then(|p| p.save_to_bufferv("png", &[]).ok()).filter(|b| b.len() <= PICTURE).unwrap_or_default() }
/// What I stream, as my friend will see it on resting the mouse.
pub fn small(t: &gdk::Texture) -> Option<Vec<u8>> {
    let l = gdk_pixbuf::PixbufLoader::new(); l.write_bytes(&t.save_to_png_bytes()).ok()?; l.close().ok()?; let p = l.pixbuf()?;
    let k = (320.0 / p.width() as f64).min(180.0 / p.height() as f64).min(1.0); let p = p.scale_simple(((p.width() as f64 * k) as i32).max(1), ((p.height() as f64 * k) as i32).max(1), gdk_pixbuf::InterpType::Bilinear)?;
    plain(&p)?.save_to_bufferv("jpeg", &[("quality", "72")]).ok().filter(|b| b.len() <= PICTURE)
}
/// A picture from a friend. One that claims to be huge is not opened.
pub fn open(b: &[u8]) -> Option<gdk::Texture> {
    let l = gdk_pixbuf::PixbufLoader::new(); let fine = Rc::new(Cell::new(true)); let f = fine.clone(); l.connect_size_prepared(move |l, w, h| if w > 1024 || h > 1024 { f.set(false); l.set_size(1, 1) });
    let ok = l.write(b).is_ok(); (l.close().is_ok() && ok && fine.get()).then(|| l.pixbuf()).flatten().map(|p| gdk::Texture::for_pixbuf(&p))
}

/// The line under a friend's name.
pub struct Sub { pub row: gtk::Box, icon: gtk::Image, text: gtk::Label }
impl Sub {
    /// Puts it under `name`, where `name` was.
    pub fn under(name: &gtk::Label) -> Sub {
        let r = name.parent().and_downcast::<gtk::Box>().expect("in a row"); let after = name.prev_sibling(); r.remove(name); let c = col(0, ""); c.set_hexpand(true); c.set_valign(gtk::Align::Center); c.append(name);
        let line = row(5, "playing"); let icon = gtk::Image::new(); icon.set_pixel_size(14); let text = label("", "dim-label caption"); text.set_ellipsize(gtk::pango::EllipsizeMode::End); line.append(&icon); line.append(&text); line.set_visible(false); c.append(&line); r.insert_child_after(&c, after.as_ref()); Sub { row: line, icon, text }
    }
    pub fn set(&self, g: Option<&Game>) {
        self.row.set_visible(g.is_some()); let Some(g) = g else { return };
        match open(&g.icon) { Some(t) => self.icon.set_paintable(Some(&t)), None => self.icon.set_icon_name(Some("applications-games-symbolic")) } self.text.set_text(&g.name); self.row.set_tooltip_text(Some(&t1("Playing {}", &g.name)));
    }
    #[cfg(feature = "film")] pub fn says(&self) -> String { if self.row.is_visible() { format!("{} {}", self.text.text(), self.icon.paintable().is_some()) } else { "nothing".into() } }
}

/// The little window at the LIVE badge.
pub struct Card { pub pop: gtk::Popover, pub picture: gtk::Picture, title: gtk::Label, pub watch: gtk::Button, over: Cell<u8>, ask: RefCell<Option<Box<dyn Fn()>>> }
impl Card {
    pub fn new(at: &gtk::Button) -> Rc<Card> {
        let pop = gtk::Popover::new(); pop.set_autohide(false); pop.set_position(gtk::PositionType::Right); pop.set_parent(at); let v = col(8, "");
        let picture = gtk::Picture::new(); picture.set_content_fit(gtk::ContentFit::Contain); picture.set_size_request(280, 158); picture.add_css_class("card"); picture.set_visible(false);
        let title = label("", "heading"); title.set_max_width_chars(30); title.set_ellipsize(gtk::pango::EllipsizeMode::End); let watch = gtk::Button::with_label(t("Watch")); watch.add_css_class("suggested-action");
        v.append(&title); v.append(&picture); v.append(&watch); pop.set_child(Some(&v));
        let c = Rc::new(Card { pop, picture, title, watch, over: Cell::new(0), ask: RefCell::new(None) });
        // open while the mouse is on the badge or on the window, with a moment to get from one to the other
        for (w, bit) in [(at.upcast_ref::<gtk::Widget>(), 1u8), (v.upcast_ref(), 2)] {
            let m = gtk::EventControllerMotion::new(); let x = Rc::downgrade(&c);
            m.connect_enter(move |_, _, _| if let Some(c) = x.upgrade() { c.over.set(c.over.get() | bit); if bit == 1 { let x = Rc::downgrade(&c); glib::timeout_add_local_once(Duration::from_millis(250), move || if let Some(c) = x.upgrade().filter(|c| c.over.get() & 1 != 0) { c.show() }); } });
            let x = Rc::downgrade(&c);
            m.connect_leave(move |_| if let Some(c) = x.upgrade() { c.over.set(c.over.get() & !bit); let x = Rc::downgrade(&c); glib::timeout_add_local_once(Duration::from_millis(350), move || if let Some(c) = x.upgrade().filter(|c| c.over.get() == 0) { c.pop.popdown() }); });
            w.add_controller(m);
        }
        c
    }
    pub fn on_ask(&self, f: impl Fn() + 'static) { self.ask.replace(Some(Box::new(f))); }
    /// Open it, and ask for a fresh picture.
    pub fn show(&self) { if !self.pop.is_visible() { self.picture.set_visible(false); self.picture.set_paintable(gdk::Paintable::NONE); self.pop.popup() } if let Some(f) = &*self.ask.borrow() { f() } }
    pub fn say(&self, s: &str) { self.title.set_text(s) }
    pub fn got(&self, b: &[u8]) { if let Some(t) = open(b) { self.picture.set_paintable(Some(&t)); self.picture.set_visible(true) } }
}

#[cfg(test)]
mod tests {
    /// A picture with a see-through channel, as most PNG files have, keeps its colours.
    #[test]
    fn a_picture_keeps_its_colours() {
        for alpha in [true, false] {
            let f = std::env::temp_dir().join(format!("alcove-look-{}-{alpha}.png", std::process::id())); let p = gtk::gdk_pixbuf::Pixbuf::new(gtk::gdk_pixbuf::Colorspace::Rgb, alpha, 8, 700, 400).unwrap(); p.fill(0x20c040ff); p.savev(&f, "png", &[]).unwrap();
            let b = super::look(&f).unwrap(); std::fs::remove_file(&f).unwrap(); let l = gtk::gdk_pixbuf::PixbufLoader::new(); gtk::prelude::PixbufLoaderExt::write(&l, &b).unwrap(); gtk::prelude::PixbufLoaderExt::close(&l).unwrap(); let p = gtk::prelude::PixbufLoaderExt::pixbuf(&l).unwrap();
            let x = p.read_pixel_bytes(); assert_eq!((p.width(), p.height()), (256, 256)); assert!(x[1] > 170 && x[0] < 60 && x[2] < 90, "{:?}", &x[..3]);
        }
    }
}
