//! Small helpers for building the window.
use adw::prelude::*;
/// A face is lighter above and darker below, in the colours GNOME has for faces.
pub type Color = (u32, u32);
pub const ME: Color = (0x83b6ec, 0x337fdc);
pub const FRIEND: Color = (0xffa95a, 0xed5b00);
fn bx(o: gtk::Orientation, gap: i32, class: &str) -> gtk::Box { let b = gtk::Box::new(o, gap); for c in class.split_whitespace() { b.add_css_class(c) } b }
pub fn row(gap: i32, class: &str) -> gtk::Box { bx(gtk::Orientation::Horizontal, gap, class) }
pub fn col(gap: i32, class: &str) -> gtk::Box { bx(gtk::Orientation::Vertical, gap, class) }
pub fn label(s: &str, class: &str) -> gtk::Label { let l = gtk::Label::new(Some(s)); l.set_xalign(0.0); for c in class.split_whitespace() { l.add_css_class(c) } l }
pub fn icon(name: &str, tip: &str) -> gtk::Button { let b = gtk::Button::from_icon_name(name); b.add_css_class("flat"); b.set_tooltip_text(Some(tip)); b.set_valign(gtk::Align::Center); b }
/// The same, but round and filled: for what you do in a call.
pub fn round(name: &str, tip: &str) -> gtk::Button { let b = icon(name, tip); b.remove_css_class("flat"); b.add_css_class("circular"); b }
/// Everybody has a colour of their own, in the order they came.
pub fn color_of(i: usize) -> Color { const C: [Color; 7] = [FRIEND, (0x8de6b1, 0x29ae74), (0xe973ab, 0xe33b6a), (0xf8e359, 0xd29d09), (0x9e91e8, 0x7a59ca), (0x7ad9f1, 0x0f9ac8), (0xf78773, 0xe62d42)]; C[i % C.len()] }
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
