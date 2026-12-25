//! Small helpers for building the window.
use adw::prelude::*;
pub const ME: (f32, f32, f32) = (0.56, 0.83, 1.0);
pub const FRIEND: (f32, f32, f32) = (1.0, 0.77, 0.54);
fn bx(o: gtk::Orientation, gap: i32, class: &str) -> gtk::Box { let b = gtk::Box::new(o, gap); for c in class.split_whitespace() { b.add_css_class(c) } b }
pub fn row(gap: i32, class: &str) -> gtk::Box { bx(gtk::Orientation::Horizontal, gap, class) }
pub fn col(gap: i32, class: &str) -> gtk::Box { bx(gtk::Orientation::Vertical, gap, class) }
pub fn label(s: &str, class: &str) -> gtk::Label { let l = gtk::Label::new(Some(s)); l.set_xalign(0.0); for c in class.split_whitespace() { l.add_css_class(c) } l }
pub fn icon(name: &str, tip: &str) -> gtk::Button { let b = gtk::Button::from_icon_name(name); b.add_css_class("icon"); b.set_tooltip_text(Some(tip)); b.set_valign(gtk::Align::Center); b }
pub type Color = (f32, f32, f32);
/// Everybody has a colour of their own, in the order they came.
pub fn color_of(i: usize) -> Color { const C: [Color; 7] = [FRIEND, (0.62, 0.90, 0.62), (0.95, 0.66, 0.86), (0.99, 0.90, 0.50), (0.74, 0.71, 1.0), (0.50, 0.90, 0.86), (1.0, 0.62, 0.60)]; C[i % C.len()] }
/// A list of emoji is nearly two thousand small pictures. It is made when somebody opens it, and thrown away once it has rested.
pub fn emoji_list(b: &gtk::MenuButton, picked: impl Fn(&str) + 'static, open: impl Fn(bool) + 'static) {
    let (picked, open) = (std::rc::Rc::new(picked), std::rc::Rc::new(open));
    b.set_create_popup_func(move |b| {
        if b.popover().is_some() { return } let c = gtk::EmojiChooser::new(); let f = picked.clone(); c.connect_emoji_picked(move |_, e| f(e)); let (o, b2) = (open.clone(), b.downgrade());
        c.connect_visible_notify(move |c| { o(c.is_visible()); if !c.is_visible() { let b = b2.clone(); gtk::glib::timeout_add_seconds_local_once(20, move || if let Some(b) = b.upgrade() && b.popover().is_some_and(|p| !p.is_visible()) { b.set_popover(None::<&gtk::Popover>); tidy_up() }); } }); b.set_popover(Some(&c));
    });
}
/// Gives memory that is not used any more back to the computer.
pub fn tidy_up() { #[cfg(target_env = "gnu")] { unsafe extern "C" { fn malloc_trim(pad: usize) -> i32; } unsafe { malloc_trim(0); } } }
