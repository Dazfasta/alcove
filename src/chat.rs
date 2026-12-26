//! The conversation: messages, answers, reactions, the box you write in.
use crate::{face::{Dots, Face}, kit::*, motion::{Motion, Pose}, words::{t, t1}};
use adw::prelude::*;
use gtk::{gdk, glib};
use alcove_core::{keys::Public, node::{BIGGEST, Do}, talk::{Change, Hash, Id, Msg}};
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::{Rc, Weak}, sync::Arc, time::{Duration, Instant}};
pub type Tell = tokio::sync::mpsc::UnboundedSender<Do>;

struct Shown { id: Id, mine: bool, with: Option<Public>, nr: u64, all: Motion, body: gtk::Label, likes: gtk::Box, card: gtk::Overlay, when: Option<gtk::Label> }
#[derive(Clone, Copy, PartialEq)]
enum Doing { Nothing, Answering(Id), Editing(Id) }

pub struct Chat {
    pub all: gtk::Box, pub text: gtk::TextView, tell: Tell, me_name: RefCell<String>, others: RefCell<Vec<(Public, String, Color)>>, writers: RefCell<Vec<(Public, Instant)>>, delivered: Cell<u64>, pics: RefCell<HashMap<Hash, gdk::Texture>>, turn: (async_channel::Sender<()>, async_channel::Receiver<()>), waiting: RefCell<Vec<(Hash, Box<dyn Fn(&Arc<Vec<u8>>)>)>>, typed: Cell<Option<Instant>>, typing: Cell<u32>, writes: gtk::Label, day: RefCell<String>,
    list: gtk::Box, page: Motion, scroll: gtk::ScrolledWindow, gliding: RefCell<Option<adw::TimedAnimation>>, hint: gtk::Label, send: gtk::Button, writing: Motion, jump: Motion, stick: Cell<bool>,
    /// Not all of the channel is in the window: `cut` when the newest are missing, `whole` when it goes back to the very first. And where the next row goes, when not at the end.
    cut: Cell<bool>, whole: Cell<bool>, below: RefCell<Option<gtk::Widget>>, rest: RefCell<Option<glib::SourceId>>, rush: Cell<(Option<Instant>, u32)>,
    /// The first message in sight, and how far down it begins.
    reads: Cell<Option<(Id, f64)>>, bar: Motion, bar_text: gtk::Label, doing: Cell<Doing>, tools: gtk::Box, pointed: Cell<Id>, wanted: Cell<Option<Option<Id>>>, held: Cell<bool>,
    talk: RefCell<Vec<Msg>>, shown: RefCell<Vec<Shown>>, at: Cell<usize>, last: Cell<Option<Option<Public>>>, /// How far each of them has got, what was there when Alcove started, and what I have begun to write elsewhere.
    reached: RefCell<HashMap<Public, u64>>, before: Cell<u64>, drafts: RefCell<HashMap<usize, String>>, /// A right click on somebody.
    pub on_person: RefCell<Option<Box<dyn Fn(Public, &gtk::Widget)>>>, me: Weak<Chat>,
}
pub const ROOMS: [&str; 3] = ["general", "games", "pictures"];
/// So many messages are put in the window at a time, a few screens full. More come by themselves when you scroll to where they begin.
const MANY: usize = 100;

/// Links can be clicked, and that is all: nothing is looked up, and there is no preview.
fn markup(s: &str) -> String {
    s.split_inclusive(char::is_whitespace).map(|w| {
        let (word, space) = w.split_at(w.trim_end().len()); let e = glib::markup_escape_text(word);
        if word.starts_with("https://") || word.starts_with("http://") { format!("<a href=\"{e}\" title=\"{e}\">{e}</a>{space}") } else { format!("{e}{space}") }
    }).collect()
}
/// One to three emoji on their own are shown big.
fn only_emoji(s: &str) -> bool { let n = s.chars().filter(|c| !matches!(c, '\u{fe0f}' | '\u{200d}' | ' ')).count(); n > 0 && n <= 3 && s.chars().all(|c| c as u32 > 0x2190) }

fn room(at: usize) -> u8 { if at < ROOMS.len() { at as u8 } else { 0 } }
impl Chat {
    /// Where a message belongs: a channel, or, after the channels, one of the others. They stand in the order they came.
    fn spot(&self, m: &Msg) -> usize { match m.with { None => m.room as usize, Some(w) => self.others.borrow().iter().position(|o| o.0 == w).map_or(usize::MAX, |i| ROOMS.len() + i) } }
    /// Whom I write to when it is not a channel.
    pub fn peer(&self, at: usize) -> Option<Public> { self.others.borrow().get(at.checked_sub(ROOMS.len())?).map(|o| o.0) }
    /// Sends to a channel or to one person. When it is not clear to whom, it goes nowhere.
    fn send_to(&self, at: usize, d: Do) { let d = if at < ROOMS.len() { d } else if let Some(w) = self.peer(at) { Do::Private(w, Box::new(d)) } else { return }; let _ = self.tell.send(d); }
    fn title(&self, at: usize) -> String { if at < ROOMS.len() { format!("#{}", t(ROOMS[at])) } else { self.name(self.peer(at)).0 } }
    pub fn private_with(&self, w: &Public) -> bool { self.talk.borrow().iter().any(|m| m.with == Some(*w)) }
    /// They have got everything up to here.
    pub fn reached(&self, w: Public, n: u64) { self.reached.borrow_mut().insert(w, n); for s in self.shown.borrow().iter() { if s.mine && s.with == Some(w) && s.nr <= n { s.card.remove_css_class("wait") } } }
    fn waits(&self, m: &Msg) -> bool { m.mine && match m.with { None => m.nr > self.delivered.get(), Some(w) => m.nr > self.reached.borrow().get(&w).copied().unwrap_or(self.before.get()) } }
    pub fn new(tell: Tell) -> Rc<Self> {
        let list = col(0, ""); list.set_valign(gtk::Align::End); list.set_vexpand(true); list.set_margin_bottom(8);
        let page = Motion::new(&list); page.set_vexpand(true);
        let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(120).child(&page).build(); scroll.add_css_class("chat");
        let jb = gtk::Button::new(); jb.add_css_class("osd"); jb.add_css_class("circular"); let jr = row(7, ""); let jl = label(t("To the latest"), ""); jl.set_margin_start(8); jr.append(&jl); jr.set_margin_end(8); jr.append(&gtk::Image::from_icon_name("go-down-symbolic")); jb.set_child(Some(&jr));
        let jump = Motion::new(&jb); jump.set_halign(gtk::Align::Center); jump.set_valign(gtk::Align::End); jump.set_margin_bottom(10); jump.set_pose(Pose { y: 18.0, alpha: 0.0, scale: 0.9, ..Pose::REST }); jump.set_can_target(false);
        let over = gtk::Overlay::new(); over.set_child(Some(&scroll)); over.add_overlay(&jump); over.set_vexpand(true);
        let wr = row(7, "dim-label caption"); wr.set_margin_start(24); wr.append(&Dots::new()); let writes = label("", ""); wr.append(&writes); wr.set_height_request(24);
        let writing = Motion::new(&wr); writing.set_pose(Pose { open: 0.0, y: 8.0, alpha: 0.0, ..Pose::REST });
        let br = row(8, "dim-label"); br.set_margin_start(24); br.set_margin_end(18); let bar_text = label("", ""); bar_text.set_hexpand(true); bar_text.set_ellipsize(gtk::pango::EllipsizeMode::End); br.append(&bar_text); let bx = icon("window-close-symbolic", t("Cancel")); br.append(&bx);
        let bar = Motion::new(&br); bar.set_pose(Pose { open: 0.0, y: 14.0, alpha: 0.0, ..Pose::REST });
        let write = row(8, ""); write.set_margin_start(18); write.set_margin_end(18); write.set_margin_top(6); write.set_margin_bottom(12); let plus = icon("mail-attachment-symbolic", t("Add a file")); plus.set_valign(gtk::Align::End); write.append(&plus);
        let text = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).top_margin(7).bottom_margin(7).left_margin(4).right_margin(4).accepts_tab(false).hexpand(true).build();
        let ts = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vscrollbar_policy(gtk::PolicyType::External).propagate_natural_height(true).max_content_height(150).child(&text).hexpand(true).build();
        let hint = label("", "dim-label"); hint.set_can_target(false); hint.set_margin_start(10); hint.set_valign(gtk::Align::Center); hint.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let field = gtk::Overlay::new(); field.add_css_class("field"); field.set_child(Some(&ts)); field.add_overlay(&hint); field.set_valign(gtk::Align::Center); write.append(&field);
        let smile = gtk::MenuButton::builder().icon_name("face-smile-symbolic").tooltip_text(t("Emoji")).valign(gtk::Align::End).direction(gtk::ArrowType::Up).build(); smile.add_css_class("flat");
        write.append(&smile);
        let sb = gtk::Button::from_icon_name("go-up-symbolic"); sb.add_css_class("suggested-action"); sb.add_css_class("circular"); sb.set_sensitive(false); sb.set_tooltip_text(Some(t("Send"))); sb.set_valign(gtk::Align::End);
        let send = sb.clone(); write.append(&send);
        let all = col(0, ""); all.set_vexpand(true); all.append(&over); all.append(&writing); all.append(&bar); all.append(&write);

        // one little toolbar, moved to the message under the pointer
        let tools = row(1, "tools"); tools.set_halign(gtk::Align::End); tools.set_valign(gtk::Align::Start); tools.set_margin_end(24);
        let turn = async_channel::bounded(1); let _ = turn.0.try_send(());      // big pictures are unpacked one at a time
        let c = Rc::new_cyclic(|me| Chat { all, text, tell, me_name: RefCell::default(), others: RefCell::default(), writers: RefCell::default(), delivered: Cell::new(0), pics: RefCell::default(), turn, waiting: RefCell::default(), typed: Cell::new(None), typing: Cell::new(0), writes, day: RefCell::default(), list, page, scroll, gliding: RefCell::default(), hint, send, writing, jump, stick: Cell::new(true), cut: Cell::new(false), whole: Cell::new(true), below: RefCell::default(), rest: RefCell::default(), rush: Cell::new((None, 0)), reads: Cell::new(None), bar, bar_text, doing: Cell::new(Doing::Nothing), tools, pointed: Cell::new(0), wanted: Cell::new(None), held: Cell::new(false),
            talk: RefCell::default(), shown: RefCell::default(), at: Cell::new(0), reached: RefCell::default(), before: Cell::new(0), drafts: RefCell::default(), on_person: RefCell::default(), last: Cell::new(None), me: me.clone() });
        for e in ["👍", "😂", "❤️"] { let b = gtk::Button::with_label(e); b.set_focus_on_click(false); b.add_css_class("flat"); let w = c.me.clone(); b.connect_clicked(move |_| if let Some(c) = w.upgrade() { c.like(c.pointed.get(), e) }); c.tools.append(&b) }
        let more = gtk::MenuButton::builder().icon_name("face-smile-symbolic").tooltip_text(t("React")).build(); more.add_css_class("flat"); c.tools.append(&more);
        let (w, v) = (c.me.clone(), c.me.clone()); emoji_list(&more, move |e| if let Some(c) = w.upgrade() { c.like(c.pointed.get(), e) }, move |open| if let Some(c) = v.upgrade() { c.held.set(open) });
        for (n, tip, f) in [("mail-reply-sender-symbolic", "Answer", Chat::answer as fn(&Rc<Chat>, Id)), ("edit-copy-symbolic", "Copy", Chat::copy), ("document-edit-symbolic", "Edit", Chat::edit), ("user-trash-symbolic", "Delete", Chat::delete)] {
            let b = icon(n, t(tip)); b.set_focus_on_click(false); b.set_widget_name(tip); let w = c.me.clone(); b.connect_clicked(move |_| if let Some(c) = w.upgrade() { f(&c, c.pointed.get()) }); c.tools.append(&b);
        }
        let on = |b: &gtk::Button, f: fn(&Rc<Self>)| { let w = c.me.clone(); b.connect_clicked(move |_| if let Some(c) = w.upgrade() { f(&c) }); };
        on(&plus, Self::pick); on(&sb, Self::say); on(&bx, |c| c.stop(true)); on(&jb, |c| if c.cut.get() { c.fill(); c.page.set_pose(Pose { y: 24.0, alpha: 0.0, ..Pose::REST }); c.page.spring(Pose::REST, 0.88, 300.0) } else { c.stick.set(true); c.down(520) });
        let w = c.me.clone(); c.text.buffer().connect_changed(move |b| if let Some(c) = w.upgrade() { let any = b.char_count() > 0; c.hint.set_visible(!any); c.send.set_sensitive(any); if any && c.typed.get().is_none_or(|t| t.elapsed() > Duration::from_secs(3)) { c.typed.set(Some(Instant::now())); c.send_to(c.at.get(), Do::Typing(true)); } if !any && c.typed.take().is_some() { c.send_to(c.at.get(), Do::Typing(false)); } });
        let k = gtk::EventControllerKey::new(); let w = c.me.clone();
        k.connect_key_pressed(move |_, key, _, m| { let Some(c) = w.upgrade() else { return glib::Propagation::Proceed };
            match key {
                gdk::Key::Return | gdk::Key::KP_Enter if !m.contains(gdk::ModifierType::SHIFT_MASK) => c.say(),
                gdk::Key::Escape if c.doing.get() != Doing::Nothing => c.stop(true),
                gdk::Key::Up if c.text.buffer().char_count() == 0 => { let id = c.talk.borrow().iter().rev().find(|m| m.mine && c.spot(m) == c.at.get() && m.file.is_none()).map(|m| m.id); if let Some(id) = id { c.edit(id) } }      // as in Discord: arrow up edits the last one
                _ => return glib::Propagation::Proceed } glib::Propagation::Stop });
        c.text.add_controller(k);
        let tx = c.text.clone(); emoji_list(&smile, move |e| { tx.buffer().insert_at_cursor(e); tx.grab_focus(); }, |_| ());
        let w = c.me.clone(); c.scroll.vadjustment().connect_value_changed(move |a| if let Some(c) = w.upgrade() {
            let far = c.cut.get() || a.upper() - a.page_size() - a.value() > 260.0; c.reads.set(c.seen_first().or(c.reads.get())); c.more_soon(); if far != c.jump.can_target() { c.jump.set_can_target(far); c.jump.spring(if far { Pose::REST } else { Pose { y: 18.0, alpha: 0.0, scale: 0.9, ..Pose::REST } }, 0.75, 320.0) }
            if !c.glides() { c.stick.set(!far) }
        });
        // when the list gets longer, or the chat smaller because a stream opens above it
        let w = c.me.clone(); c.scroll.vadjustment().connect_upper_notify(move |_| if let Some(c) = w.upgrade() { c.hold() }); let w = c.me.clone(); c.scroll.vadjustment().connect_page_size_notify(move |_| if let Some(c) = w.upgrade() { c.hold() });
        // pictures can be pasted and files dropped
        let w = c.me.clone(); c.text.connect_paste_clipboard(move |t| if let Some(c) = w.upgrade() { let b = t.clipboard(); if b.formats().contains_type(gdk::Texture::static_type()) && !b.formats().contains_type(glib::Type::STRING) { let (w, to) = (c.me.clone(), c.at.get()); glib::spawn_future_local(async move { if let (Ok(Some(x)), Some(c)) = (b.read_texture_future().await, w.upgrade()) { c.send_bytes("picture.png".into(), x.save_to_png_bytes().to_vec(), to) } }); } });
        let d = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY); let w = c.me.clone(); d.connect_drop(move |_, v, _, _| { if let (Ok(l), Some(c)) = (v.get::<gdk::FileList>(), w.upgrade()) { for f in l.files() { c.send_file(f, c.at.get()) } } true }); c.all.add_controller(d);
        c.fill(); c
    }
    pub fn names(self: &Rc<Self>, me: &str, others: Vec<(Public, String, Color)>) { if *self.me_name.borrow() == me && *self.others.borrow() == others { return } self.me_name.replace(me.into()); self.others.replace(others); self.again() }
    pub fn start(self: &Rc<Self>, msgs: Vec<Msg>) { self.before.set(msgs.iter().filter(|m| m.mine).map(|m| m.nr).max().unwrap_or(0)); self.reached.borrow_mut().clear(); self.drafts.borrow_mut().clear(); self.talk.replace(msgs); self.fill() }
    /// Who said it, and their colour.
    fn name(&self, who: Option<Public>) -> (String, Color) { match who { None => (self.me_name.borrow().clone(), ME), Some(w) => self.others.borrow().iter().find(|o| o.0 == w).map_or_else(|| (t("Friend").to_string(), FRIEND), |o| (o.1.clone(), o.2)) } }
    /// Somebody writes, or stops.
    pub fn writing(self: &Rc<Self>, who: Public, on: bool) { let n = { let mut w = self.writers.borrow_mut(); w.retain(|x| x.0 != who && x.1.elapsed() < Duration::from_secs(7)); if on { w.push((who, Instant::now())) } w.iter().map(|w| self.name(Some(w.0)).0).collect::<Vec<_>>().join(", ") }; if !n.is_empty() { self.writes.set_text(&t1("{} is writing", &n)) } self.types(!n.is_empty()) }
    pub fn delivered(&self, n: u64) { self.delivered.set(n); for s in self.shown.borrow().iter() { if s.mine && s.with.is_none() && s.nr <= n { s.card.remove_css_class("wait") } } }
    /// The engine says that something in the conversation changed. Gives the room when it is a new message that isn't shown.
    pub fn hear(self: &Rc<Self>, c: Change, m: Option<Msg>) -> Option<usize> {
        match (c, m) {
            (Change::New(_), Some(m)) => { let at = self.spot(&m); let here = at == self.at.get(); let last = self.talk.borrow().iter().rev().find(|l| self.spot(l) == at).is_none_or(|l| (l.at, l.id) < (m.at, m.id)); { let mut t = self.talk.borrow_mut(); let i = t.partition_point(|x| (x.at, x.id) <= (m.at, m.id)); t.insert(i, m.clone()); }
                 if here && !self.rushes() { if !last { self.again() } else if self.cut.get() { if m.mine { self.fill() } } else if self.stick.get() && self.shown.borrow().len() >= 3 * MANY { self.fill() /* a long evening: the oldest leave the window */ } else { self.add(&m, true) } }
                 return (!m.mine && !here).then_some(at) }
            (Change::Edited(id), Some(m)) => { self.put(&m); if let Some(x) = self.shown.borrow().iter().find(|x| x.id == id) { x.body.set_markup(&markup(&m.text)); x.body.set_tooltip_text(Some(t("Edited"))); if only_emoji(&m.text) { x.body.add_css_class("huge") } else { x.body.remove_css_class("huge") } let c = x.card.clone(); c.add_css_class("glow"); glib::timeout_add_local_once(Duration::from_millis(700), move || c.remove_css_class("glow")); } }
            (Change::Liked(_, e), Some(m)) => { self.put(&m); self.draw_likes(&m, Some(&e)); if self.stick.get() { self.down(260) } }
            (Change::Gone(id), _) => { self.talk.borrow_mut().retain(|m| m.id != id); self.vanish(id) } _ => {}
        } None
    }
    fn put(&self, m: &Msg) { if let Some(x) = self.talk.borrow_mut().iter_mut().find(|x| x.id == m.id) { *x = m.clone() } }
    pub fn file(&self, h: Hash, b: Arc<Vec<u8>>) { self.waiting.borrow().iter().filter(|w| w.0 == h).for_each(|w| (w.1)(&b)); self.waiting.borrow_mut().retain(|w| w.0 != h); if self.stick.get() { self.down(260) } }
    fn want(&self, h: Hash, then: impl Fn(&Arc<Vec<u8>>) + 'static) { self.waiting.borrow_mut().push((h, Box::new(then))); let _ = self.tell.send(Do::Want(h)); }
    fn pick(self: &Rc<Self>) { let (w, to) = (self.me.clone(), self.at.get()); gtk::FileDialog::new().open(self.all.root().and_downcast_ref::<gtk::Window>(), gtk::gio::Cancellable::NONE, move |f| if let (Ok(f), Some(c)) = (f, w.upgrade()) { c.send_file(f, to) }) }
    /// `to` is where I was when I chose it, however long it takes to read.
    fn send_file(self: &Rc<Self>, f: gtk::gio::File, to: usize) { let w = self.me.clone(); glib::spawn_future_local(async move { let name = f.basename().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let size = f.query_info_future("standard::size", gtk::gio::FileQueryInfoFlags::NONE, glib::Priority::DEFAULT).await.map_or(0, |i| i.size() as u64); let Some(c) = w.upgrade() else { return }; if size > BIGGEST { return c.too_big() } match f.load_contents_future().await { Ok((b, _)) => c.send_bytes(name, b.to_vec(), to), Err(_) => c.tell_me(t("That could not be read. A folder has to be packed into one file first.")) } }); }
    fn tell_me(&self, s: &str) { self.bar_text.set_text(s); self.bar.spring(Pose::REST, 0.8, 380.0) }
    pub fn too_big(&self) { self.tell_me(t("That file is too big. 100 MB is the most.")) }
    fn send_bytes(&self, name: String, b: Vec<u8>, to: usize) { let picture = kind(&b).is_some(); self.send_to(to, Do::Send { room: room(to), name, bytes: Arc::new(b), picture }); self.stick.set(true) }

    /// To another channel: the page steps aside and the new one comes in from the same direction.
    pub fn go(&self, to: usize) {
        // what I had begun to write stays where I began it
        self.stop(true); let b = self.text.buffer(); let begun = b.text(&b.start_iter(), &b.end_iter(), false).to_string(); b.set_text(""); let from = self.at.replace(to); self.drafts.borrow_mut().insert(from, begun); if let Some(s) = self.drafts.borrow_mut().remove(&to).filter(|s| !s.is_empty()) { b.set_text(&s) }
        let d = if to > from { 1.0 } else { -1.0 }; let w = self.me.clone();
        self.page.ease(Pose { y: -14.0 * d, alpha: 0.0, ..Pose::REST }, 90, move || if let Some(c) = w.upgrade() { c.fill(); c.page.set_pose(Pose { y: 24.0 * d, alpha: 0.0, ..Pose::REST }); c.page.spring(Pose::REST, 0.88, 300.0) });
        self.text.grab_focus();
    }
    pub fn at(&self) -> usize { self.at.get() }

    /// Everything that was said in this channel.
    fn here(&self) -> Vec<Msg> { self.talk.borrow().iter().filter(|m| self.spot(m) == self.at.get()).cloned().collect() }
    /// The channel, at its newest message.
    fn fill(self: &Rc<Self>) { let h = self.here(); self.draw(&h, h.len().saturating_sub(MANY), h.len()); self.stick.set(true); let a = self.scroll.vadjustment(); a.set_value(a.upper()) }
    /// This part of the channel, and nothing else.
    fn draw(self: &Rc<Self>, here: &[Msg], from: usize, to: usize) {
        self.hint.set_text(&if self.at.get() < ROOMS.len() { t1("Message #{}", t(ROOMS[self.at.get()])) } else { t1("Message {}", &self.title(self.at.get())) }); self.point(None);
        self.let_go(&self.list); while let Some(x) = self.list.first_child() { self.list.remove(&x) } self.shown.borrow_mut().clear();
        self.day.replace(String::new()); self.waiting.borrow_mut().clear(); self.last.set(None); self.cut.set(to < here.len()); self.begin(from == 0); for m in &here[from..to] { self.add(m, false) }
    }
    /// What stands at the very top: how the channel began, or a way to what was said before.
    fn begin(self: &Rc<Self>, whole: bool) {
        self.whole.set(whole); let w: gtk::Widget = if whole {
            let (at, c) = (self.at.get(), self.title(self.at.get())); let h = col(4, "msg"); h.append(&label(&if at < ROOMS.len() { t1("This is the start of #{}", t(ROOMS[at])) } else { c }, "title-2")); let l = label(&if at < ROOMS.len() { t("Links are only text. Nothing is contacted until you click.").to_string() } else { t("Only the two of you see this. Nobody else in the room gets it.").to_string() }, "dim-label"); l.set_wrap(true); h.append(&l); h.upcast()
        } else { let b = gtk::Button::with_label(t("Show earlier messages")); b.set_halign(gtk::Align::Center); b.set_margin_top(14); let w = self.me.clone(); b.connect_clicked(move |_| if let Some(c) = w.upgrade() { c.earlier() }); b.upcast() }; self.list.prepend(&w)
    }
    /// The next row: at the end, or below the last one that was put in further up.
    fn lay(&self, w: &impl IsA<gtk::Widget>) { let mut b = self.below.borrow_mut(); if let Some(p) = &mut *b { self.list.insert_child_after(w, Some(p)); *p = w.clone().upcast() } else { self.list.append(w) } }
    /// Draws the same part once more.
    fn again(self: &Rc<Self>) {
        if self.stick.get() { return self.fill() } let h = self.here(); let at = |id: Option<Id>| id.and_then(|i| h.iter().position(|m| m.id == i)); let (a, b) = { let s = self.shown.borrow(); (at(s.first().map(|x| x.id)), at(s.last().map(|x| x.id))) }; let (Some(a), Some(b)) = (a, b) else { return self.fill() };
        self.draw(&h, if self.whole.get() { 0 } else { a }, if self.cut.get() { b + 1 } else { h.len().min(b + 1 + MANY) })
    }
    /// What you are reading keeps its place, whatever comes, goes or grows above it, and at the end the newest stays in sight.
    /// GTK is just placing the list when it tells us how long it has become, and would not look at a new value until something
    /// else happens: so the list is moved here, before anything is drawn.
    fn hold(&self) {
        let a = self.scroll.vadjustment(); let end = (a.upper() - a.page_size()).max(0.0); let to = if self.stick.get() { if self.glides() { return } end } else {
            let Some((id, y)) = self.reads.get() else { return }; let Some(now) = self.shown.borrow().iter().find(|s| s.id == id).and_then(|s| s.all.compute_bounds(&self.list)) else { return }; (now.y() as f64 - y).min(end).max(0.0) };
        if (a.value() - to).abs() > 0.5 { a.set_value(to); let p = &self.page; p.size_allocate(&gtk::Allocation::new(0, -(a.value() as i32), p.width(), p.height()), -1) }
    }
    fn glides(&self) -> bool { self.gliding.borrow().as_ref().is_some_and(|g| g.state() == adw::AnimationState::Playing) }
    /// More of what was said before, above what is there, without the text you are reading moving away.
    fn earlier(self: &Rc<Self>) {
        let h = self.here(); let Some(to) = self.shown.borrow().first().and_then(|s| h.iter().position(|m| m.id == s.id)).filter(|n| *n > 0) else { return }; let from = to.saturating_sub(MANY);
        // the first one so far is drawn once more: what stands above it decides whether it needs a name and a day
        let (day, last, mut rest) = (self.day.take(), self.last.take(), self.shown.take()); let old = rest.remove(0); if self.pointed.get() == old.id { self.point(None) } self.let_go(&old.all); if let Some(d) = old.all.prev_sibling().filter(|d| d.has_css_class("day")) { self.list.remove(&d) } self.list.remove(&old.all);
        if let Some(t) = self.list.first_child() { self.let_go(&t); self.list.remove(&t) } self.begin(from == 0); self.below.replace(self.list.first_child()); for m in &h[from..=to] { self.add(m, false) } self.below.take();
        if !rest.is_empty() { self.day.replace(day); self.last.set(last) } self.shown.borrow_mut().append(&mut rest);
    }
    /// And what came after, below it, when the window does not go all the way to the newest.
    fn later(self: &Rc<Self>) { let h = self.here(); let Some(n) = self.shown.borrow().last().and_then(|s| h.iter().position(|m| m.id == s.id)) else { return self.fill() }; let to = h.len().min(n + 1 + MANY); for m in &h[n + 1..to] { self.add(m, false) } self.cut.set(to < h.len()) }
    /// Which way there is more to show close by.
    fn near(&self) -> (bool, bool) { let a = self.scroll.vadjustment(); (!self.whole.get() && a.value() < a.page_size(), self.cut.get() && a.upper() - a.page_size() - a.value() < a.page_size()) }
    /// It is put in when the scrolling has come to rest: a list that grows under a moving finger jumps.
    fn more_soon(&self) {
        if let Some(id) = self.rest.take() { id.remove() } if self.near() == (false, false) { return } let w = self.me.clone();
        self.rest.replace(Some(glib::timeout_add_local_once(Duration::from_millis(120), move || if let Some(c) = w.upgrade() {
            c.rest.take(); let holds = c.scroll.native().and_then(|n| n.surface()).zip(c.scroll.display().default_seat().and_then(|s| s.pointer())).and_then(|(s, p)| s.device_position(&p)).is_some_and(|p| p.2.contains(gdk::ModifierType::BUTTON1_MASK)); if holds { return c.more_soon() }
            let (up, down) = c.near(); if up || down { /* a fling that is still gliding would throw the list back to where it was */ c.scroll.set_kinetic_scrolling(false); c.scroll.set_kinetic_scrolling(true) } if up { c.earlier() } else if down { c.later() }
        })));
    }
    /// Many at once, after a night away: they are drawn together, when the last of them has come.
    fn rushes(self: &Rc<Self>) -> bool {
        let (t, n) = self.rush.get(); if t.is_none_or(|t| t.elapsed() > Duration::from_millis(100)) { self.rush.set((Some(Instant::now()), 1)); return false } self.rush.set((t, n + 1)); if n < 30 { return false }
        if n == 30 { let w = self.me.clone(); glib::timeout_add_local_once(Duration::from_millis(100), move || if let Some(c) = w.upgrade() { c.rush.set((None, 0)); c.again() }); } true
    }
    fn seen_first(&self) -> Option<(Id, f64)> { let s = self.shown.borrow(); let v = self.scroll.vadjustment().value(); let at = |x: &Shown| x.all.compute_bounds(&self.list).map_or((0.0, 0.0), |r| (r.y() as f64, (r.y() + r.height()) as f64)); s.get(s.partition_point(|x| at(x).1 <= v + 1.0)).map(|x| (x.id, at(x).0 - v)) }
    /// The newest first, from every channel. Only looks in what is on this computer.
    pub fn search(&self, what: &str) -> Vec<(Id, usize, String, String)> {
        let what = what.trim().to_lowercase(); if what.is_empty() { return vec![] } self.talk.borrow().iter().rev().filter(|m| m.text.to_lowercase().contains(&what) || m.file.as_ref().is_some_and(|f| f.name.to_lowercase().contains(&what))).take(60)
            .map(|m| { let d = glib::DateTime::from_unix_local(m.at as i64 / 1000).ok().map(|d| format!("{} {}", crate::words::date(&d), d.format("%H:%M").unwrap_or_default())).unwrap_or_default(); (m.id, self.spot(m), format!("{} · {} · {d}", self.name(m.who).0, self.title(self.spot(m))), says(m)) }).collect()
    }
    /// Goes to a message that search found, however old it is.
    pub fn to(self: &Rc<Self>, id: Id) {
        if !self.shown.borrow().iter().any(|x| x.id == id) { let h = self.here(); let Some(n) = h.iter().position(|m| m.id == id) else { return }; self.draw(&h, n.saturating_sub(MANY / 2), h.len().min(n + MANY / 2)) } self.stick.set(false);
        let w = self.me.clone(); glib::timeout_add_local_once(Duration::from_millis(90), move || if let Some(c) = w.upgrade() { c.stick.set(false); c.show(id) });
    }
    #[cfg(feature = "film")] pub fn heads(&self) -> String { self.shown.borrow().iter().map(|s| if s.when.is_none() { "H" } else { "." }).collect() }
    #[cfg(feature = "film")] pub fn drop_first(self: &Rc<Self>) { let id = self.shown.borrow().iter().find(|s| s.mine && s.when.is_none()).unwrap().id; self.delete(id) }
    #[cfg(feature = "film")] pub fn press_edit(self: &Rc<Self>) { let id = self.shown.borrow().iter().rev().find(|s| s.mine).unwrap().id; self.edit(id) }
    #[cfg(feature = "film")] pub fn writes(&self) -> bool { self.writing.pose().alpha > 0.5 }
    #[cfg(feature = "film")] pub fn scroll_to(&self, s: &str) -> String { let a = self.scroll.vadjustment(); if let Ok(v) = s.parse() { self.stick.set(false); a.set_value(v); self.stick.set(!self.cut.get() && a.upper() - a.page_size() - a.value() < 260.0) } format!("{:.0}", a.value()) }
    #[cfg(feature = "film")] pub fn press_jump(&self) -> String { let y = self.jump.can_target(); if let Some(b) = self.jump.first_child().and_downcast::<gtk::Button>().filter(|_| y) { b.emit_clicked() } y.to_string() }
    #[cfg(feature = "film")] pub fn place(&self) -> String { self.shown.borrow().iter().filter_map(|x| x.all.compute_bounds(&self.scroll).map(|r| (r, x.id))).find(|(r, _)| r.y() + r.height() > 1.0).map_or("-".into(), |(r, id)| format!("{:.0} {}", r.y(), self.find(id).map_or(String::new(), |m| m.text))) }
    #[cfg(feature = "film")] pub fn kept(&self) -> usize { weight(&self.pics.borrow()) }
    #[cfg(feature = "film")] pub fn shown(&self) -> usize { self.shown.borrow().len() }
    #[cfg(feature = "film")] pub fn press_earlier(self: &Rc<Self>) { self.earlier() }
    #[cfg(feature = "film")] pub fn seen(&self, id: Id) -> bool { let a = self.scroll.vadjustment(); self.shown.borrow().iter().find(|x| x.id == id).and_then(|x| x.all.compute_point(&self.list, &gtk::graphene::Point::zero())).is_some_and(|p| { let y = p.y() as f64; y >= a.value() - 5.0 && y <= a.value() + a.page_size() }) }
    fn find(&self, id: Id) -> Option<Msg> { self.talk.borrow().iter().find(|m| m.id == id).cloned() }

    fn add(self: &Rc<Self>, m: &Msg, alive: bool) {
        let date = glib::DateTime::from_unix_local(m.at as i64 / 1000).ok(); let d = date.as_ref().and_then(|d| d.format("%F").ok()).map(|s| s.to_string()).unwrap_or_default(); let at = date.as_ref().and_then(|d| d.format("%H:%M").ok()).map(|s| s.to_string()).unwrap_or_default();
        if *self.day.borrow() != d { let now = glib::DateTime::now_local().ok(); let is = |k: i32| now.as_ref().and_then(|n| n.add_days(k).ok()).and_then(|n| n.format("%F").ok()).is_some_and(|n| n == d.as_str()); let s = if is(0) { t("Today").to_string() } else if is(-1) { t("Yesterday").to_string() } else { date.as_ref().map(crate::words::date).unwrap_or_default() };
            let day = row(12, "day dim-label caption-heading"); for i in 0..3 { if i == 1 { day.append(&label(&s, "")) } else { let l = gtk::Separator::new(gtk::Orientation::Horizontal); l.set_hexpand(true); l.set_valign(gtk::Align::Center); day.append(&l) } } self.lay(&day); self.day.replace(d); self.last.set(None) }
        let first = self.last.replace(Some(m.who)) != Some(m.who) || m.answers.is_some(); let (n, c) = self.name(m.who);
        let out = col(3, "msg"); if first { out.add_css_class("first") }
        if let Some(q) = m.answers.and_then(|i| self.find(i)) {
            let r = row(7, "quote dim-label"); let hook = row(0, "hook"); hook.set_size_request(24, 9); hook.set_valign(gtk::Align::End); r.append(&hook); let (qn, qc) = self.name(q.who); r.append(&Face::new(16, &qn, qc).of(q.who)); r.append(&label(&qn, "heading"));
            let l = label(&says(&q), ""); l.set_ellipsize(gtk::pango::EllipsizeMode::End); r.append(&l); r.set_cursor_from_name(Some("pointer")); let g = gtk::GestureClick::new(); let (w, id) = (self.me.clone(), q.id); g.connect_released(move |_, _, _, _| if let Some(c) = w.upgrade() { c.to(id) }); r.add_controller(g); out.append(&r);
        }
        let r = row(13, ""); let v = col(1, ""); v.set_hexpand(true); let mut when = None;
        if first {
            let f = Face::new(40, &n, c).of(m.who); f.set_valign(gtk::Align::Start); r.append(&f); let h = row(9, ""); let who = label(&n, "heading"); h.append(&who); if let Some(p) = m.who { for x in [f.upcast_ref::<gtk::Widget>(), who.upcast_ref()] { let g = gtk::GestureClick::builder().button(3).build(); let me = self.me.clone(); g.connect_pressed(move |g, _, _, _| if let (Some(c), Some(x)) = (me.upgrade(), g.widget()) && let Some(f) = &*c.on_person.borrow() { f(p, &x) }); x.add_controller(g); } } let w = label(&at, "dim-label caption"); w.set_valign(gtk::Align::Baseline); h.append(&w); v.append(&h);
        } else { let g = label(&at, "dim-label caption side"); g.set_width_request(40); g.set_xalign(0.5); g.set_valign(gtk::Align::Center); r.append(&g); when = Some(g) }
        let b = label("", "body"); b.set_markup(&markup(&m.text)); b.set_wrap(true); b.set_wrap_mode(gtk::pango::WrapMode::WordChar); b.set_selectable(true); b.set_focusable(false); if only_emoji(&m.text) { b.add_css_class("huge") } b.set_visible(m.file.is_none()); v.append(&b); if let Some(f) = &m.file { v.append(&self.shows(f)) }
        let likes = row(5, "likes"); v.append(&likes); r.append(&v); out.append(&r);
        let card = gtk::Overlay::new(); card.set_child(Some(&out)); if self.waits(m) { card.add_css_class("wait") } let all = Motion::new(&card); self.lay(&all);
        let e = gtk::EventControllerMotion::new(); let (w, id) = (self.me.clone(), m.id); e.connect_enter(move |_, _, _| if let Some(c) = w.upgrade() { c.point_soon(Some(id)) }); let w = self.me.clone(); e.connect_leave(move |_| if let Some(c) = w.upgrade() && c.pointed.get() == id && !c.held.get() { c.point_soon(None) }); card.add_controller(e);
        if m.edited { b.set_tooltip_text(Some(t("Edited"))) }
        self.shown.borrow_mut().push(Shown { id: m.id, with: m.with, mine: m.mine, nr: m.nr, all: all.clone(), body: b, likes, card, when }); self.draw_likes(m, None);
        if alive {
            let near = self.stick.get() || m.mine; all.set_pose(Pose { open: 0.0, y: 18.0, alpha: 0.0, scale: 0.97, x: 0.0 }); all.spring(Pose::REST, 0.82, 330.0); if near { self.stick.set(true); self.down(420) }
        }
    }
    /// Whatever is taken away must not have the keyboard: GTK would look for it at the next click, not find it, and end the whole app.
    fn let_go(&self, w: &impl IsA<gtk::Widget>) { if let Some(f) = w.root().and_then(|r| r.focus()) && (f == *w.upcast_ref::<gtk::Widget>() || f.is_ancestor(w)) { self.text.grab_focus(); } }
    /// GTK is still walking from the old place of the pointer to the new one when it tells us. Moving the toolbar in the middle of that ends the whole app, so it waits until GTK is done.
    fn point_soon(&self, id: Option<Id>) {
        if self.wanted.replace(Some(id)).is_some() { return } let w = self.me.clone();
        glib::idle_add_local_full(glib::Priority::HIGH, move || { if let Some(c) = w.upgrade() && let Some(id) = c.wanted.take() && (id.is_some() || !c.held.get()) { c.point(id) } glib::ControlFlow::Break });
    }
    pub fn point(&self, id: Option<Id>) {
        if self.held.get() && id.is_some() { return }
        self.let_go(&self.tools); if let Some(p) = self.tools.parent().and_downcast::<gtk::Overlay>() { p.remove_overlay(&self.tools) }
        for s in self.shown.borrow().iter() { if let Some(w) = &s.when { if Some(s.id) == id { w.add_css_class("seen") } else { w.remove_css_class("seen") } } }
        let Some(id) = id else { return self.pointed.set(0) }; self.pointed.set(id); let (mine, words) = self.find(id).map_or((false, false), |m| (m.mine, m.file.is_none()));
        let mut c = self.tools.first_child(); while let Some(x) = c { match x.widget_name().as_str() { "Edit" => x.set_visible(mine && words), "Delete" => x.set_visible(mine), "Copy" => x.set_visible(words), _ => {} } c = x.next_sibling() }
        if let Some(s) = self.shown.borrow().iter().find(|s| s.id == id) { s.card.add_overlay(&self.tools); s.card.set_measure_overlay(&self.tools, false) }
    }
    fn draw_likes(&self, m: &Msg, fresh: Option<&str>) {
        let all = self.shown.borrow(); let Some(s) = all.iter().find(|s| s.id == m.id) else { return }; self.let_go(&s.likes); while let Some(x) = s.likes.first_child() { s.likes.remove(&x) } s.likes.set_visible(!m.likes.is_empty());
        for (e, mine, theirs) in &m.likes {
            let b = gtk::Button::with_label(&format!("{e}  {}", *mine as usize + theirs.len())); b.add_css_class("like"); let mut who: Vec<String> = theirs.iter().map(|w| self.name(Some(*w)).0).collect(); if *mine { who.push(t("You").into()) } b.set_tooltip_text(Some(&who.join(", "))); if *mine { b.add_css_class("mine") } let (w, id, em) = (self.me.clone(), m.id, e.clone()); b.connect_clicked(move |_| if let Some(c) = w.upgrade() { c.like(id, &em) });
            let x = Motion::new(&b); s.likes.append(&x); if fresh == Some(e.as_str()) { x.set_pose(Pose { scale: 0.3, alpha: 0.0, ..Pose::REST }); x.spring(Pose::REST, 0.45, 420.0) }
        }
    }
    pub fn like(&self, id: Id, e: &str) { let _ = self.tell.send(Do::Like(id, e.into())); }
    fn do_it(&self, d: Doing, s: &str) { self.doing.set(d); self.bar_text.set_markup(s); self.bar.spring(Pose::REST, 0.8, 380.0); self.text.grab_focus(); }
    fn stop(&self, clear: bool) { if clear && matches!(self.doing.get(), Doing::Editing(_)) { self.text.buffer().set_text("") } self.doing.set(Doing::Nothing); self.bar.spring(Pose { open: 0.0, y: 14.0, alpha: 0.0, ..Pose::REST }, 1.0, 420.0) }
    pub fn answer(self: &Rc<Self>, id: Id) { if let Some(m) = self.find(id) { self.do_it(Doing::Answering(id), &format!("{} <b>{}</b>  {}", t("Answering"), glib::markup_escape_text(&if m.mine { t("yourself").to_string() } else { self.name(m.who).0 }), glib::markup_escape_text(&says(&m).replace('\n', " ")))) } }
    fn edit(self: &Rc<Self>, id: Id) { if let Some(m) = self.find(id).filter(|m| m.mine && m.file.is_none()) { self.do_it(Doing::Editing(id), &format!("<b>{}</b>  {}", t("Editing"), t("Esc to cancel"))); self.text.buffer().set_text(&m.text) } }
    fn copy(self: &Rc<Self>, id: Id) { if let Some(m) = self.find(id) { self.all.clipboard().set_text(&m.text) } }
    fn delete(self: &Rc<Self>, id: Id) { let _ = self.tell.send(Do::Delete(id)); }
    fn vanish(&self, id: Id) {
        if self.pointed.get() == id { self.point(None) }
        let i = self.shown.borrow().iter().position(|s| s.id == id); let Some(i) = i else { return }; let s = self.shown.borrow_mut().remove(i); let (l, a) = (self.list.clone(), s.all.clone()); let (first, me) = (s.when.is_none(), self.me.clone());      // the name and the day stood above this one: the next one needs them
        self.let_go(&s.all); s.all.ease(Pose { open: 0.0, x: 26.0, alpha: 0.0, scale: 0.96, y: 0.0 }, 240, move || { if a.parent().is_some() { l.remove(&a) } if first && let Some(c) = me.upgrade() { c.again() } }); self.last.set(None)
    }
    /// Glides to an older message and lets it glow for a moment.
    fn show(&self, id: Id) {
        let all = self.shown.borrow(); let Some(s) = all.iter().find(|s| s.id == id) else { return }; let a = self.scroll.vadjustment();
        if let Some(p) = s.all.compute_point(&self.list, &gtk::graphene::Point::new(0.0, 0.0)) { self.stick.set(false); let to = (p.y() as f64 - a.page_size() / 2.5).max(0.0); self.glide(420, move |_| to) }
        let c = s.card.clone(); c.add_css_class("glow"); glib::timeout_add_local_once(Duration::from_millis(1300), move || c.remove_css_class("glow"));
    }
    fn glide(&self, ms: u32, to: impl Fn(&gtk::Adjustment) -> f64 + 'static) {
        let a = self.scroll.vadjustment(); let from = a.value();
        let x = adw::TimedAnimation::new(&self.scroll, 0.0, 1.0, ms, adw::CallbackAnimationTarget::new(move |p| a.set_value(from + (to(&a) - from) * p))); x.set_easing(adw::Easing::EaseOutCubic); if let Some(o) = self.gliding.replace(Some(x.clone())) { o.pause() } x.play();
    }
    fn down(&self, ms: u32) { self.glide(ms, |a| a.upper() - a.page_size()) }

    pub fn say(self: &Rc<Self>) {
        let b = self.text.buffer(); let s = b.text(&b.start_iter(), &b.end_iter(), false).trim().to_string(); if s.is_empty() { return } let d = self.doing.get(); b.set_text(""); self.stop(false); self.stick.set(true);
        let at = self.at.get(); if let Doing::Editing(id) = d { let _ = self.tell.send(Do::Edit(id, s)); } else { self.send_to(at, Do::Say { room: room(at), text: s, answers: if let Doing::Answering(id) = d { Some(id) } else { None } }) }
    }
    #[cfg(feature = "film")] pub fn film_send(self: &Rc<Self>, p: &str) { self.send_file(gtk::gio::File::for_path(p), self.at.get()) }
    #[cfg(feature = "film")] pub fn film_like(&self, e: &str) { let id = self.talk.borrow().last().unwrap().id; self.like(id, e) }
    #[cfg(feature = "film")] pub fn film_edit(self: &Rc<Self>, t: &str) { let id = self.talk.borrow().iter().rev().find(|m| m.mine).unwrap().id; self.edit(id); self.text.buffer().set_text(t); self.say() }
    #[cfg(feature = "film")] pub fn film_text(&self) -> String { self.talk.borrow().iter().map(|m| format!("{}{}{}{}", if m.mine { "+" } else { "-" }, m.text, m.file.as_ref().map_or(String::new(), |f| format!("[{}]", f.name)), m.likes.iter().map(|l| l.0.as_str()).collect::<String>())).collect::<Vec<_>>().join("|") }
    /// A picture in the chat, or a file to save. The bytes come from the friend, never from the internet.
    fn shows(&self, f: &alcove_core::talk::File) -> gtk::Widget {
        let (name, h) = (f.name.clone(), f.hash); let size = glib::format_size(f.size).to_string();
        let me = self.me.clone(); let save = move |b: &gtk::Widget, x: Arc<Vec<u8>>| { let me = me.clone(); let d = gtk::FileDialog::builder().initial_name(name.rsplit(['/', '\\']).next().unwrap_or("file")).build(); d.save(b.root().and_downcast_ref::<gtk::Window>(), gtk::gio::Cancellable::NONE, move |to| if let Ok(to) = to { if to.replace_contents(&x, None, false, gtk::gio::FileCreateFlags::PRIVATE, gtk::gio::Cancellable::NONE).is_err() && let Some(c) = me.upgrade() { c.tell_me(t("It could not be saved there.")) } }) };
        if f.picture {
            let p = gtk::Picture::new(); p.set_can_shrink(true); p.set_content_fit(gtk::ContentFit::Contain); let b = gtk::Button::new(); b.add_css_class("picture"); b.set_child(Some(&p)); b.set_halign(gtk::Align::Start); b.set_size_request(220, 124); b.set_tooltip_text(Some(&format!("{} · {size}", f.name))); let m = Motion::new(&b); m.set_halign(gtk::Align::Start); m.set_pose(Pose { alpha: 0.35, scale: 0.97, ..Pose::REST });
            let m2 = m.clone(); let b2 = b.clone();
            let size = move |w: i32, h: i32| { let k = (420.0 / w as f64).min(320.0 / h as f64).min(1.0); b2.set_size_request((w as f64 * k) as i32, (h as f64 * k) as i32) }; let sized = size.clone(); let put = move |t: &gdk::Texture, now: bool| { sized(t.width(), t.height()); p.set_paintable(Some(t)); if now { m2.set_pose(Pose::REST) } else { m2.spring(Pose::REST, 0.8, 260.0) } };
            // its size is known at once; it is unpacked beside the window, which never waits for it
            let old = self.pics.borrow().get(&h).cloned(); if let Some(t) = old { put(&t, true) } else { let me = self.me.clone(); self.want(h, move |x| { let Some((w, t)) = measure(x) else { return }; size(w as i32, t as i32);
                let (x, put, me) = (x.clone(), put.clone(), me.clone()); glib::spawn_future_local(async move { let Some(turn) = me.upgrade().map(|c| c.turn.clone()) else { return }; let _ = turn.1.recv().await; let t = gtk::gio::spawn_blocking(move || { let t = texture(&x); drop(x); tidy_up(); t }).await; let _ = turn.0.try_send(()); if let (Ok(Some(t)), Some(c)) = (t, me.upgrade()) { put(&t, false); { let mut p = c.pics.borrow_mut(); if weight(&p) > 64 << 20 { p.clear() } p.insert(h, t); } if c.stick.get() { c.down(260) } } }); }) }
            let w = self.me.clone(); b.connect_clicked(move |b| if let Some(c) = w.upgrade() { let (b, save) = (b.clone().upcast::<gtk::Widget>(), save.clone()); c.want(h, move |x| save(&b, x.clone())) }); return m.upcast();
        }
        let r = row(12, "card inner"); r.set_halign(gtk::Align::Start); r.append(&gtk::Image::builder().icon_name("text-x-generic-symbolic").pixel_size(26).build()); let v = col(1, ""); let n = label(&f.name, "heading"); n.set_ellipsize(gtk::pango::EllipsizeMode::Middle); n.set_max_width_chars(34); v.append(&n); v.append(&label(&size, "dim-label caption")); r.append(&v); let b = icon("document-save-symbolic", t("Save")); r.append(&b);
        let w = self.me.clone(); b.connect_clicked(move |b| if let Some(c) = w.upgrade() { b.set_sensitive(false); let (b, save) = (b.clone(), save.clone()); c.want(h, move |x| { b.set_sensitive(true); save(b.upcast_ref(), x.clone()) }) }); r.upcast()
    }
    pub fn types(&self, on: bool) { let n = self.typing.get() + 1; self.typing.set(n); if on { let w = self.me.clone(); glib::timeout_add_local_once(Duration::from_secs(7), move || if let Some(c) = w.upgrade() && c.typing.get() == n { c.writers.borrow_mut().clear(); c.types(false) }); }      // somebody who stopped in the middle is not writing any more
        self.writing.spring(if on { Pose::REST } else { Pose { open: 0.0, y: 8.0, alpha: 0.0, ..Pose::REST } }, 0.9, 300.0); if self.stick.get() { self.down(300) } }
}

/// What a message says in one line, for answers and quotes.
fn says(m: &Msg) -> String { m.file.as_ref().map_or_else(|| m.text.clone(), |f| format!("📎 {}", f.name)) }
/// Only these four are shown as pictures, and only when the bytes say so themselves.
fn kind(b: &[u8]) -> Option<&'static str> { if b.starts_with(b"\x89PNG") { Some("png") } else if b.starts_with(&[0xff, 0xd8, 0xff]) { Some("jpeg") } else if b.starts_with(b"GIF8") { Some("gif") } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" { Some("webp") } else { None } }
/// How big a picture says it is. Its first bytes tell, before anything is unpacked: a small file can hold a picture that fills the whole memory.
fn measure(b: &[u8]) -> Option<(u32, u32)> {
    let n = |i: usize, k: usize, big: bool| -> Option<u32> { let x = b.get(i..i + k)?; Some(if big { x.iter().fold(0, |a, v| a << 8 | *v as u32) } else { x.iter().rev().fold(0, |a, v| a << 8 | *v as u32) }) };
    let (w, h) = match kind(b)? {
        "png" => (n(16, 4, true)?, n(20, 4, true)?), "gif" => (n(6, 2, false)?, n(8, 2, false)?),
        "webp" => match b.get(12..16)? { b"VP8X" => (n(24, 3, false)? + 1, n(27, 3, false)? + 1), b"VP8L" => { let v = n(21, 4, false)?; ((v & 0x3fff) + 1, (v >> 14 & 0x3fff) + 1) } _ => (n(26, 2, false)? & 0x3fff, n(28, 2, false)? & 0x3fff) },
        _ => { let mut i = 2; loop { if *b.get(i)? != 0xff { i += 1; continue } match *b.get(i + 1)? { 0xff => i += 1, 0xc4 | 0xc8 | 0xcc => i += 2 + n(i + 2, 2, true)? as usize, 0xc0..=0xcf => break (n(i + 7, 2, true)?, n(i + 5, 2, true)?), 0 | 1 | 0xd0..=0xd8 => i += 2, _ => i += 2 + n(i + 2, 2, true)? as usize } } }
    };
    (w > 0 && h > 0 && w <= 16384 && h <= 16384 && w as u64 * h as u64 <= 120_000_000).then_some((w, h))
}
/// The picture, about as big as the chat can show it on a sharp screen: every little square of a big photo becomes one point.
fn texture(b: &[u8]) -> Option<gdk::Texture> {
    measure(b)?; let t = gdk::Texture::from_bytes(&glib::Bytes::from(b)).ok()?; let (w, h) = (t.width() as usize, t.height() as usize); let f = (w as f64 / 840.0).max(h as f64 / 640.0) as usize; if f < 2 || w < f || h < f { return Some(t) }
    // in the picture's own format: to change it, GTK would put every core of the computer to work
    use gdk::MemoryFormat as F; let (how, z) = match t.format() { x @ (F::R8g8b8 | F::B8g8r8) => (x, 3), x @ (F::R8g8b8a8 | F::B8g8r8a8 | F::R8g8b8a8Premultiplied | F::B8g8r8a8Premultiplied) => (x, 4), _ => (F::B8g8r8a8Premultiplied, 4) };
    let mut d = gdk::TextureDownloader::new(&t); d.set_format(how); let (x, stride) = d.download_bytes(); drop((d, t)); let (nw, nh, n) = (w / f, h / f, (f * f) as u32); let mut o = Vec::with_capacity(nw * nh * z); let mut sum = vec![0u32; nw * z];
    for y in 0..nh { sum.fill(0); for r in y * f..y * f + f { for (s, p) in sum.chunks_exact_mut(z).zip(x[r * stride..].chunks_exact(f * z)) { for q in p.chunks_exact(z) { for k in 0..z { s[k] += q[k] as u32 } } } } o.extend(sum.iter().map(|v| (v / n) as u8)) }
    Some(gdk::MemoryTexture::new(nw as i32, nh as i32, how, &glib::Bytes::from_owned(o), nw * z).upcast())
}
fn weight(p: &HashMap<Hash, gdk::Texture>) -> usize { p.values().map(|t| t.width() as usize * t.height() as usize * 4).sum() }

#[cfg(test)]
mod tests {
    use super::*;
    /// usage: PICTURES="file width height ..." cargo test
    #[test] fn sizes_are_read_from_the_first_bytes() { let v = std::env::var("PICTURES").unwrap_or_default(); let v: Vec<&str> = v.split_whitespace().collect(); for p in v.chunks(3) { assert_eq!(measure(&std::fs::read(p[0]).unwrap()), Some((p[1].parse().unwrap(), p[2].parse().unwrap())), "{}", p[0]) } }
    #[test] fn a_picture_that_would_fill_the_memory_is_not_unpacked() { let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec(); b.extend(16_000u32.to_be_bytes()); b.extend(16_000u32.to_be_bytes()); b.extend([8, 6, 0, 0, 0]); assert_eq!(measure(&b), None); for n in 0..b.len() { measure(&b[..n]); } for h in [&[0xff, 0xd8, 0xff][..], b"GIF8", b"RIFF    WEBPVP8 "] { for n in 0..40 { let mut x = h.to_vec(); x.resize(h.len() + n, 0xff); measure(&x); x.resize(h.len() + n + 9, 0); measure(&x); } } }
}
