//! The conversation: messages, answers, reactions, the box you write in.
use crate::{face::{Dots, Face}, kit::*, motion::{Motion, Pose}, words::{t, t1}};
use adw::prelude::*;
use gtk::{gdk, glib};
use std::{cell::{Cell, RefCell}, rc::{Rc, Weak}, time::Duration};

#[derive(Clone)]
pub struct Msg { pub id: u64, pub mine: bool, pub text: String, pub at: String, pub answers: Option<u64>, pub likes: Vec<(String, bool, bool)>, pub edited: bool }    // likes: emoji, mine, theirs
struct Shown { id: u64, all: Motion, body: gtk::Label, likes: gtk::Box, card: gtk::Overlay, when: Option<gtk::Label> }
#[derive(Clone, Copy, PartialEq)]
enum Doing { Nothing, Answering(u64), Editing(u64) }

pub struct Chat {
    pub all: gtk::Box, pub text: gtk::TextView, pub on_news: RefCell<Box<dyn Fn(usize)>>,
    list: gtk::Box, page: Motion, scroll: gtk::ScrolledWindow, gliding: RefCell<Option<adw::TimedAnimation>>, hint: gtk::Label, send: Motion, writing: Motion, jump: Motion, stick: Cell<bool>,
    bar: Motion, bar_text: gtk::Label, doing: Cell<Doing>, tools: gtk::Box, pointed: Cell<u64>, held: Cell<bool>,
    talk: RefCell<Vec<Vec<Msg>>>, shown: RefCell<Vec<Shown>>, at: Cell<usize>, next: Cell<u64>, last: Cell<Option<bool>>, me: Weak<Chat>,
}
pub const ROOMS: [&str; 3] = ["general", "games", "pictures"];
const SMALL: Pose = Pose { open: 0.0, x: 0.0, y: 0.0, scale: 0.4, alpha: 0.0 };

/// Links can be clicked, and that is all: nothing is looked up, and there is no preview.
fn markup(s: &str) -> String {
    s.split_inclusive(char::is_whitespace).map(|w| {
        let (word, space) = w.split_at(w.trim_end().len()); let e = glib::markup_escape_text(word);
        if word.starts_with("https://") || word.starts_with("http://") { format!("<a href=\"{e}\" title=\"{e}\">{e}</a>{space}") } else { format!("{e}{space}") }
    }).collect()
}
/// One to three emoji on their own are shown big.
fn only_emoji(s: &str) -> bool { let n = s.chars().filter(|c| !matches!(c, '\u{fe0f}' | '\u{200d}' | ' ')).count(); n > 0 && n <= 3 && s.chars().all(|c| c as u32 > 0x2190) }

impl Chat {
    pub fn new() -> Rc<Self> {
        let list = col(0, ""); list.set_valign(gtk::Align::End); list.set_vexpand(true); list.set_margin_bottom(8);
        let page = Motion::new(&list); page.set_vexpand(true);
        let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(120).child(&page).build(); scroll.add_css_class("chat");
        let jb = gtk::Button::new(); jb.add_css_class("jump"); let jr = row(7, ""); jr.append(&label(t("To the latest"), "")); jr.append(&gtk::Image::from_icon_name("go-down-symbolic")); jb.set_child(Some(&jr));
        let jump = Motion::new(&jb); jump.set_halign(gtk::Align::Center); jump.set_valign(gtk::Align::End); jump.set_margin_bottom(10); jump.set_pose(Pose { y: 18.0, alpha: 0.0, scale: 0.9, ..Pose::REST }); jump.set_can_target(false);
        let over = gtk::Overlay::new(); over.set_child(Some(&scroll)); over.add_overlay(&jump); over.set_vexpand(true);
        let wr = row(7, "writing"); wr.set_margin_start(24); wr.append(&Dots::new()); wr.append(&label(&t1("{} is writing", t("Friend")), "")); wr.set_height_request(24);
        let writing = Motion::new(&wr); writing.set_pose(Pose { open: 0.0, y: 8.0, alpha: 0.0, ..Pose::REST });
        let br = row(8, "answer"); let bar_text = label("", ""); bar_text.set_hexpand(true); bar_text.set_ellipsize(gtk::pango::EllipsizeMode::End); br.append(&bar_text); let bx = icon("window-close-symbolic", t("Cancel")); bx.add_css_class("tiny"); br.append(&bx);
        let bar = Motion::new(&br); bar.set_pose(Pose { open: 0.0, y: 14.0, alpha: 0.0, ..Pose::REST });
        let write = row(4, "write"); let plus = icon("list-add-symbolic", t("Add a file")); plus.set_valign(gtk::Align::End); write.append(&plus);
        let text = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).top_margin(8).bottom_margin(8).left_margin(4).right_margin(4).accepts_tab(false).hexpand(true).build();
        let ts = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vscrollbar_policy(gtk::PolicyType::External).propagate_natural_height(true).max_content_height(150).child(&text).hexpand(true).build();
        let hint = label("", "hint"); hint.set_can_target(false); hint.set_margin_start(8); hint.set_valign(gtk::Align::Center); hint.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let field = gtk::Overlay::new(); field.set_child(Some(&ts)); field.add_overlay(&hint); field.set_valign(gtk::Align::Center); write.append(&field);
        let smile = gtk::MenuButton::builder().icon_name("face-smile-symbolic").tooltip_text(t("Emoji")).valign(gtk::Align::End).direction(gtk::ArrowType::Up).build(); smile.add_css_class("emoji");
        let emoji = gtk::EmojiChooser::new(); smile.set_popover(Some(&emoji)); write.append(&smile);
        let sb = gtk::Button::from_icon_name("go-up-symbolic"); sb.add_css_class("send"); sb.set_tooltip_text(Some(t("Send"))); sb.set_valign(gtk::Align::End);
        let send = Motion::new(&sb).sideways(); send.set_pose(SMALL); write.append(&send);
        let all = col(0, ""); all.set_vexpand(true); all.append(&over); all.append(&writing); all.append(&bar); all.append(&write);

        // one little toolbar, moved to the message under the pointer
        let tools = row(1, "tools"); tools.set_halign(gtk::Align::End); tools.set_valign(gtk::Align::Start); tools.set_margin_end(24);
        let c = Rc::new_cyclic(|me| Chat { all, text, on_news: RefCell::new(Box::new(|_| ())), list, page, scroll, gliding: RefCell::default(), hint, send, writing, jump, stick: Cell::new(true), bar, bar_text, doing: Cell::new(Doing::Nothing), tools, pointed: Cell::new(0), held: Cell::new(false),
            talk: RefCell::new(story()), shown: RefCell::default(), at: Cell::new(0), next: Cell::new(100), last: Cell::new(None), me: me.clone() });
        for e in ["👍", "😂", "❤️"] { let b = gtk::Button::with_label(e); b.add_css_class("quick"); let w = c.me.clone(); b.connect_clicked(move |_| if let Some(c) = w.upgrade() { c.like(c.pointed.get(), e, true) }); c.tools.append(&b) }
        let more = gtk::MenuButton::builder().icon_name("face-smile-symbolic").tooltip_text(t("React")).build(); let mc = gtk::EmojiChooser::new(); more.set_popover(Some(&mc)); c.tools.append(&more);
        let w = c.me.clone(); mc.connect_emoji_picked(move |_, e| if let Some(c) = w.upgrade() { c.like(c.pointed.get(), e, true) });
        let w = c.me.clone(); mc.connect_visible_notify(move |p| if let Some(c) = w.upgrade() { c.held.set(p.is_visible()) });
        for (n, tip, f) in [("mail-reply-sender-symbolic", "Answer", Chat::answer as fn(&Rc<Chat>, u64)), ("edit-copy-symbolic", "Copy", Chat::copy), ("document-edit-symbolic", "Edit", Chat::edit), ("user-trash-symbolic", "Delete", Chat::delete)] {
            let b = icon(n, t(tip)); b.add_css_class("tiny"); b.set_widget_name(tip); let w = c.me.clone(); b.connect_clicked(move |_| if let Some(c) = w.upgrade() { f(&c, c.pointed.get()) }); c.tools.append(&b);
        }
        let on = |b: &gtk::Button, f: fn(&Rc<Self>)| { let w = c.me.clone(); b.connect_clicked(move |_| if let Some(c) = w.upgrade() { f(&c) }); };
        on(&sb, Self::say); on(&bx, |c| c.stop(true)); on(&jb, |c| { c.stick.set(true); c.down(520) });
        let w = c.me.clone(); c.text.buffer().connect_changed(move |b| if let Some(c) = w.upgrade() { let any = b.char_count() > 0; c.hint.set_visible(!any); c.send.spring(if any { Pose::REST } else { SMALL }, 0.6, 430.0) });
        let k = gtk::EventControllerKey::new(); let w = c.me.clone();
        k.connect_key_pressed(move |_, key, _, m| { let Some(c) = w.upgrade() else { return glib::Propagation::Proceed };
            match key {
                gdk::Key::Return | gdk::Key::KP_Enter if !m.contains(gdk::ModifierType::SHIFT_MASK) => c.say(),
                gdk::Key::Escape if c.doing.get() != Doing::Nothing => c.stop(true),
                gdk::Key::Up if c.text.buffer().char_count() == 0 => { let id = c.talk.borrow()[c.at.get()].iter().rev().find(|m| m.mine).map(|m| m.id); if let Some(id) = id { c.edit(id) } }      // as in Discord: arrow up edits the last one
                _ => return glib::Propagation::Proceed } glib::Propagation::Stop });
        c.text.add_controller(k);
        let tx = c.text.clone(); emoji.connect_emoji_picked(move |_, e| { tx.buffer().insert_at_cursor(e); tx.grab_focus(); });
        let w = c.me.clone(); c.scroll.vadjustment().connect_value_changed(move |a| if let Some(c) = w.upgrade() {
            let far = a.upper() - a.page_size() - a.value() > 260.0; if far != c.jump.can_target() { c.jump.set_can_target(far); c.jump.spring(if far { Pose::REST } else { Pose { y: 18.0, alpha: 0.0, scale: 0.9, ..Pose::REST } }, 0.75, 320.0) }
            if c.gliding.borrow().as_ref().is_none_or(|g| g.state() != adw::AnimationState::Playing) { c.stick.set(!far) }
        });
        // when the chat gets smaller (a stream opens above it), stay at the newest message
        let w = c.me.clone(); c.scroll.vadjustment().connect_page_size_notify(move |a| if let Some(c) = w.upgrade() && c.stick.get() { a.set_value(a.upper()) });
        c.fill(); c
    }

    /// To another channel: the page steps aside and the new one comes in from the same direction.
    pub fn go(&self, to: usize) {
        let from = self.at.replace(to); let d = if to > from { 1.0 } else { -1.0 }; let w = self.me.clone(); self.stop(false);
        self.page.ease(Pose { y: -14.0 * d, alpha: 0.0, ..Pose::REST }, 90, move || if let Some(c) = w.upgrade() { c.fill(); c.page.set_pose(Pose { y: 24.0 * d, alpha: 0.0, ..Pose::REST }); c.page.spring(Pose::REST, 0.88, 300.0) });
        self.text.grab_focus();
    }
    pub fn at(&self) -> usize { self.at.get() }

    fn fill(self: &Rc<Self>) {
        let c = t(ROOMS[self.at.get()]); self.hint.set_text(&t1("Message #{}", c)); self.point(None);
        while let Some(x) = self.list.first_child() { self.list.remove(&x) } self.shown.borrow_mut().clear();
        let h = col(4, "msg"); let big = label("#", "big"); big.set_halign(gtk::Align::Start); big.set_xalign(0.5); h.append(&big); h.append(&label(&t1("This is the start of #{}", c), "start")); h.append(&label(t("Links are only text. Nothing is contacted until you click."), "quiet")); self.list.append(&h);
        let day = row(12, "day"); for i in 0..3 { if i == 1 { day.append(&label(t("Today"), "")) } else { let l = gtk::Separator::new(gtk::Orientation::Horizontal); l.set_hexpand(true); l.set_valign(gtk::Align::Center); day.append(&l) } } self.list.append(&day);
        self.last.set(None); for m in self.talk.borrow()[self.at.get()].clone() { self.add(&m, false) }
        self.stick.set(true); let s = self.scroll.clone(); glib::idle_add_local_once(move || { let a = s.vadjustment(); a.set_value(a.upper()) });
    }
    fn find(&self, id: u64) -> Option<Msg> { self.talk.borrow().iter().flatten().find(|m| m.id == id).cloned() }

    fn add(self: &Rc<Self>, m: &Msg, alive: bool) {
        let first = self.last.replace(Some(m.mine)) != Some(m.mine) || m.answers.is_some(); let (n, c) = if m.mine { (t("You"), ME) } else { (t("Friend"), FRIEND) };
        let out = col(3, "msg"); if first { out.add_css_class("first") }
        if let Some(q) = m.answers.and_then(|i| self.find(i)) {
            let r = row(7, "quote"); let hook = row(0, "hook"); hook.set_size_request(24, 9); hook.set_valign(gtk::Align::End); r.append(&hook); let (qn, qc) = if q.mine { (t("You"), ME) } else { (t("Friend"), FRIEND) }; r.append(&Face::new(16, qn, qc)); r.append(&label(qn, "who"));
            let l = label(&q.text, ""); l.set_ellipsize(gtk::pango::EllipsizeMode::End); r.append(&l); r.set_cursor_from_name(Some("pointer")); let g = gtk::GestureClick::new(); let (w, id) = (self.me.clone(), q.id); g.connect_released(move |_, _, _, _| if let Some(c) = w.upgrade() { c.show(id) }); r.add_controller(g); out.append(&r);
        }
        let r = row(13, ""); let v = col(1, ""); v.set_hexpand(true); let mut when = None;
        if first {
            let f = Face::new(40, n, c); f.set_valign(gtk::Align::Start); r.append(&f); let h = row(9, ""); let who = label(n, "who"); h.append(&who); let w = label(&m.at, "when"); w.set_valign(gtk::Align::Baseline); h.append(&w); v.append(&h);
        } else { let g = label(&m.at, "when side"); g.set_width_request(40); g.set_xalign(0.5); g.set_valign(gtk::Align::Center); r.append(&g); when = Some(g) }
        let b = label("", "body"); b.set_markup(&markup(&m.text)); b.set_wrap(true); b.set_wrap_mode(gtk::pango::WrapMode::WordChar); b.set_selectable(true); b.set_focusable(false); if only_emoji(&m.text) { b.add_css_class("huge") } v.append(&b);
        let likes = row(5, "likes"); v.append(&likes); r.append(&v); out.append(&r);
        let card = gtk::Overlay::new(); card.set_child(Some(&out)); let all = Motion::new(&card); self.list.append(&all);
        let e = gtk::EventControllerMotion::new(); let (w, id) = (self.me.clone(), m.id); e.connect_enter(move |_, _, _| if let Some(c) = w.upgrade() { c.point(Some(id)) }); let w = self.me.clone(); e.connect_leave(move |_| if let Some(c) = w.upgrade() && c.pointed.get() == id && !c.held.get() { c.point(None) }); card.add_controller(e);
        if m.edited { b.set_tooltip_text(Some(t("Edited"))) }
        self.shown.borrow_mut().push(Shown { id: m.id, all: all.clone(), body: b, likes, card, when }); self.draw_likes(m, None);
        if alive {
            let near = self.stick.get() || m.mine; all.set_pose(Pose { open: 0.0, y: 18.0, alpha: 0.0, scale: 0.97, x: 0.0 }); all.spring(Pose::REST, 0.82, 330.0); if near { self.stick.set(true); self.down(420) }
        }
    }
    pub fn point(&self, id: Option<u64>) {
        if self.held.get() && id.is_some() { return }
        if let Some(p) = self.tools.parent().and_downcast::<gtk::Overlay>() { p.remove_overlay(&self.tools) }
        for s in self.shown.borrow().iter() { if let Some(w) = &s.when { if Some(s.id) == id { w.add_css_class("seen") } else { w.remove_css_class("seen") } } }
        let Some(id) = id else { return self.pointed.set(0) }; self.pointed.set(id); let mine = self.find(id).is_some_and(|m| m.mine);
        let mut c = self.tools.first_child(); while let Some(x) = c { if matches!(x.widget_name().as_str(), "Edit" | "Delete") { x.set_visible(mine) } c = x.next_sibling() }
        if let Some(s) = self.shown.borrow().iter().find(|s| s.id == id) { s.card.add_overlay(&self.tools); s.card.set_measure_overlay(&self.tools, false) }
    }
    fn draw_likes(&self, m: &Msg, fresh: Option<&str>) {
        let all = self.shown.borrow(); let Some(s) = all.iter().find(|s| s.id == m.id) else { return }; while let Some(x) = s.likes.first_child() { s.likes.remove(&x) } s.likes.set_visible(!m.likes.is_empty());
        for (e, mine, theirs) in &m.likes {
            let b = gtk::Button::with_label(&format!("{e}  {}", *mine as u8 + *theirs as u8)); b.add_css_class("like"); if *mine { b.add_css_class("mine") } let (w, id, em) = (self.me.clone(), m.id, e.clone()); b.connect_clicked(move |_| if let Some(c) = w.upgrade() { c.like(id, &em, true) });
            let x = Motion::new(&b); s.likes.append(&x); if fresh == Some(e.as_str()) { x.set_pose(Pose { scale: 0.3, alpha: 0.0, ..Pose::REST }); x.spring(Pose::REST, 0.45, 420.0) }
        }
    }
    pub fn like(&self, id: u64, e: &str, by_me: bool) {
        let m = { let mut all = self.talk.borrow_mut(); let Some(m) = all.iter_mut().flatten().find(|m| m.id == id) else { return };
            match m.likes.iter_mut().find(|l| l.0 == e) { Some(l) => if by_me { l.1 = !l.1 } else { l.2 = !l.2 }, None => m.likes.push((e.into(), by_me, !by_me)) } m.likes.retain(|l| l.1 || l.2); m.clone() };
        self.draw_likes(&m, Some(e)); if self.stick.get() { self.down(260) }
    }
    fn do_it(&self, d: Doing, s: &str) { self.doing.set(d); self.bar_text.set_markup(s); self.bar.spring(Pose::REST, 0.8, 380.0); self.text.grab_focus(); }
    fn stop(&self, clear: bool) { if clear && matches!(self.doing.get(), Doing::Editing(_)) { self.text.buffer().set_text("") } self.doing.set(Doing::Nothing); self.bar.spring(Pose { open: 0.0, y: 14.0, alpha: 0.0, ..Pose::REST }, 1.0, 420.0) }
    pub fn answer(self: &Rc<Self>, id: u64) { if let Some(m) = self.find(id) { self.do_it(Doing::Answering(id), &format!("{} <b>{}</b>  {}", t("Answering"), if m.mine { t("yourself") } else { t("Friend") }, glib::markup_escape_text(&m.text.replace('\n', " ")))) } }
    fn edit(self: &Rc<Self>, id: u64) { if let Some(m) = self.find(id).filter(|m| m.mine) { self.do_it(Doing::Editing(id), &format!("<b>{}</b>  {}", t("Editing"), t("Esc to cancel"))); self.text.buffer().set_text(&m.text) } }
    fn copy(self: &Rc<Self>, id: u64) { if let Some(m) = self.find(id) { self.all.clipboard().set_text(&m.text) } }
    fn delete(self: &Rc<Self>, id: u64) {
        self.point(None); for r in self.talk.borrow_mut().iter_mut() { r.retain(|m| m.id != id) }
        let i = self.shown.borrow().iter().position(|s| s.id == id); let Some(i) = i else { return }; let s = self.shown.borrow_mut().remove(i); let (l, a) = (self.list.clone(), s.all.clone());
        s.all.ease(Pose { open: 0.0, x: 26.0, alpha: 0.0, scale: 0.96, y: 0.0 }, 240, move || if a.parent().is_some() { l.remove(&a) }); if self.at.get() < 3 { self.last.set(None) }
    }
    /// Glides to an older message and lets it glow for a moment.
    fn show(&self, id: u64) {
        let all = self.shown.borrow(); let Some(s) = all.iter().find(|s| s.id == id) else { return }; let a = self.scroll.vadjustment();
        if let Some(p) = s.all.compute_point(&self.list, &gtk::graphene::Point::new(0.0, 0.0)) { self.stick.set(false); let to = (p.y() as f64 - a.page_size() / 2.5).max(0.0); self.glide(420, move |_| to) }
        let c = s.card.clone(); c.add_css_class("glow"); glib::timeout_add_local_once(Duration::from_millis(1300), move || c.remove_css_class("glow"));
    }
    fn glide(&self, ms: u32, to: impl Fn(&gtk::Adjustment) -> f64 + 'static) {
        let a = self.scroll.vadjustment(); let from = a.value();
        let x = adw::TimedAnimation::new(&self.scroll, 0.0, 1.0, ms, adw::CallbackAnimationTarget::new(move |p| a.set_value(from + (to(&a) - from) * p))); x.set_easing(adw::Easing::EaseOutCubic); if let Some(o) = self.gliding.replace(Some(x.clone())) { o.pause() } x.play();
    }
    fn down(&self, ms: u32) { self.glide(ms, |a| a.upper() - a.page_size()) }

    fn new_msg(&self, mine: bool, text: String, answers: Option<u64>) -> Msg { let id = self.next.get(); self.next.set(id + 1); Msg { id, mine, text, at: clock(), answers, likes: vec![], edited: false } }
    pub fn say(self: &Rc<Self>) {
        let b = self.text.buffer(); let s = b.text(&b.start_iter(), &b.end_iter(), false).trim().to_string(); if s.is_empty() { return } let d = self.doing.get(); b.set_text(""); self.stop(false); let c = self.at.get();
        if let Doing::Editing(id) = d {
            if let Some(m) = self.talk.borrow_mut().iter_mut().flatten().find(|m| m.id == id) { m.edited = m.edited || m.text != s; m.text = s.clone() }
            if let Some(x) = self.shown.borrow().iter().find(|x| x.id == id) { x.body.set_markup(&markup(&s)); x.body.set_tooltip_text(Some(t("Edited"))); let c = x.card.clone(); c.add_css_class("glow"); glib::timeout_add_local_once(Duration::from_millis(700), move || c.remove_css_class("glow")); } return
        }
        let m = self.new_msg(true, s, if let Doing::Answering(i) = d { Some(i) } else { None }); self.talk.borrow_mut()[c].push(m.clone()); self.add(&m, true); let id = m.id;
        let w = self.me.clone(); glib::timeout_add_local_once(Duration::from_millis(900), move || if let Some(x) = w.upgrade() { x.types(true); if id % 2 == 0 { x.like(id, "😂", false) } });
        let w = self.me.clone(); glib::timeout_add_local_once(Duration::from_millis(2900), move || if let Some(x) = w.upgrade() {
            x.types(false); let m = x.new_msg(false, ANSWERS[id as usize % ANSWERS.len()].into(), None); x.talk.borrow_mut()[c].push(m.clone()); if x.at.get() == c { x.add(&m, true) } else { (x.on_news.borrow())(c) }
        });
    }
    fn types(&self, on: bool) { self.writing.spring(if on { Pose::REST } else { Pose { open: 0.0, y: 8.0, alpha: 0.0, ..Pose::REST } }, 0.9, 300.0); if self.stick.get() { self.down(300) } }
}

const ANSWERS: &[&str] = &["haha yes", "Sounds good, give me two minutes", "Look at this https://example.com/article", "One more round?", "The sound is really clear now"];
fn story() -> Vec<Vec<Msg>> {
    let n = Cell::new(0); let m = |mine, at: &str, text: &str, answers, likes: &[(&str, bool, bool)]| { n.set(n.get() + 1); Msg { id: n.get(), mine, text: text.into(), at: at.into(), answers, likes: likes.iter().map(|l| (l.0.into(), l.1, l.2)).collect(), edited: false } };
    vec![vec![m(false, "20:51", "hey, you there?", None, &[]), m(true, "20:52", "yep, just got home", None, &[]), m(true, "20:52", "voice in five?", None, &[("👍", false, true)]), m(false, "20:53", "sure! I'll put the stream on", None, &[]), m(false, "20:58", "https://example.com/article", None, &[]),
              m(false, "20:58", "just a link, no big card in the middle of the chat", None, &[("🎉", true, true), ("❤️", true, false)]), m(true, "20:59", "finally 😄", Some(6), &[])],
         vec![m(false, "19:20", "Red Dead tonight or something short?", None, &[]), m(true, "19:24", "something short, I'm up early", Some(8), &[]), m(false, "21:02", "ok, then I pick", None, &[("😂", true, false)])],
         vec![m(true, "18:03", "The new wallpaper follows the sun", None, &[]), m(false, "18:05", "that looks so calm", None, &[]), m(false, "18:05", "😍", None, &[])]]
}
