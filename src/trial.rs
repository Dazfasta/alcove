//! Looking around on your own, in the same window: a test friend comes in, answers, and is gone again with everything that was said.
//! The friend is a second engine in this program. The two find each other through a folder, and nobody out there is asked anything.
use crate::{window::Alcove, words::{t, t1}};
use adw::prelude::*;
use alcove_core::{keys::{Code, Public}, node::{CallState, Do, News, Node, Options}, talk::Change};
use gtk::glib;
use std::{cell::Cell, path::PathBuf, rc::Rc, sync::Mutex, time::Duration};

static NEAR: Mutex<Option<PathBuf>> = Mutex::new(None);
/// The test friend lives here. Whatever lies there when Alcove starts is left from a crash.
pub fn place() -> PathBuf { glib::user_cache_dir().join("alcove-try") }
/// Where the notes lie while the test friend is here. None: out there, as always.
pub fn folder() -> Option<PathBuf> { NEAR.lock().unwrap().clone() }

/// `was`: whether a code waits for a real friend, and which.
pub struct Trial { friend: Node, coded: Cell<bool>, met: Cell<bool>, was: (Option<bool>, String) }

impl Alcove {
    /// Only while there is nobody else: what is said with the test friend is deleted afterwards. The engine puts a waiting code away meanwhile.
    pub fn begin_trial(self: &Rc<Self>) {
        if self.trial.borrow().is_some() || !self.untouched() { return } let d = place(); let _ = std::fs::remove_dir_all(&d);
        if let Err(e) = std::fs::create_dir_all(&d) { return self.wrong(&e.to_string()) } *NEAR.lock().unwrap() = Some(d.clone());
        let friend = Node::start(Options { dir: d.join("friend"), keyring: false, setup: self.setup }); let (tell, hear) = (friend.tell.clone(), friend.hear.clone()); let _ = tell.send(Do::Name(t("Test friend").into()));
        self.trial.replace(Some(Trial { friend, coded: Cell::new(false), met: Cell::new(false), was: self.waits() })); let _ = self.tell.send(Do::Trial(true));
        glib::spawn_future_local(async move {
            let (mut said, mut sat, mut greeted) = (0, false, false); let after = |ms, d: Do| { let tell = tell.clone(); glib::timeout_add_local_once(Duration::from_millis(ms), move || { let _ = tell.send(d); }); };
            let say = |from: u64, text: String| { after(from, Do::Typing(true)); after(from + 1100, Do::Say { room: 0, text, answers: None }); };
            while let Ok(n) = hear.recv().await { match n {
                News::Friend(_) if !greeted => { greeted = true; say(500, t("Hi! I am a test friend. Write something to me.").into()) }
                News::Changed(Change::New(id), Some(m)) if !m.mine => { after(450, Do::Like(id, "👍".into())); said += 1; match said {
                    1 => say(900, t("That is all there is to it. Hold the pointer over a message to answer, react, edit or delete it.").into()), 2 => say(900, t("Drag a picture here to send it. Only the two of us can see it.").into()), 3 => say(900, t1("Press {} to the left to talk. I come along.", t("Lounge"))), _ => {} } }
                News::Call(_, c) => { after(600, Do::Call(CallState { inside: c.inside, muted: true, ..Default::default() })); if c.inside && !sat { sat = true; say(1200, t("Here you talk with your friends. The buttons at the bottom left are for the microphone, your screen, small sounds and music.").into()) } }
                // it answers when it is rung, after a moment
                News::Ring(_, true) => after(2500, Do::Call(CallState { inside: true, muted: true, ..Default::default() })),
                _ => {}
            } }
        });
    }
    /// My engine made a code: the test friend is the one who gets it.
    pub fn trial_code(&self, c: &str) -> bool { let x = self.trial.borrow(); let (Some(x), Some(c)) = (x.as_ref(), Code::read(c)) else { return false }; x.coded.set(true); let _ = x.friend.tell.send(Do::Join(c)); true }
    pub fn trial_met(self: &Rc<Self>, w: Public, fresh: bool) -> bool {
        // a real friend, who came in the very moment the trial began: they win
        if self.trial.borrow().as_ref().is_some_and(|x| !x.coded.get()) { let x = self.trial.take(); self.trial_gone(x, NEAR.lock().unwrap().take()); return false }
        { let x = self.trial.borrow(); let Some(x) = x.as_ref() else { return false }; x.met.set(true) } self.trust(w); if fresh { self.trial_bar.set_revealed(true); self.chat.text.grab_focus(); } true
    }
    /// The test friend was removed by hand: then the trial is over.
    pub fn trial_over_soon(self: &Rc<Self>) { if self.trial.borrow().as_ref().is_some_and(|x| x.met.get()) { let w = self.clone(); glib::idle_add_local_once(move || w.end_trial()); } }
    pub fn end_trial(self: &Rc<Self>) {
        let Some(x) = self.trial.take() else { return }; self.trial_bar.set_revealed(false); let d = NEAR.lock().unwrap().take(); self.forget_all(Do::Trial(false)); self.wait_again(&x.was); self.trial_gone(Some(x), d)
    }
    fn trial_gone(&self, x: Option<Trial>, d: Option<PathBuf>) { std::thread::spawn(move || { drop(x.map(|x| x.friend)); if let Some(d) = d { let _ = std::fs::remove_dir_all(d); } }); }
}
