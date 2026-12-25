//! A new version: said in a line on top, fetched and put in place with one press.
use crate::{window::{Alcove, myself, t_any}, words::{as_before, chosen, t, t1, LANGS}};
use adw::prelude::*;
use alcove_core::update;
use gtk::{gio, glib};
use std::{path::{Path, PathBuf}, process::{Command, Stdio}, rc::Rc, time::Duration};

/// A Linux that brings Alcove itself also brings the new ones.
pub fn ours() -> bool { myself().is_some_and(|p| !p.starts_with("/usr") && !p.starts_with("/app") && !p.starts_with("/nix")) }
/// Unpacks, and lets the installer in the package do what it does when you install by hand. A failure leaves the old one as it is.
fn put(package: &Path, dir: &Path) -> Result<PathBuf, String> {
    let new = dir.join("new"); let _ = std::fs::remove_dir_all(&new); std::fs::create_dir_all(&new).map_err(|e| e.to_string())?; let run = |c: &mut Command| c.stdin(Stdio::null()).output().map_err(|e| e.to_string());
    let o = run(Command::new("tar").arg("-xzf").arg(package).arg("-C").arg(&new))?; if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).trim().into()) }
    let o = run(Command::new("sh").arg(new.join("alcove/install.sh")))?; if !o.status.success() { return Err(String::from_utf8_lossy(&o.stdout).lines().take(2).collect::<Vec<_>>().join(" ")) }
    let me = glib::home_dir().join(".local/lib/alcove/alcove"); if me.exists() { Ok(me) } else { Err("install.sh".into()) }
}
impl Alcove {
    fn update_dir(&self) -> PathBuf { self.home.join("update") }
    /// Looks when it starts and twice a day from then on, if you want that.
    pub fn watch_for_new(self: &Rc<Self>) {
        let (f, x) = (self.home.join("version"), Rc::downgrade(self)); let was = std::fs::read_to_string(&f).unwrap_or_default(); if was != update::VERSION { let _ = std::fs::write(&f, update::VERSION); if !was.is_empty() { self.toasts.add_toast(adw::Toast::new(&t1("Alcove is updated to {}", update::VERSION))) } } let _ = std::fs::remove_dir_all(self.update_dir());
        self.fresh.connect_button_clicked(move |_| if let Some(w) = x.upgrade() { w.renew_app() }); let x = Rc::downgrade(self); self.set.look.connect_clicked(move |_| if let Some(w) = x.upgrade() { if w.newest.borrow().is_some() { w.renew_app() } else { w.look_for_new(true) } });
        if !ours() { self.set.look.set_visible(false); self.set.newer.set_sensitive(false); self.set.newer.set_active(false); return } let test = std::env::var_os("ALCOVE_UPDATE").is_some(); if std::env::var_os("ALCOVE_HOME").is_some() && !test { return }
        let x = Rc::downgrade(self); glib::timeout_add_seconds_local_once(if test { 1 } else { 12 }, move || { if let Some(w) = x.upgrade() { w.look_for_new(false) } glib::timeout_add_seconds_local(12 * 3600, move || { let Some(w) = x.upgrade() else { return glib::ControlFlow::Break }; w.look_for_new(false); glib::ControlFlow::Continue }); });
    }
    fn look_for_new(self: &Rc<Self>, asked: bool) {
        if self.renewing.get() || !asked && !self.set.newer.is_active() { return } if asked { self.set.look.set_sensitive(false); self.set.said.set_subtitle(t("Looking")) } let (w, d) = (self.clone(), self.update_dir());
        glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(move || update::look(&d)).await.unwrap_or(Err("?".into())); w.set.look.set_sensitive(true); match r {
                Ok(Some(v)) => { w.fresh.set_title(&t1("Alcove {} is here", &v)); w.fresh.set_button_label(Some(t("Update"))); w.fresh.set_revealed(true); w.set.look.set_label(t("Update")); w.set.said.set_subtitle(&t1("Alcove {} is here", &v)); w.newest.replace(Some(v)); }
                Ok(None) => if asked { w.set.said.set_subtitle(t("You have the newest one")) }, Err(e) => { eprintln!("alcove: looking for a new version: {e}"); if asked { w.set.said.set_subtitle(t("GitHub did not answer. Try again later")) } }
            }
        });
    }
    /// Goes away, and opens as soon as it has gone.
    fn open_again(self: &Rc<Self>, me: &std::path::Path) { let mut c = Command::new("sh"); as_before(&mut c); if c.args(["-c", "while kill -0 \"$0\" 2>/dev/null; do sleep 0.1; done; exec \"$1\""]).arg(std::process::id().to_string()).arg(me).stdin(Stdio::null()).spawn().is_ok() { self.quit() } }
    /// The list of languages in the settings.
    pub fn languages(self: &Rc<Self>) {
        let row = &self.set.lang; let at = |h: &std::path::Path| LANGS.iter().position(|l| l.0 == chosen(h)).unwrap_or(0) as u32; row.set_selected(at(&self.home));
        let x = Rc::downgrade(self); row.connect_selected_notify(move |r| { let Some(w) = x.upgrade() else { return }; let was = at(&w.home); if r.selected() == was { return }
            if w.call.me.borrow().inside { r.set_selected(was); w.set.all.close(); return w.wrong(t("You are in a call. Change it when you have left it")) }
            let l = LANGS[(r.selected() as usize).min(LANGS.len() - 1)].0; let f = w.home.join("language"); if (if l.is_empty() { std::fs::remove_file(&f) } else { std::fs::write(&f, l) }).is_err() { r.set_selected(was); return w.wrong(t("It could not be saved there.")) }
            if let Ok(me) = std::env::current_exe() { w.open_again(&me) } });
    }
    fn renew_app(self: &Rc<Self>) {
        if self.renewing.get() { return } if self.call.me.borrow().inside { return self.wrong(t("You are in a call. Update when you have left it")) } self.renewing.set(true); self.set.look.set_sensitive(false); self.fresh.set_button_label(None); let x = Rc::downgrade(self);
        let say = |w: &Rc<Self>, s: &str| { w.fresh.set_title(s); w.set.said.set_subtitle(s) }; say(self, &t1("Fetching: {} %", "0")); self.fresh.set_revealed(true); glib::timeout_add_local(Duration::from_millis(150), move || { let Some(w) = x.upgrade().filter(|w| w.renewing.get()) else { return glib::ControlFlow::Break }; let p = update::percent(); say(&w, &if p < 100 { t1("Fetching: {} %", &p.to_string()) } else { t("Putting it in place").into() }); glib::ControlFlow::Continue });
        let (w, d) = (self.clone(), self.update_dir()); glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(move || update::fetch(&d).and_then(|f| put(&f, &d))).await.unwrap_or(Err("?".into())); w.renewing.set(false); w.set.look.set_sensitive(true); match r {
                // the new one waits until this one has gone, and opens
                Ok(me) => w.open_again(&me),
                Err(e) => { w.fresh.set_title(&format!("{}: {}", t("The update did not work"), t_any(&e))); w.fresh.set_button_label(Some(t("Try again"))); w.set.said.set_subtitle(t("The update did not work")) }
            }
        });
    }
}
