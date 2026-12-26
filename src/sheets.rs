//! What opens on top of the window: settings, and the pages of adding a friend. GNOME's own dialogs and rows.
use crate::{face::Face, kit::*, words::{t, LANGS}};
use adw::prelude::*;
use gtk::glib;
use std::{cell::RefCell, rc::Rc, time::Duration};

/// The first follows the computer. The others were chosen for Alcove.
pub const COLORS: [(&str, &str); 5] = [("Same as the system", ""), ("Mint", "#1f9e78"), ("Rose", "#d6487a"), ("Amber", "#c77416"), ("Violet", "#8d5be8")];

pub struct Set {
    pub all: adw::PreferencesDialog, pub lang: adw::ComboRow, pub newer: adw::SwitchRow, pub look: gtk::Button, pub said: adw::ActionRow, pub colors: Vec<gtk::Button>, pub still: adw::SwitchRow, pub name: adw::EntryRow, pub face: Face, pub look_new: gtk::Button, pub no_look: gtk::Button, pub seen: adw::ActionRow, pub vault: adw::ActionRow, pub forget: gtk::Button,
    pub clean: adw::SwitchRow, pub mic: adw::ComboRow, pub out: adw::ComboRow, pub trial: gtk::ToggleButton, pub level: gtk::ProgressBar, pub blips: adw::SwitchRow, pub ring: adw::ComboRow, pub ring_try: gtk::Button, pub stay: adw::SwitchRow, pub start: adw::SwitchRow, pub quit: gtk::Button, pub talk: adw::ComboRow, pub mute_key: adw::SwitchRow, pub keys: adw::ActionRow, pub keys_change: gtk::Button,
}
pub fn switch(title: &str, sub: &str) -> adw::SwitchRow { adw::SwitchRow::builder().title(title).subtitle(sub).build() }
pub fn combo(title: &str, tip: &str, of: &[&str]) -> adw::ComboRow { adw::ComboRow::builder().title(title).tooltip_text(tip).model(&gtk::StringList::new(of)).build() }
fn line(title: &str, sub: &str, end: Option<&gtk::Widget>) -> adw::ActionRow { let r = adw::ActionRow::builder().title(title).use_markup(false).subtitle(sub).build(); if let Some(w) = end { w.set_valign(gtk::Align::Center); r.add_suffix(w) } r }
/// A text field of its own, as a row.
fn field(title: &str) -> (gtk::ListBox, adw::EntryRow) { let l = gtk::ListBox::new(); l.set_selection_mode(gtk::SelectionMode::None); l.add_css_class("boxed-list"); let e = adw::EntryRow::builder().title(title).build(); l.append(&e); (l, e) }

pub fn settings() -> Set {
    let all = adw::PreferencesDialog::builder().title(t("Settings")).content_width(600).content_height(640).build();
    let page = |name: &str, title: &str, icon: &str| { let p = adw::PreferencesPage::builder().name(name).title(title).icon_name(icon).build(); all.add(&p); p };
    let group = |p: &adw::PreferencesPage, title: &str| { let g = adw::PreferencesGroup::builder().title(title).build(); p.add(&g); g };

    let p = page("you", t("General"), "avatar-default-symbolic"); let g = group(&p, t("You"));
    let name = adw::EntryRow::builder().title(t("Your name")).show_apply_button(true).build(); g.add(&name);
    let face = Face::new(40, "", ME).of(None); let look_new = gtk::Button::with_label(t("Choose")); look_new.set_valign(gtk::Align::Center); let no_look = icon("user-trash-symbolic", t("Remove")); no_look.set_valign(gtk::Align::Center); no_look.set_visible(false); let r = row(10, ""); r.append(&no_look); r.append(&look_new); r.append(&face); g.add(&line(t("Your picture"), t("What the others see beside your name"), Some(r.upcast_ref())));
    let r = row(8, ""); let mut colors = vec![]; for (i, (n, x)) in COLORS.iter().enumerate() {
        let b = gtk::Button::builder().tooltip_text(t(n)).valign(gtk::Align::Center).build(); b.add_css_class("color"); b.add_css_class("circular"); let x = if i == 0 { system_accent() } else { x.to_string() };
        let p = gtk::CssProvider::new(); p.load_from_string(&format!(".c{i} {{ background: {x}; }}")); gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().expect("a screen"), &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1); b.add_css_class(&format!("c{i}")); r.append(&b); colors.push(b)
    } g.add(&line(t("Colour"), t("For buttons and what is chosen"), Some(r.upcast_ref())));
    let g = group(&p, "Alcove"); let names: Vec<&str> = LANGS.iter().map(|l| if l.0.is_empty() { t("Same as the system") } else { l.1 }).collect(); let lang = combo(t("Language"), "", &names); lang.set_subtitle(t("Alcove opens again in the new language")); g.add(&lang); let stay = switch(t("Stay when the window is closed"), t("So that messages arrive. A call always ends when you close the window")); let start = switch(t("Start with the computer"), t("Without opening the window")); let still = switch(t("Keep still"), t("No animations")); let quit = gtk::Button::with_label(t("Quit")); g.add(&stay); g.add(&start); g.add(&still); g.add(&line(t("Quit Alcove"), t("Completely. You can also press Ctrl+Q"), Some(quit.upcast_ref())));
    let g = group(&p, t("New versions")); let newer = switch(t("Tell me about new versions"), t("Asks GitHub twice a day. GitHub sees your address, but nothing else about you")); let look = gtk::Button::with_label(t("Look now")); let said = line(&format!("Alcove {}", alcove_core::update::VERSION), t("The version you have"), Some(look.upcast_ref())); g.add(&newer); g.add(&said);

    let p = page("sound", t("Sound"), "audio-volume-high-symbolic"); let g = group(&p, t("Sound")); let mic = combo(t("Microphone"), t("What the others hear you through"), &[]); let out = combo(t("Speakers"), t("Where you hear the others"), &[]); for r in [&mic, &out] { r.set_use_subtitle(true); g.add(r) }
    let talk = combo(t("How the microphone works"), "", &[t("Always open"), t("Push to talk")]); g.add(&talk); let mute_key = switch(t("Mute key"), t("Turns the microphone off and on, also from inside a game")); g.add(&mute_key);
    let keys_change = gtk::Button::with_label(t("Change")); let keys = line(t("Keys"), "", Some(keys_change.upcast_ref())); keys.set_visible(false); g.add(&keys);
    let r = row(12, ""); let level = gtk::ProgressBar::builder().valign(gtk::Align::Center).visible(false).build(); level.set_size_request(110, -1); r.append(&level); let trial = gtk::ToggleButton::with_label(t("Try")); r.append(&trial); g.add(&line(t("Hear yourself"), t("Say something, and you hear it a second later. Nobody else does"), Some(r.upcast_ref())));
    let g = group(&p, ""); let clean = switch(t("Clean up the microphone"), t("Takes away noise and echo. Turn it off if your voice sounds strange")); let blips = switch(t("Small sounds"), t("When somebody comes, goes, writes or goes live")); g.add(&clean); g.add(&blips);
    let ring = combo(t("Ringtone"), t("When somebody rings you"), &[t("Alcove's own"), t("A sound of your own"), t("None")]); ring.set_use_subtitle(true); let ring_try = icon("media-playback-start-symbolic", t("Listen")); ring.add_suffix(&ring_try); g.add(&ring);

    let p = page("privacy", t("Privacy"), "changes-prevent-symbolic"); let g = group(&p, t("Your address")); g.set_description(Some(t("This is what everybody in the room can see. Turn on a VPN first if you want to hide it"))); let seen = line("–", "", None); seen.set_title_selectable(true); g.add(&seen);
    let yes = || { let i = gtk::Image::from_icon_name("object-select-symbolic"); i.add_css_class("success"); i }; let g = group(&p, ""); let vault = line(t("Your history"), "", Some(yes().upcast_ref())); g.add(&vault); g.add(&line(t("Links"), t("Always only text. No previews, and nothing is contacted until you click"), Some(yes().upcast_ref())));
    let forget = gtk::Button::with_label(t("Remove")); forget.add_css_class("destructive-action"); let g = group(&p, ""); g.add(&line(t("Empty the room"), t("Removes everybody and the whole conversation on this computer"), Some(forget.upcast_ref())));
    Set { all, lang, newer, look, said, colors, still, name, face, look_new, no_look, seen, vault, forget, clean, mic, out, trial, level, blips, ring, ring_try, stay, start, quit, talk, mute_key, keys, keys_change }
}
/// The colour of the desktop, where libadwaita is new enough to know it.
fn system_accent() -> String { let m = adw::StyleManager::default(); if m.find_property("accent-color-rgba").is_some() { m.property::<gtk::gdk::RGBA>("accent-color-rgba").to_string() } else { "#3584e4".into() } }

/// The pages of "add a friend".
pub struct Meet { pub all: adw::Dialog, pub pages: gtk::Stack, pub name: adw::EntryRow, pub code: gtk::Label, pub paste: adw::EntryRow, pub wrong: gtk::Label, pub step: gtk::Label, pub number: gtk::Label, pub about: gtk::Label, pub remove: gtk::Button, pub removed: gtk::Label }
#[derive(Clone, Copy)]
pub enum Act { Make, Have, Join, Same(bool), Cancel, Remove, Back }
thread_local! { static ACTS: RefCell<Vec<(gtk::Button, Act)>> = const { RefCell::new(vec![]) }; }
impl Meet { pub fn act(&self, f: impl Fn(Act) + 'static) { let f = Rc::new(f); for (b, a) in ACTS.take() { let f = f.clone(); b.connect_clicked(move |_| f(a)); } self.paste.connect_entry_activated(move |_| f(Act::Join)); } }
/// A dialog with a title of its own and something in it.
pub fn dialog(title: &str, wide: i32, inside: &impl IsA<gtk::Widget>) -> adw::Dialog { let v = adw::ToolbarView::new(); v.add_top_bar(&adw::HeaderBar::new()); let s = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).child(inside).build(); v.set_content(Some(&s)); adw::Dialog::builder().title(title).content_width(wide).child(&v).build() }
pub fn meet() -> Meet {
    let pages = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).interpolate_size(true).vhomogeneous(false).margin_start(24).margin_end(24).margin_top(6).margin_bottom(24).width_request(400).build(); let all = dialog(t("Add a friend"), 480, &pages); all.set_follows_content_size(true);
    let text = |s: &str| { let l = label(s, ""); l.set_wrap(true); l.set_justify(gtk::Justification::Center); l.set_xalign(0.5); l.set_max_width_chars(46); l };
    let act = |s: &str, class: &str, a: Act| { let b = gtk::Button::with_label(s); b.set_halign(gtk::Align::Center); b.set_size_request(210, -1); for c in class.split_whitespace() { b.add_css_class(c) } ACTS.with_borrow_mut(|v| v.push((b.clone(), a))); b }; let page = |n: &str| { let p = col(18, ""); pages.add_named(&p, Some(n)); p };
    let two = |a: gtk::Button, b: gtk::Button| { let c = col(10, ""); c.append(&a); c.append(&b); c };

    let p = page("start"); p.append(&text(t("What should the others call you?"))); let (l, name) = field(t("Your name")); p.append(&l); p.append(&text(t("One of you makes a code and sends it to the other. You only need it once."))); p.append(&two(act(t("Make a code"), "pill suggested-action", Act::Make), act(t("I have a code"), "pill", Act::Have)));
    let p = page("code"); let cr = row(8, "card inner"); let code = label("", "monospace"); code.set_hexpand(true); code.set_selectable(true); code.set_wrap(true); code.set_wrap_mode(gtk::pango::WrapMode::Char); code.set_max_width_chars(28); cr.append(&code); let copy = icon("edit-copy-symbolic", t("Copy")); cr.append(&copy); p.append(&cr);
    let k = code.clone(); copy.connect_clicked(move |b| { b.clipboard().set_text(&k.text()); b.set_icon_name("object-select-symbolic"); b.add_css_class("success"); let b = b.clone(); glib::timeout_add_local_once(Duration::from_millis(1400), move || { b.set_icon_name("edit-copy-symbolic"); b.remove_css_class("success") }); });
    let mine = text(t("Send the code to your friend, and only to your friend. The code works until you have found each other, also if you close Alcove in between.")); let theirs = text(t("Looking for the one who made the code. Your friend has to have Alcove open too.")); p.append(&mine); p.append(&theirs); for (w, when) in [(cr.upcast_ref::<gtk::Widget>(), true), (mine.upcast_ref(), true), (theirs.upcast_ref(), false)] { code.bind_property("label", w, "visible").transform_to(move |_, s: String| Some(s.is_empty() != when)).sync_create().build(); }
    let step = label(t("Waiting for your friend"), "heading"); step.set_xalign(0.5); p.append(&step); p.append(&act(t("Cancel the code"), "pill destructive-action", Act::Cancel));
    let p = page("paste"); p.append(&text(t("Paste the code you got"))); let (l, paste) = field("alcove-…"); p.append(&l); let wrong = text(""); wrong.add_css_class("error"); p.append(&wrong); wrong.bind_property("label", &wrong, "visible").transform_to(|_, s: String| Some(!s.is_empty())).sync_create().build(); p.append(&act(t("Connect"), "pill suggested-action", Act::Join));
    let p = page("number"); let l = label(t("Compare this number"), "heading"); l.set_xalign(0.5); p.append(&l); let number = label("", "title-1 numeric card inner"); number.set_xalign(0.5); p.append(&number); let about = text(""); p.append(&about); p.append(&text(t("If it is different, somebody sits in between. Remove them and start again."))); p.append(&two(act(t("It is the same"), "pill suggested-action", Act::Same(true)), act(t("Later"), "pill", Act::Same(false)))); let remove = act(t("Remove"), "pill destructive-action", Act::Remove); p.append(&remove);
    let p = page("gone"); let removed = text(""); p.append(&removed); p.append(&act(t("Let in again"), "pill suggested-action", Act::Back));
    let p = page("more"); p.append(&text(t("Everybody in the room meets the new one, and can see their address. The new one sees only what is written from now on."))); p.append(&act(t("Make a code"), "pill suggested-action", Act::Make));
    let p = page("full"); p.append(&text(t("The room is full. There is room for eight.")));
    Meet { all, pages, name, code, paste, wrong, step, number, about, remove, removed }
}
