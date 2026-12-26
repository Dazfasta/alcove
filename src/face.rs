//! The small drawn things: a round face with a ring that follows the voice, and the three dots of somebody writing.
use adw::prelude::*;
use gtk::{gdk, glib, graphene, gsk, subclass::prelude::*};
use std::cell::{Cell, RefCell};

/// Me, or one of the others.
pub type Whose = Option<alcove_core::keys::Public>;
thread_local! { static LOOKS: RefCell<std::collections::HashMap<Whose, gdk::Texture>> = RefCell::default(); }
/// The picture of somebody has come, or is gone. Every face under `top` that is theirs is drawn again.
pub fn looks(who: Whose, b: &[u8], top: &gtk::Widget) {
    LOOKS.with_borrow_mut(|l| match alcove_core::node::is_look(b).then(|| gdk::Texture::from_bytes(&glib::Bytes::from(b)).ok()).flatten() { Some(t) => { l.insert(who, t); } None => { l.remove(&who); } });
    fn down(w: &gtk::Widget, who: Whose) { if let Some(f) = w.downcast_ref::<Face>() && f.imp().who.get() == Some(who) { f.queue_draw() } let mut c = w.first_child(); while let Some(x) = c { down(&x, who); c = x.next_sibling() } }
    down(top, who)
}
pub fn has_look(who: Whose) -> bool { LOOKS.with_borrow(|l| l.contains_key(&who)) }

mod imp {
    use super::*;
    #[derive(Default)]
    pub struct Face { pub size: Cell<i32>, pub letter: RefCell<String>, pub color: Cell<(u32, u32)>, pub who: Cell<Option<Whose>>, pub level: Cell<f64>, pub want: Cell<f64>, pub tick: RefCell<Option<gtk::TickCallbackId>> }
    #[glib::object_subclass]
    impl ObjectSubclass for Face { const NAME: &'static str = "AlcoveFace"; type Type = super::Face; type ParentType = gtk::Widget; }
    impl ObjectImpl for Face {}
    impl WidgetImpl for Face {
        fn measure(&self, _o: gtk::Orientation, _s: i32) -> (i32, i32, i32, i32) { let n = self.size.get(); (n, n, -1, -1) }
        fn snapshot(&self, s: &gtk::Snapshot) {
            let (o, n) = (self.obj(), self.size.get() as f32);
            let (cx, cy) = (o.width() as f32 / 2.0, o.height() as f32 / 2.0);
            let disc = |r: f32, c: &gdk::RGBA| {
                let b = graphene::Rect::new(cx - r, cy - r, r * 2.0, r * 2.0);
                s.push_rounded_clip(&gsk::RoundedRect::from_rect(b, r)); s.append_color(c, &b); s.pop();
            };
            let l = self.level.get() as f32;
            if l > 0.01 {
                disc(n / 2.0 + 2.0 + 4.5 * l, &gdk::RGBA::new(0.29, 0.87, 0.5, 0.22 * l.min(1.0)));
                disc(n / 2.0 + 2.4 * (l * 2.5).min(1.0), &gdk::RGBA::new(0.29, 0.87, 0.5, (l * 3.0).min(1.0)));
            }
            let hue = |c: u32| gdk::RGBA::new((c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 1.0); let (top, low) = self.color.get(); let r = n / 2.0 - if l > 0.01 { 0.6 } else { 0.0 }; let b = graphene::Rect::new(cx - r, cy - r, r * 2.0, r * 2.0);
            if let Some(t) = self.who.get().and_then(|w| LOOKS.with_borrow(|l| l.get(&w).cloned())) { s.push_rounded_clip(&gsk::RoundedRect::from_rect(b, r)); s.append_scaled_texture(&t, gsk::ScalingFilter::Trilinear, &b); s.pop(); return }
            s.push_rounded_clip(&gsk::RoundedRect::from_rect(b, r)); s.append_linear_gradient(&b, &graphene::Point::new(cx, cy - r), &graphene::Point::new(cx, cy + r), &[gsk::ColorStop::new(0.0, hue(top)), gsk::ColorStop::new(1.0, hue(low))]); s.pop();
            let t = o.create_pango_layout(Some(&self.letter.borrow()));
            let mut f = gtk::pango::FontDescription::new(); f.set_weight(gtk::pango::Weight::Bold); f.set_absolute_size((n * 0.44) as f64 * gtk::pango::SCALE as f64); t.set_font_description(Some(&f));
            let (tw, th) = t.pixel_size();
            s.save(); s.translate(&graphene::Point::new(cx - tw as f32 / 2.0, cy - th as f32 / 2.0)); s.append_layout(&t, &gdk::RGBA::WHITE); s.restore();
        }
    }

    #[derive(Default)]
    pub struct Dots { pub start: Cell<i64>, pub tick: RefCell<Option<gtk::TickCallbackId>>, pub phase: Cell<f64> }
    #[glib::object_subclass]
    impl ObjectSubclass for Dots { const NAME: &'static str = "AlcoveDots"; type Type = super::Dots; type ParentType = gtk::Widget; }
    impl ObjectImpl for Dots {}
    impl WidgetImpl for Dots {
        fn measure(&self, o: gtk::Orientation, _s: i32) -> (i32, i32, i32, i32) { let n = if o == gtk::Orientation::Horizontal { 30 } else { 16 }; (n, n, -1, -1) }
        fn snapshot(&self, s: &gtk::Snapshot) {
            for i in 0..3 {
                let w = ((self.phase.get() * 5.2 - i as f64 * 0.75).sin().max(0.0)) as f32;
                let (r, x, y) = (2.6 + 0.6 * w, 5.0 + 10.0 * i as f32, 10.0 - 4.0 * w);
                let b = graphene::Rect::new(x - r, y - r, r * 2.0, r * 2.0);
                s.push_rounded_clip(&gsk::RoundedRect::from_rect(b, r)); s.append_color(&{ let mut c = self.obj().color(); c.set_alpha(0.4 + 0.5 * w); c }, &b); s.pop();
            }
        }
        fn map(&self) {
            self.parent_map();
            let id = self.obj().add_tick_callback(|d, c| { let i = d.imp(); if i.start.get() == 0 { i.start.set(c.frame_time()) } i.phase.set((c.frame_time() - i.start.get()) as f64 / 1e6); d.queue_draw(); glib::ControlFlow::Continue });
            self.tick.replace(Some(id));
        }
        fn unmap(&self) { if let Some(t) = self.tick.take() { t.remove() } self.start.set(0); self.parent_unmap() }
    }
}

glib::wrapper! { pub struct Face(ObjectSubclass<imp::Face>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget; }
glib::wrapper! { pub struct Dots(ObjectSubclass<imp::Dots>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget; }

impl Face {
    pub fn new(size: i32, name: &str, color: crate::kit::Color) -> Self {
        let f: Self = glib::Object::new(); let i = f.imp();
        i.size.set(size); i.color.set(color); i.letter.replace(name.chars().next().unwrap_or('?').to_uppercase().collect());
        f.set_valign(gtk::Align::Center); f.set_halign(gtk::Align::Center); f
    }
    /// Whose face it is: their own picture is shown when they have one.
    pub fn of(self, w: Whose) -> Self { self.whose(w); self }
    pub fn whose(&self, w: Whose) { self.imp().who.set(Some(w)); self.queue_draw() }
    pub fn tint(&self, c: crate::kit::Color) { self.imp().color.set(c); self.queue_draw() }
    pub fn name(&self, n: &str) { self.imp().letter.replace(n.chars().next().unwrap_or('?').to_uppercase().collect()); self.queue_draw() }
    /// How loud the voice is, 0 to 1. The ring glides there, and nothing runs when it is quiet.
    pub fn voice(&self, level: f64) {
        self.imp().want.set(level);
        if self.imp().tick.borrow().is_some() || (level - self.imp().level.get()).abs() < 0.01 || !self.is_mapped() { if !self.is_mapped() { self.imp().level.set(level) } return }
        let id = self.add_tick_callback(|f, _| {
            let i = f.imp(); let (l, w) = (i.level.get(), i.want.get());
            i.level.set(l + (w - l) * if w > l { 0.35 } else { 0.12 }); f.queue_draw();
            if (w - l).abs() < 0.01 { i.level.set(w); i.tick.take(); return glib::ControlFlow::Break }
            glib::ControlFlow::Continue
        });
        self.imp().tick.replace(Some(id));
    }
}
impl Dots { pub fn new() -> Self { let d: Self = glib::Object::new(); d.set_valign(gtk::Align::Center); d } }
