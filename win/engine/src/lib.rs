//! The window on Windows is written in C#. It says what it wants as small pieces of JSON, and hears the news the same way.
//! Bytes (pictures, files) come beside the JSON, never inside it.
use alcove_core::{keys::Code, link::{Setup, Step}, node::{CallState, Do, News, Node, Options, Person, Show}, talk::{Change, Hash, Id, Msg}};
mod voice;
#[cfg(windows)] mod card;
#[cfg(windows)] mod hear;
#[cfg(windows)] mod pack;
#[cfg(windows)] mod stream;
use serde_json::{Value, json};
use std::{sync::{Arc, Mutex, OnceLock}};

pub type Hear = extern "C" fn(json: *const u8, len: usize, data: *const u8, data_len: usize);
struct Running { node: Node }
static NODE: Mutex<Option<Running>> = Mutex::new(None);
pub(crate) static HEAR: OnceLock<Hear> = OnceLock::new();

pub(crate) fn tell(v: Value, data: &[u8]) { if let Some(h) = HEAR.get() { let s = v.to_string(); h(s.as_ptr(), s.len(), data.as_ptr(), data.len()) } }
fn hex(h: &[u8]) -> String { h.iter().map(|b| format!("{b:02x}")).collect() }
fn hash(s: &str) -> Option<Hash> { let mut h = [0; 32]; if s.len() != 64 || !s.is_ascii() { return None } for (i, b) in h.iter_mut().enumerate() { *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()? } Some(h) }
fn id(v: &Value) -> Option<Id> { u128::from_str_radix(v.as_str()?, 16).ok() }
fn msg(m: &Msg) -> Value { json!({ "id": format!("{:x}", m.id), "mine": m.mine, "room": m.room, "at": m.at, "text": m.text, "answers": m.answers.map(|a| format!("{a:x}")), "edited": m.edited, "nr": m.nr, "who": m.who.map(|w| hex(&w)), "with": m.with.map(|w| hex(&w)), "likes": m.likes.iter().map(|l| json!([l.0, l.1, l.2.iter().map(|w| hex(w)).collect::<Vec<_>>()])).collect::<Vec<_>>(), "file": m.file.as_ref().map(|f| json!({ "name": f.name, "size": f.size, "hash": hex(&f.hash), "picture": f.picture })) }) }
fn call(c: &CallState) -> Value { json!({ "inside": c.inside, "muted": c.muted, "music": c.music, "deaf": c.deaf }) }

fn person(p: &Person) -> Value { json!({ "who": hex(&p.who), "name": p.name, "number": p.number, "compared": p.compared, "gone": p.gone }) }
/// How high my stream goes out right now. 0: nobody watches.
#[cfg(windows)] static HIGH: Mutex<u32> = Mutex::new(0);

fn news(n: News) {
    // a stream is started and stopped right here, without the detour by the window
    #[cfg(windows)] match &n {
        // one more who watches: the stream goes on, and only a whole picture is needed for them to begin
        News::Watch(Some(h), _) => { let was = std::mem::replace(&mut *HIGH.lock().unwrap(), *h); if was == *h { stream::whole() } else { stream::go(*h) } if was == 0 && let Some(p) = *STREAM_SOUND.lock().unwrap() { hear::start(2, p) } } News::Watch(None, _) => { *HIGH.lock().unwrap() = 0; stream::rest(); hear::stop(2) } News::Key => stream::whole(), _ => {} }
    let none: &[u8] = &[]; match n {
        News::Ready { name, color, friends, msgs, keyring, code } => tell(json!({ "is": "ready", "name": name, "color": color, "friends": friends.iter().map(person).collect::<Vec<_>>(), "msgs": msgs.iter().map(msg).collect::<Vec<_>>(), "keyring": keyring, "code": code.map(|c| json!({ "text": c.0, "made": c.1 })) }), none),
        News::Broken(e) => tell(json!({ "is": "broken", "text": e }), none),
        News::Code(c) => tell(json!({ "is": "code", "text": c }), none),
        News::Dot(w, s) => tell(json!({ "is": "dot", "who": w.map(|w| hex(&w)), "step": match s { Step::Starting => "starting", Step::Looking { seen_from_outside: false, .. } => "blind", Step::Looking { .. } => "looking", Step::Knocking => "knocking", Step::Connected => "connected" } }), none),
        News::Away(w) => tell(json!({ "is": "away", "who": hex(&w) }), none),
        News::Friend(p) => tell(json!({ "is": "friend", "who": hex(&p.who), "person": person(&p) }), none), News::Came { who, by } => tell(json!({ "is": "came", "who": hex(&who.who), "person": person(&who), "by": hex(&by) }), none), News::Used => tell(json!({ "is": "used" }), none), News::Full => tell(json!({ "is": "full" }), none),
        News::Changed(c, m) => { let (what, i, e) = match &c { Change::New(i) => ("new", i, ""), Change::Edited(i) => ("edited", i, ""), Change::Gone(i) => ("gone", i, ""), Change::Liked(i, e) => ("liked", i, e.as_str()) }; tell(json!({ "is": "changed", "what": what, "id": format!("{i:x}"), "emoji": e, "msg": m.as_ref().map(msg) }), none) }
        News::Delivered(n) => tell(json!({ "is": "delivered", "n": n }), none), News::Typing(w, y) => tell(json!({ "is": "typing", "who": hex(&w), "on": y }), none), News::Seen(a) => tell(json!({ "is": "seen", "text": a }), none),
        News::File(h, b) => tell(json!({ "is": "file", "hash": hex(&h) }), &b), News::Progress(h, p) => tell(json!({ "is": "progress", "hash": hex(&h), "p": p }), none), News::TooBig => tell(json!({ "is": "toobig" }), none),
        News::Call(w, c) => { if !c.inside { voice::gone(&w) } tell(json!({ "is": "call", "who": hex(&w), "call": call(&c) }), none) } News::Ping(w, p) => tell(json!({ "is": "ping", "who": hex(&w), "ms": p }), none), News::Ring(w, y) => tell(json!({ "is": "ring", "who": hex(&w), "on": y }), none), News::Speaks(w, l) => tell(json!({ "is": "speaks", "who": hex(&w), "level": l }), none),
        News::Show(w, s) => tell(json!({ "is": "show", "who": hex(&w), "show": s.map(|s| json!({ "height": s.height, "fps": s.fps, "sound": s.sound })) }), none), News::Watch(h, all) => tell(json!({ "is": "watch", "height": h, "all": all.iter().map(|w| hex(w)).collect::<Vec<_>>() }), none), News::Key => tell(json!({ "is": "key" }), none),
        News::Playing(w, g) => tell(json!({ "is": "playing", "who": hex(&w), "name": g.as_ref().map(|g| g.name.clone()) }), g.as_ref().map_or(none, |g| &g.icon)), News::Peek(w) => tell(json!({ "is": "wantpeek", "who": hex(&w) }), none), News::CanPrivate(w) => tell(json!({ "is": "canprivate", "who": hex(&w) }), none), News::Reached(w, n) => tell(json!({ "is": "reached", "who": hex(&w), "nr": n }), none), News::Look(w, b) => tell(json!({ "is": "look", "who": w.map(|w| hex(&w)) }), &b), News::Peeked(w, b) => tell(json!({ "is": "peeked", "who": hex(&w) }), &b),
    }
}

/// What goes with my stream. None: nothing. 0: everything the computer plays. Otherwise: one program, the game.
#[cfg(windows)] static STREAM_SOUND: Mutex<Option<u32>> = Mutex::new(None);
fn wish(v: &Value, data: &[u8]) -> Option<Do> {
    // for one of them only. If it is not clear for whom, nothing is sent at all
    let d = wish_all(v, data)?; match &v["to"] { Value::Null => Some(d), to => Some(Do::Private(hash(to.as_str()?)?, Box::new(d))) }
}
fn wish_all(v: &Value, data: &[u8]) -> Option<Do> {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string(); let n = |k: &str| v[k].as_u64(); let b = |k: &str| v[k].as_bool().unwrap_or(false);
    Some(match v["do"].as_str()? {
        "name" => Do::Name(s("text")), "color" => Do::Color(n("n")? as u8), "invite" => Do::Invite, "join" => Do::Join(Code::read(&s("text"))?), "stop" => Do::Stop, "compared" => Do::Compared(hash(&s("who"))?, b("on")), "forget" => Do::Forget(if v["who"].is_string() { Some(hash(&s("who"))?) } else { None }), "back" => Do::Back(hash(&s("who"))?),
        "say" => Do::Say { room: n("room")? as u8, text: s("text"), answers: id(&v["answers"]) }, "send" => Do::Send { room: n("room")? as u8, name: s("name"), bytes: Arc::new(data.to_vec()), picture: b("picture") }, "edit" => Do::Edit(id(&v["id"])?, s("text")), "delete" => Do::Delete(id(&v["id"])?), "like" => Do::Like(id(&v["id"])?, s("emoji")),
        "typing" => Do::Typing(b("on")), "ring" => Do::Ring(hash(&s("who"))?, b("on")), "want" => Do::Want(hash(&s("hash"))?), "call" => Do::Call(CallState { inside: b("inside"), muted: b("muted"), deaf: b("deaf"), music: v["music"].as_str().map(str::to_string) }),
        "show" => Do::Show(n("height").map(|h| Show { height: h as u32, fps: n("fps").unwrap_or(60) as u32, sound: b("sound") })), "playing" => Do::Playing(v["name"].as_str().map(|n| alcove_core::node::Game { name: n.to_string(), icon: data.to_vec() })), "wear" => Do::Look(Arc::new(data.to_vec())), "peekat" => Do::Peek(hash(&s("who"))?), "peeked" => Do::Peeked(hash(&s("who"))?, Arc::new(data.to_vec())), "watch" => Do::Watch(hash(&s("who"))?, n("height").unwrap_or(0) as u32), _ => return None,
    })
}
unsafe fn bytes<'a>(p: *const u8, n: usize) -> &'a [u8] { if p.is_null() || n == 0 { &[] } else { unsafe { std::slice::from_raw_parts(p, n) } } }
/// Nothing that goes wrong in here may take the window down with it.
fn safely<R>(or: R, f: impl FnOnce() -> R) -> R { std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(or) }

/// Starts it all. `dir`: where the history lies. The news come on threads of their own.
/// # Safety
/// `dir` points at `len` bytes, and `hear` lives as long as the program.
#[unsafe(no_mangle)] pub unsafe extern "C" fn alcove_start(dir: *const u8, len: usize, hear: Hear) -> i32 {
    let dir = String::from_utf8_lossy(unsafe { bytes(dir, len) }).into_owned(); safely(1, move || {
        let _ = HEAR.set(hear); let mut n = NODE.lock().unwrap(); if n.is_some() { return 0 }
        let node = Node::start(Options { dir: dir.into(), keyring: true, setup: || Setup { port: std::env::var("ALCOVE_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(0), bootstrap: std::env::var("ALCOVE_BOOT").ok().map(|b| vec![b]), ..Default::default() } });
        #[cfg(windows)] { *stream::FILM.lock().unwrap() = Some(node.air.film.clone()) } let hear = node.hear.clone(); std::thread::spawn(move || { while let Ok(x) = hear.recv_blocking() { safely((), || news(x)) } }); *n = Some(Running { node }); 0
    })
}
/// One wish, with bytes beside it for a file. 0: understood.
/// # Safety
/// The pointers point at as many bytes as they say.
#[unsafe(no_mangle)] pub unsafe extern "C" fn alcove_do(json: *const u8, len: usize, data: *const u8, data_len: usize) -> i32 {
    let (j, d) = unsafe { (bytes(json, len), bytes(data, data_len)) }; safely(1, || { let Ok(v) = serde_json::from_slice::<Value>(j) else { return 2 }; if let Some(r) = sound(&v) { return r } let Some(w) = wish(&v, d) else { return 3 }; let n = NODE.lock().unwrap(); match &*n { Some(r) if r.node.tell.send(w).is_ok() => 0, _ => 4 } })
}
/// Is this a whole code, without typing mistakes?
/// # Safety
/// `s` points at `len` bytes.
#[unsafe(no_mangle)] pub unsafe extern "C" fn alcove_is_code(s: *const u8, len: usize) -> i32 { let s = String::from_utf8_lossy(unsafe { bytes(s, len) }).into_owned(); safely(0, || Code::read(&s).is_some() as i32) }
/// Says goodbye, so that the friend sees it at once.
#[unsafe(no_mangle)] pub extern "C" fn alcove_stop() { let n = NODE.lock().unwrap().take(); drop(n) }
/// What has to do with sound never leaves this file's neighbour.
fn sound(v: &Value) -> Option<i32> {
    let b = |k: &str| v[k].as_bool().unwrap_or(false); match v["do"].as_str()? {
        "voice" => if b("on") { let air = NODE.lock().unwrap().as_ref().map(|r| r.node.air.clone()); Some(!air.is_some_and(voice::on) as i32) } else { voice::off(); Some(0) },
        /* for tests: a line that carries only this many kilobits */ "thin" => { alcove_core::film::THIN.store(v["kbit"].as_u64()? as u32, std::sync::atomic::Ordering::Relaxed); Some(0) }
        "mute" => { voice::mute(b("on")); Some(0) } "deafen" => { voice::deafen(b("on")); Some(0) } "volume" => { let x = v["v"].as_f64()? as f32; match v["who"].as_str().and_then(hash) { Some(w) => voice::one(w, x), None => voice::volume(v["which"].as_str()?, x) } Some(0) }
        #[cfg(windows)] "look" => { let on = b("on"); if on { Some(!hash(v["who"].as_str()?).is_some_and(stream::look) as i32) } else { stream::away(); Some(0) } }
        #[cfg(windows)] "size" => { let n = |k: &str| v[k].as_f64().unwrap_or(0.0); stream::size(n("w") as u32, n("h") as u32, n("scale") as f32); Some(0) }
        #[cfg(windows)] "hide" => { *HIGH.lock().unwrap() = 0; stream::hide(); hear::stop(2); Some(0) }
        #[cfg(windows)] "hear" => { hear::start(1, v["pid"].as_u64()? as u32); Some(0) } #[cfg(windows)] "hearstop" => { hear::stop(1); Some(0) } _ => None,
    }
}
/// Samples in: kind 0 the microphone (one channel), 1 music and 2 a stream (two channels), 48000 a second.
/// # Safety
/// `pcm` points at `n` samples.
#[unsafe(no_mangle)] pub unsafe extern "C" fn alcove_give(kind: i32, pcm: *const f32, n: usize) { if pcm.is_null() || n == 0 { return } let p = unsafe { std::slice::from_raw_parts(pcm, n) }; safely((), || voice::give(kind.max(0) as usize, p)) }
/// Samples out for the speakers, two channels.
/// # Safety
/// `to` has room for `n` samples.
#[unsafe(no_mangle)] pub unsafe extern "C" fn alcove_next(to: *mut f32, n: usize) { if to.is_null() || n == 0 { return } let t = unsafe { std::slice::from_raw_parts_mut(to, n) }; safely((), || voice::next(t)) }
/// A question that is answered at once, with JSON. Gives the length of the answer.
/// # Safety
/// `to` has room for `room` bytes.
#[unsafe(no_mangle)] pub unsafe extern "C" fn alcove_ask(json: *const u8, len: usize, to: *mut u8, room: usize) -> usize {
    let j = unsafe { bytes(json, len) }; let a = safely(String::from("null"), || serde_json::from_slice::<Value>(j).ok().and_then(|v| ask(&v)).unwrap_or(Value::Null).to_string()); if a.len() > room { return 0 } unsafe { std::ptr::copy_nonoverlapping(a.as_ptr(), to, a.len()) } a.len()
}
/// New versions: `look` and `fetch` take as long as the internet does, so the window asks on a thread of its own.
fn ask(v: &Value) -> Option<Value> { use alcove_core::update; let dir = || std::path::PathBuf::from(v["dir"].as_str().unwrap_or(".")); match v["do"].as_str()? {
    "version" => Some(json!(update::VERSION)), "percent" => Some(json!(update::percent())),
    "newer" => Some(match update::look(&dir()) { Ok(n) => json!({ "version": n }), Err(e) => json!({ "wrong": e }) }), "fetch" => Some(match update::fetch(&dir()) { Ok(f) => json!({ "file": f.to_string_lossy() }), Err(e) => json!({ "wrong": e }) }), #[cfg(windows)] "apps" => Some(hear::apps()), #[cfg(windows)] "shown" => { use std::sync::atomic::Ordering::Relaxed; Some(json!([stream::SHOWN.swap(0, Relaxed), stream::TALL.load(Relaxed), stream::BROAD.load(Relaxed), stream::HEAVY.swap(false, Relaxed)])) } _ => None } }
/// Something to stream: a GraphicsCaptureItem from Windows' own dialog. 0: fine.
/// # Safety
/// `item` is one, or null for the main screen.
#[cfg(windows)] #[unsafe(no_mangle)] pub unsafe extern "C" fn alcove_show(item: *mut std::ffi::c_void, height: i32, fps: i32, sound: i32) -> i32 { safely(1, || { *STREAM_SOUND.lock().unwrap() = (sound != 0).then_some(0); let ok = unsafe { stream::show(item, height.max(0) as u32, fps.max(0) as u32) }; let watched = *HIGH.lock().unwrap(); if ok && watched > 0 { stream::go(watched) } !ok as i32 }) }
/// A game's own window, and with `sound` only what that program plays. 0: fine.
#[cfg(windows)] #[unsafe(no_mangle)] pub extern "C" fn alcove_game(window: isize, pid: u32, height: i32, fps: i32, sound: i32) -> i32 { safely(1, || { *STREAM_SOUND.lock().unwrap() = (sound != 0).then_some(pid); let ok = stream::window(window, height.max(0) as u32, fps.max(0) as u32); let watched = *HIGH.lock().unwrap(); if ok && watched > 0 { stream::go(watched) } !ok as i32 }) }
/// The sheet with the friend's pictures, for the window to show.
#[cfg(windows)] #[unsafe(no_mangle)] pub extern "C" fn alcove_sheet() -> *mut std::ffi::c_void { safely(std::ptr::null_mut(), stream::chain) }
