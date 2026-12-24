//! Small helpers for building the window.
use adw::prelude::*;
pub const ME: (f32, f32, f32) = (0.56, 0.83, 1.0);
pub const FRIEND: (f32, f32, f32) = (1.0, 0.77, 0.54);
fn bx(o: gtk::Orientation, gap: i32, class: &str) -> gtk::Box { let b = gtk::Box::new(o, gap); for c in class.split_whitespace() { b.add_css_class(c) } b }
pub fn row(gap: i32, class: &str) -> gtk::Box { bx(gtk::Orientation::Horizontal, gap, class) }
pub fn col(gap: i32, class: &str) -> gtk::Box { bx(gtk::Orientation::Vertical, gap, class) }
pub fn label(s: &str, class: &str) -> gtk::Label { let l = gtk::Label::new(Some(s)); l.set_xalign(0.0); for c in class.split_whitespace() { l.add_css_class(c) } l }
pub fn icon(name: &str, tip: &str) -> gtk::Button { let b = gtk::Button::from_icon_name(name); b.add_css_class("icon"); b.set_tooltip_text(Some(tip)); b.set_valign(gtk::Align::Center); b }
