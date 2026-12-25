//! A box that can move: it grows, slides, fades and scales its content without asking the rest of the window to redraw.
use adw::prelude::*;
use gtk::{glib, graphene, subclass::prelude::*};
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, PartialEq)]
pub struct Pose { pub open: f64, pub x: f64, pub y: f64, pub scale: f64, pub alpha: f64 }
impl Pose {
    pub const REST: Pose = Pose { open: 1.0, x: 0.0, y: 0.0, scale: 1.0, alpha: 1.0 };
    fn mix(a: Pose, b: Pose, t: f64) -> Pose {
        let m = |p: f64, q: f64| p + (q - p) * t;
        Pose { open: m(a.open, b.open), x: m(a.x, b.x), y: m(a.y, b.y), scale: m(a.scale, b.scale), alpha: m(a.alpha, b.alpha).clamp(0.0, 1.0) }
    }
}

mod imp {
    use super::*;
    pub struct Motion { pub child: RefCell<Option<gtk::Widget>>, pub pose: Cell<Pose>, pub sideways: Cell<bool>, pub playing: RefCell<Option<adw::Animation>> }
    impl Default for Motion {
        fn default() -> Self { Motion { child: RefCell::default(), pose: Cell::new(Pose::REST), sideways: Cell::new(false), playing: RefCell::default() } }
    }
    #[glib::object_subclass]
    impl ObjectSubclass for Motion {
        const NAME: &'static str = "AlcoveMotion";
        type Type = super::Motion;
        type ParentType = gtk::Widget;
    }
    impl ObjectImpl for Motion {
        fn dispose(&self) { if let Some(c) = self.child.take() { c.unparent(); } }
    }
    impl WidgetImpl for Motion {
        fn request_mode(&self) -> gtk::SizeRequestMode { gtk::SizeRequestMode::HeightForWidth }
        fn measure(&self, o: gtk::Orientation, size: i32) -> (i32, i32, i32, i32) {
            let b = self.child.borrow();
            let Some(c) = b.as_ref().filter(|c| c.is_visible()) else { return (0, 0, -1, -1) };
            let open = self.pose.get().open.max(0.0);
            let along = (o == gtk::Orientation::Horizontal) == self.sideways.get();
            // a panel that is folding sideways keeps the height it has when it is open
            let size = if self.sideways.get() && o == gtk::Orientation::Vertical && size >= 0 { size.max(c.measure(gtk::Orientation::Horizontal, -1).1) }
                else if o == gtk::Orientation::Horizontal && size >= 0 { size.max(c.measure(gtk::Orientation::Vertical, -1).0) } else { size };
            let (min, nat, _, _) = c.measure(o, size);
            if along && open != 1.0 { let n = |v: i32| (v as f64 * open).round() as i32; (n(min), n(nat).max(n(min)), -1, -1) } else { (min, nat.max(min), -1, -1) }
        }
        fn size_allocate(&self, w: i32, h: i32, _b: i32) {
            let b = self.child.borrow();
            let Some(c) = b.as_ref().filter(|c| c.is_visible()) else { return };
            let (w, h) = if self.sideways.get() { (w.max(c.measure(gtk::Orientation::Horizontal, -1).1), h) } else { (w, h.max(c.measure(gtk::Orientation::Vertical, w).0)) };
            c.allocate(w, h, -1, None);
        }
        fn snapshot(&self, s: &gtk::Snapshot) {
            let b = self.child.borrow();
            let (Some(c), p, o) = (b.as_ref(), self.pose.get(), self.obj()) else { return };
            if p.alpha <= 0.001 || p.open <= 0.001 { return }
            let (w, h) = (o.width() as f32, o.height() as f32);
            s.save();
            let fade = p.alpha < 0.999;
            if fade { s.push_opacity(p.alpha) }
            s.translate(&graphene::Point::new(p.x as f32 + w / 2.0, p.y as f32 + h / 2.0));
            s.scale(p.scale as f32, p.scale as f32);
            s.translate(&graphene::Point::new(-w / 2.0, -h / 2.0));
            o.snapshot_child(c, s);
            if fade { s.pop() }
            s.restore();
        }
    }
}

glib::wrapper! {
    pub struct Motion(ObjectSubclass<imp::Motion>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Motion {
    pub fn new(child: &impl IsA<gtk::Widget>) -> Self {
        let m: Self = glib::Object::new();
        child.as_ref().set_parent(&m);
        m.imp().child.replace(Some(child.as_ref().clone()));
        m
    }
    /// Lends the content to somebody else, and takes it back.
    pub fn take(&self) { if let Some(c) = self.imp().child.take() { c.unparent(); self.queue_resize() } }
    pub fn put(&self, child: &impl IsA<gtk::Widget>) { child.as_ref().set_parent(self); self.imp().child.replace(Some(child.as_ref().clone())); self.queue_resize() }
    /// Folds to the side instead of up.
    pub fn sideways(self) -> Self { self.imp().sideways.set(true); self }
    pub fn pose(&self) -> Pose { self.imp().pose.get() }
    pub fn set_pose(&self, p: Pose) {
        let old = self.imp().pose.replace(p);
        if old.open != p.open {
            self.set_overflow(if p.open < 0.999 { gtk::Overflow::Hidden } else { gtk::Overflow::Visible });
            self.queue_resize();
        } else if old != p { self.queue_draw() }
    }
    fn play(&self, a: adw::Animation, done: Option<Box<dyn Fn()>>) {
        if let Some(old) = self.imp().playing.replace(Some(a.clone())) { old.pause() }
        if let Some(f) = done { a.connect_done(move |_| f()); }
        a.play();
    }
    fn target(&self, to: Pose) -> adw::CallbackAnimationTarget {
        let (from, me) = (self.pose(), self.downgrade());
        adw::CallbackAnimationTarget::new(move |t| if let Some(m) = me.upgrade() { m.set_pose(if t == 1.0 { to } else { Pose::mix(from, to, t) }) })
    }
    /// Moves like something with a little weight. `bounce` 1 = no overshoot, lower = livelier.
    pub fn spring(&self, to: Pose, bounce: f64, stiffness: f64) {
        let a = adw::SpringAnimation::new(self, 0.0, 1.0, adw::SpringParams::new(bounce.min(0.98), 1.0, stiffness), self.target(to));
        a.set_epsilon(0.0005);
        self.play(a.upcast(), None);
    }
    pub fn ease(&self, to: Pose, ms: u32, done: impl Fn() + 'static) {
        let a = adw::TimedAnimation::new(self, 0.0, 1.0, ms, self.target(to));
        a.set_easing(adw::Easing::EaseOutCubic);
        self.play(a.upcast(), Some(Box::new(done)));
    }
}
