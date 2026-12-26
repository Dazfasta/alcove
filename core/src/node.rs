//! All of it together, running in its own thread beside the window. The window sends `Do`, and hears `News`.
//!
//! There is one room. Everybody in it has a line of their own to everybody else, with keys of its own, so nobody carries what
//! the others say. Whoever lets somebody in tells the rest where to meet them; the first thing two people do then is to agree on
//! a new secret that the one in the middle does not know.
use crate::{Result, keys::{Code, Me, Public, Secret, compare, random}, film::{Film, Shot}, link::{Friend, Link, OFFLINE, Setup, Step, speaks}, place::Side, store::{Buddy, Intro, Pal, Self_, Store}, talk::{Change, File, Hash, Id, LONGEST, Msg, Op, Talk}};
use mainline::async_dht::AsyncDht;
use quinn::{Connection, RecvStream, SendStream};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, path::PathBuf, sync::{Arc, Mutex}, time::Duration};
use std::sync::atomic::Ordering::Relaxed;
use tokio::{sync::{broadcast, mpsc, watch}, time::{sleep, timeout}};

pub const BIGGEST: u64 = 100 << 20;
/// How many there can be in the room, me included. Everybody sends to everybody, so more would be heavy for a normal line.
pub const MOST: usize = 8;
#[derive(Debug, Clone)]
pub enum Do { Name(String), Color(u8), Invite, Join(Code), Stop, Compared(Public, bool), /// One of them, or everybody and everything that was said.
    Forget(Option<Public>), /// Somebody I removed may come back.
    Back(Public), Say { room: u8, text: String, answers: Option<Id> }, Send { room: u8, name: String, bytes: Arc<Vec<u8>>, picture: bool }, Edit(Id, String), Delete(Id), Like(Id, String), Typing(bool), Want(Hash), Call(CallState), Show(Option<Show>), /// Whose stream, and how high. A height of zero: not any more.
    Watch(Public, u32), /// A test friend, only while there is nobody else: `true` makes the code, `false` forgets everything again.
    Trial(bool), /// Please come to the lounge. `false`: not any more, or, from the one who is rung: not now.
    Ring(Public, bool), /// The game I play, while I am in the lounge: its name and its small picture.
    Playing(Option<Game>), /// A small picture of their stream, please.
    Peek(Public), /// The picture they asked for.
    Peeked(Public, Arc<Vec<u8>>), /// A picture of me, for beside my name. Empty: only the letter.
    Look(Arc<Vec<u8>>), /// Say, Send or Typing, but only for this one.
    Private(Public, Box<Do>), Quit }
/// What somebody streams. Nothing is sent until a friend wants to watch.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Show { pub height: u32, pub fps: u32, pub sound: bool }
/// A game somebody plays. `icon` is a small picture of it, or empty.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Game { pub name: String, pub icon: Vec<u8> }
/// The most a picture from a friend may weigh: it has to fit in one message.
pub const PICTURE: usize = 48 << 10;
/// A picture of a person is a small JPEG and nothing else. Its first bytes say how big it is, before anything unpacks it.
pub fn is_look(b: &[u8]) -> bool {
    let two = |i: usize| Some((*b.get(i)? as usize) << 8 | *b.get(i + 1)? as usize);
    let size = || { let mut i = 2; loop { if *b.get(i)? != 0xff { return None } match *b.get(i + 1)? { 0xc0..=0xc2 => return Some((two(i + 7)?, two(i + 5)?)), 0xc3..=0xcf if b[i + 1] != 0xc4 && b[i + 1] != 0xcc => return None, 0xda => return None, _ => i += 2 + two(i + 2)? } } };
    b.len() <= PICTURE && b.starts_with(&[0xff, 0xd8]) && size().is_some_and(|(w, h)| (1..=512).contains(&w) && (1..=512).contains(&h))
}
/// Who sits in the lounge, and what they share. `music` is what they are playing for everybody.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CallState { pub inside: bool, pub muted: bool, pub music: Option<String>, /// They have turned off all sound. Last, as an older Alcove neither sends nor reads it.
    #[serde(deserialize_with = "perhaps")] pub deaf: bool }
fn perhaps<'a, D: serde::Deserializer<'a>>(d: D) -> std::result::Result<bool, D::Error> { Ok(bool::deserialize(d).unwrap_or(false)) }
/// Somebody in the room. `gone`: removed, but what they said is still there.
#[derive(Debug, Clone, PartialEq)]
pub struct Person { pub who: Public, pub name: String, pub number: String, pub compared: bool, pub gone: bool }
#[derive(Debug, Clone)]
pub enum News {
    Ready { name: String, color: u8, friends: Vec<Person>, msgs: Vec<Msg>, keyring: bool, code: Option<(String, bool)> }, Broken(String), Code(String), /// None: the one who has my code.
    Dot(Option<Public>, Step), Away(Public), /// They are here, or something about them changed.
    Friend(Person), /// Somebody let a new one in.
    Came { who: Person, by: Public }, Full, /// Reached somebody, up to here.
    Delivered(u64), Changed(Change, Option<Msg>), Typing(Public, bool), Seen(Option<String>), File(Hash, Arc<Vec<u8>>), Progress(Hash, f64), TooBig, Call(Public, CallState), Ping(Public, u32), Show(Public, Option<Show>), /// The highest that anybody who watches asks for. None: nobody does.
    Watch(Option<u32>, Vec<Public>), Key, /// Somebody came with my code; it is worth nothing now.
    Used, /// How much their Alcove knows.
    Speaks(Public, u8), /// They want me in the lounge. `false`: they gave up, or cannot come when I rang.
    Ring(Public, bool), Playing(Public, Option<Game>), /// They want to see a small picture of my stream.
    Peek(Public), Peeked(Public, Arc<Vec<u8>>), /// The picture of somebody, or of me. Empty: they have none.
    Look(Option<Public>, Arc<Vec<u8>>), /// Their Alcove knows private messages.
    CanPrivate(Public), /// They have got everything up to here, also what was private.
    Reached(Public, u64),
}
#[derive(Serialize, Deserialize, Debug)]
enum Frame { Hello { name: String, have: u64, secret: Hash }, Pair { name: String }, Op { nr: u64, op: Op }, Have(u64), Typing(bool), Want(Hash), Name(String), Call(CallState), Show(Option<Show>), Watch(Option<u32>), Key,
    /// Everybody I know, so that you can introduce those I do not.
    Room(Vec<Public>), Meet { who: Public, name: String, secret: Secret, first: bool }, Met(Public), Ring(bool), Playing(Option<Game>), Peek, Peeked(Vec<u8>), Look(Vec<u8>) }
const FRAME: usize = 64 << 10;

async fn put(s: &mut SendStream, f: &Frame) -> Result<()> { let b = postcard::to_allocvec(f)?; s.write_all(&(b.len() as u32).to_le_bytes()).await?; s.write_all(&b).await?; Ok(()) }
async fn get(r: &mut RecvStream) -> Result<Frame> { let mut n = [0; 4]; r.read_exact(&mut n).await?; let n = u32::from_le_bytes(n) as usize; if n > FRAME { return Err("too long".into()) } let mut b = vec![0; n]; r.read_exact(&mut b).await?; Ok(postcard::from_bytes(&b)?) }
fn tag(s: &Secret) -> Hash { blake3::derive_key("alcove 2026 do we have the same secret", s) }
fn tidy_name(s: &str) -> String { s.chars().filter(|c| !c.is_control() && !matches!(*c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).take(32).collect::<String>().trim().into() }

pub struct Node { pub tell: mpsc::UnboundedSender<Do>, pub hear: async_channel::Receiver<News>, done: Option<std::sync::mpsc::Receiver<()>>, pub air: Air }
/// Says goodbye properly, so the friends see it at once instead of after twenty seconds.
impl Drop for Node { fn drop(&mut self) { let _ = self.tell.send(Do::Quit); if let Some(d) = self.done.take() { let _ = d.recv_timeout(Duration::from_millis(1500)); } } }
type Ear = Box<dyn Fn(&Public, &[u8]) + Send + Sync>;
/// The short way for sound: no queue, no waiting. What is lost is lost, as it has to be when people talk.
#[derive(Clone, Default)]
pub struct Air { conns: Arc<Mutex<HashMap<Public, (Connection, bool)>>>, ear: Arc<Mutex<Option<Ear>>>, pub film: Film, /// The piece of voice sent just before, to send once more.
    before: Arc<Mutex<Option<(std::time::Instant, Vec<u8>)>>> }
impl Air {
    /// To everybody who sits in the lounge. The sound of a stream (it begins with a 3) only to those who watch it.
    pub fn send(&self, b: Vec<u8>) {
        let only = b.first() == Some(&3);
        // voice goes twice: every packet carries the one before it, so that one that gets lost is not missed
        let twice = (b.first() == Some(&VOICE)).then(|| self.before.lock().unwrap().replace((std::time::Instant::now(), b.clone()))).flatten().filter(|p| p.0.elapsed() < Duration::from_millis(100)).map(|p| bytes::Bytes::from(double(&p.1, &b)));
        let b: bytes::Bytes = b.into(); for (w, (c, inside)) in self.conns.lock().unwrap().iter() { if *inside && (!only || self.film.watched_by(w)) { let t = twice.as_ref().filter(|t| speaks(c) >= 6 && c.max_datagram_size().is_some_and(|m| t.len() <= m)); let _ = c.send_datagram(t.unwrap_or(&b).clone()); } }
    }
    /// Whether anybody else sits in the lounge. As long as nobody does, voice need not even be made.
    pub fn company(&self) -> bool { self.conns.lock().unwrap().values().any(|c| c.1) }
    pub fn listen(&self, f: Option<Ear>) { *self.ear.lock().unwrap() = f }
}
/// The first byte of a voice packet, and of two of them in one.
const VOICE: u8 = 1; const TWICE: u8 = 9;
fn double(before: &[u8], now: &[u8]) -> Vec<u8> { let mut t = Vec::with_capacity(before.len() + now.len() + 1); t.push(TWICE); t.extend_from_slice(&((before.len() - 1) as u16).to_le_bytes()); t.extend_from_slice(&before[1..]); t.extend_from_slice(&now[1..]); t }
fn halves(b: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> { let n = u16::from_le_bytes([*b.get(1)?, *b.get(2)?]) as usize; let (a, c) = b.get(3..)?.split_at_checked(n)?; let one = |x: &[u8]| { let mut v = vec![VOICE]; v.extend_from_slice(x); v }; Some((one(a), one(c))) }
/// Which pieces of voice have been passed on already: the newest number, and which of the sixty-three before it. Everything comes twice,
/// and whoever plays it must not notice: a sound that begins anew with other numbers would never be believed if each of them came twice.
#[derive(Default)] struct Once { who: [u8; 4], top: Option<u16>, seen: u64 }
impl Once {
    fn first(&mut self, b: &[u8]) -> bool {
        if b.first() != Some(&VOICE) || b.len() < 13 { return true } let (n, who) = (u16::from_be_bytes([b[3], b[4]]), [b[9], b[10], b[11], b[12]]);
        let d = match self.top { Some(t) if who == self.who => n.wrapping_sub(t) as i16, _ => i16::MAX };
        if !(-63..=63).contains(&d) { *self = Once { who, top: Some(n), seen: 1 }; return true }
        if d > 0 { self.top = Some(n); self.seen = self.seen << d | 1; return true } let bit = 1u64 << -d; let new = self.seen & bit == 0; self.seen |= bit; new
    }
}
/// For measuring: this many packets of sound in a hundred never arrive.
pub static LOSE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn lost() -> bool { static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1); let p = LOSE.load(Relaxed) as u64; p > 0 && (N.fetch_add(1, Relaxed).wrapping_mul(0x9E3779B97F4A7C15) >> 33) % 100 < p }
pub struct Options { pub dir: PathBuf, pub keyring: bool, pub setup: fn() -> Setup }
impl Node {
    pub fn start(o: Options) -> Self {
        let (tell, todo) = mpsc::unbounded_channel(); let (out, hear) = async_channel::unbounded(); let (bye, done) = std::sync::mpsc::channel(); let air = Air::default(); let air2 = air.clone();
        std::thread::Builder::new().name("alcove".into()).spawn(move || { let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("threads"); rt.block_on(async { if let Err(e) = run(o, todo, out.clone(), air2).await { let _ = out.send(News::Broken(e.to_string())).await; } }); let _ = bye.send(()); rt.shutdown_background(); }).expect("a thread");
        Node { tell, hear, done: Some(done), air }
    }
}

/// The way to one friend, or to whoever has my code (`who` is empty until they come).
struct Line { who: Mutex<Option<Public>>, code: Mutex<Option<(Code, Side)>>, end: Mutex<Option<quinn::Endpoint>>, task: Mutex<Option<tokio::task::JoinHandle<()>>> }
impl Line { fn who(&self) -> Option<Public> { *self.who.lock().unwrap() } }
struct Room { store: Store, key: Me, setup: fn() -> Setup, me: Mutex<Self_>, talk: Mutex<Talk>, out: async_channel::Sender<News>, fresh: watch::Sender<u64>, /// Something to introduce.
    intro: watch::Sender<u64>, live: broadcast::Sender<(Option<Public>, Arc<Frame>)>, lines: Mutex<Vec<Arc<Line>>>, notes: tokio::sync::Mutex<Option<AsyncDht>>, wanted: Mutex<HashSet<Hash>>, air: Air, call: Mutex<CallState>, playing: Mutex<Option<Game>>, show: Mutex<Option<Show>>, watch: Mutex<HashMap<Public, u32>>, reached: Mutex<u64>, coming: Mutex<HashSet<Hash>>, /// The disk is behind: something could not be written.
    behind: std::sync::atomic::AtomicBool, /// How much I had said when the program started.
    start: usize }
impl Room {
    /// This computer moved to another network. The old lines lead nowhere: everybody is looked for again at once.
    fn moved(self: &Arc<Self>) { let all: Vec<Public> = self.me.lock().unwrap().here().map(|p| p.b.who).collect(); for w in all { self.begin(Some(w), None) } }
    /// A line to somebody. If there already is one to them, that one ends.
    fn begin(self: &Arc<Self>, who: Option<Public>, code: Option<(Code, Side)>) {
        self.cut(who, None); let line = Arc::new(Line { who: who.into(), code: code.into(), end: Default::default(), task: Default::default() }); self.lines.lock().unwrap().push(line.clone()); let mut t = line.task.lock().unwrap(); *t = Some(tokio::spawn(keep_going(self.clone(), line.clone())));
    }
    /// Everybody, and everything that was said.
    fn forget_all(self: &Arc<Self>) { let room = self; let _ = room.store.keep_code(None); let all: Vec<_> = room.lines.lock().unwrap().iter().map(|l| l.who()).collect(); for w in all { room.cut(w, None) } room.wanted.lock().unwrap().clear(); *room.reached.lock().unwrap() = 0; { let mut m = room.me.lock().unwrap(); for p in &m.pals { let _ = room.store.keep_look(Some(&p.b.who), &[]); } m.pals.clear(); m.intros.clear() } room.save(); let mut t = room.talk.lock().unwrap(); *t = Talk::default(); let r = room.store.rewrite(&t); room.behind.store(r.is_err(), Relaxed); room.try_(r); room.store.tidy(&t) }
    fn invite(self: &Arc<Self>) { let c = Code::new(); if self.try_(self.store.keep_code(Some(&(c.clone(), true)))) { self.say(News::Code(c.to_string())); self.begin(None, Some((c, Side::A))) } }
    /// Goes on waiting for the one who has my code, or whose code I have.
    fn wait(self: &Arc<Self>) { if let Some((c, made)) = self.store.code() { self.begin(None, Some((c, if made { Side::A } else { Side::B }))) } }
    /// Really ends it: nothing we send after this reaches them.
    fn cut(&self, who: Option<Public>, but: Option<&Arc<Line>>) {
        let mut old = vec![]; self.lines.lock().unwrap().retain(|l| if l.who() == who && but.is_none_or(|b| !Arc::ptr_eq(b, l)) { old.push(l.clone()); false } else { true });
        for l in old { if let Some(t) = l.task.lock().unwrap().take() { t.abort() } if let Some(w) = who && but.is_none() { self.alone(&w) } if let Some(e) = l.end.lock().unwrap().take() { e.close(0u32.into(), b"bye") } }
    }
    /// They are not there: no call, no stream, not writing.
    fn alone(&self, w: &Public) { self.air.conns.lock().unwrap().remove(w); self.watches(*w, None, None); for n in [News::Typing(*w, false), News::Call(*w, CallState::default()), News::Show(*w, None), News::Playing(*w, None), News::Away(*w)] { self.say(n) } }
    /// Who watches my stream, and how high it has to be for them.
    fn watches(&self, w: Public, h: Option<u32>, c: Option<Connection>) { self.air.film.way(w, h.and(c)); let (was, had, now) = { let mut m = self.watch.lock().unwrap(); let had = m.contains_key(&w); let was = m.values().max().copied(); match h { Some(h) => { m.insert(w, h); } None => { m.remove(&w); } } (was, had, m.values().max().copied()) }; if was != now || had || h.is_some() { let mut all: Vec<Public> = self.watch.lock().unwrap().keys().copied().collect(); all.sort_unstable(); self.say(News::Watch(now, all)) } }
    fn person(&self, w: &Public) -> Option<Person> { self.me.lock().unwrap().pals.iter().find(|p| p.b.who == *w).map(|p| self.shown(p)) }
    fn shown(&self, p: &Pal) -> Person { Person { who: p.b.who, name: p.b.name.clone(), number: compare(&self.key.public(), &p.b.who), compared: p.b.compared, gone: p.gone } }
    /// Where in my list this friend begins.
    fn count_from(&self, w: &Public) -> i64 { self.me.lock().unwrap().pal(w).map_or(0, |p| p.from) }
    fn reach(&self, n: i64) { let mut r = self.reached.lock().unwrap(); if n > *r as i64 { *r = n as u64; self.say(News::Delivered(n as u64)) } }
    /// These two do not know each other yet. Both are told, whenever they are here.
    fn introduce(&self, a: Public, b: Public) {
        let new = { let mut m = self.me.lock().unwrap(); let has = |m: &Self_, to, who| m.intros.iter().find(|i| i.to == to && i.who == who).cloned(); let (x, y) = (has(&m, a, b), has(&m, b, a)); let secret = x.as_ref().or(y.as_ref()).map_or_else(random, |i| i.secret); let first = x.as_ref().map(|i| i.first).or(y.as_ref().map(|i| !i.first)).unwrap_or(true);
            if x.is_none() { m.intros.push(Intro { to: a, who: b, secret, first }) } if y.is_none() { m.intros.push(Intro { to: b, who: a, secret, first: !first }) } x.is_none() || y.is_none() };
        if new { self.save(); self.intro.send_modify(|n| *n += 1) }
    }
    /// What this friend gets to see of my list: nothing from before they came, and no words that were changed back then.
    /// And nothing that is only for somebody else.
    fn for_them(&self, who: &Public, level: u8, i: usize, from: i64) -> Option<Op> { let t = self.talk.lock().unwrap(); let op = t.mine.get(i)?; if let Op::Private { to, .. } = op && (to != who || level < 7) { return Some(Op::Delete { id: 0 }) } if from > 0 && let Op::Edit { id, .. } = op.what() && !t.mine[(from as usize).min(i)..i].iter().any(|o| matches!(o.what(), Op::Say { id: x, .. } if x == id)) { return Some(Op::Delete { id: 0 }) } Some(op.clone()) }
    fn try_(&self, r: Result<()>) -> bool { if let Err(e) = &r { self.say(News::Broken(e.to_string())) } r.is_ok() }
    fn say(&self, n: News) { let _ = self.out.try_send(n); }
    fn tell(&self, to: Option<Public>, f: Frame) { let _ = self.live.send((to, Arc::new(f))); }
    fn save(&self) { let m = self.me.lock().unwrap(); if let Err(e) = self.store.save(&m) { self.say(News::Broken(e.to_string())) } }
    /// Whom a message is private with: what is done to it stays there too.
    fn with(&self, id: crate::talk::Id) -> Option<Public> { self.talk.lock().unwrap().get(id).and_then(|m| m.with) }
    fn add(&self, who: Option<Public>, op: Op) {
        let mut t = self.talk.lock().unwrap(); let i = t.count() as u64; let (change, scrub) = t.add(who, op);
        let r = if scrub || self.behind.load(Relaxed) { self.store.rewrite(&t) } else { self.store.append(i, who, match who { None => t.mine.last(), Some(w) => t.theirs[&w].last() }.expect("just added")) }; self.behind.store(r.is_err(), Relaxed); if let Err(e) = r { self.say(News::Broken(e.to_string())) } if matches!(change, Some(Change::Gone(_))) { self.store.tidy(&t) }
        if let Some(c) = change { let id = match &c { Change::New(i) | Change::Edited(i) | Change::Gone(i) | Change::Liked(i, _) => *i }; let m = t.get(id).cloned(); drop(t); self.say(News::Changed(c, m)) } else { drop(t) } if who.is_none() { self.fresh.send_modify(|n| *n += 1) }
    }
}

async fn run(o: Options, mut todo: mpsc::UnboundedReceiver<Do>, out: async_channel::Sender<News>, air: Air) -> Result<()> {
    let store = Store::open(o.dir, o.keyring).await?; let mut me = store.me()?;
    // it ended in the middle of a trial: what is left of the test friend goes now
    if store.tried() { me.pals.clear(); me.intros.clear(); store.save(&me)?; store.rewrite(&Talk::default())?; let _ = store.keep_code(None); store.back()?; }
    let talk = store.talk()?; store.tidy(&talk); let key = Me::from_seed(me.seed)?; let waiting = store.code();
    let start = talk.mine.len(); let room = Arc::new(Room { start, store, key, setup: o.setup, me: me.into(), talk: talk.into(), out, fresh: watch::channel(0).0, intro: watch::channel(0).0, live: broadcast::channel(64).0, lines: Default::default(), notes: Default::default(), wanted: Default::default(), air, call: Default::default(), show: Default::default(), playing: Default::default(), watch: Default::default(), reached: Default::default(), coming: Default::default(), behind: Default::default() }); room.air.film.here();
    let all: Vec<Public> = { let m = room.me.lock().unwrap(); room.say(News::Ready { name: m.name.clone(), color: m.color, friends: m.pals.iter().map(|p| room.shown(p)).collect(), msgs: room.talk.lock().unwrap().msgs.clone(), keyring: room.store.in_keyring, code: waiting.as_ref().map(|c| (c.0.to_string(), c.1)) }); for w in std::iter::once(None).chain(m.pals.iter().map(|p| Some(p.b.who))) { let b = room.store.look(w.as_ref()); if is_look(&b) { room.say(News::Look(w, Arc::new(b))) } } for w in room.store.able() { room.say(News::CanPrivate(w)) } m.here().map(|p| p.b.who).collect() };
    for w in all { room.begin(Some(w), None) } room.wait();
    // Wi-Fi to the phone's network, a VPN on or off: our address at home changes. Nothing is sent to find that out
    let watcher = { let room = room.clone(); tokio::spawn(async move { if (room.setup)().near.is_some() { return } let mut last = crate::wire::routes(); loop { sleep(Duration::from_secs(2)).await; let now = crate::wire::routes(); if !now.is_empty() && now != last { let had = !last.is_empty(); last = now; if had { *room.notes.lock().await = None; room.moved() } } } }) };
    while let Some(d) = todo.recv().await {
        let (only, d) = match d { Do::Private(w, d) if matches!(*d, Do::Say { .. } | Do::Send { .. } | Do::Typing(_)) => (Some(w), *d), d => (None, d) };
        match d {
            Do::Name(n) => { let n = tidy_name(&n); room.me.lock().unwrap().name = n.clone(); room.save(); room.tell(None, Frame::Name(n)) }
            Do::Look(b) => if b.is_empty() || is_look(&b) { let r = room.store.keep_look(None, &b); room.try_(r); room.say(News::Look(None, b.clone())); room.tell(None, Frame::Look(b.to_vec())) }
            Do::Color(c) => { room.me.lock().unwrap().color = c; room.save() }
            Do::Invite => { if room.me.lock().unwrap().here().count() + 1 >= MOST { room.say(News::Full); continue } room.invite() }
            // somebody with a code comes into a room; two rooms are never made into one
            Do::Join(c) => { if room.me.lock().unwrap().here().count() > 0 { room.say(News::Full); continue } if !room.try_(room.store.keep_code(Some(&(c.clone(), false)))) { continue } room.begin(None, Some((c, Side::B))) }
            Do::Call(c) => { *room.call.lock().unwrap() = c.clone(); room.tell(None, Frame::Call(c)) }
            Do::Ring(w, y) => room.tell(Some(w), Frame::Ring(y)),
            Do::Playing(g) => { let g = g.filter(|g| g.icon.len() <= PICTURE); *room.playing.lock().unwrap() = g.clone(); room.tell(None, Frame::Playing(g)) }
            Do::Peek(w) => room.tell(Some(w), Frame::Peek),
            Do::Peeked(w, b) => if b.len() <= PICTURE && room.show.lock().unwrap().is_some() { room.tell(Some(w), Frame::Peeked(b.to_vec())) }
            Do::Show(s) => { *room.show.lock().unwrap() = s.clone(); if s.is_none() { let all: Vec<Public> = room.watch.lock().unwrap().keys().copied().collect(); for w in all { room.watches(w, None, None) } } room.tell(None, Frame::Show(s)) }
            Do::Watch(w, h) => room.tell(Some(w), Frame::Watch((h > 0).then_some(h))),
            Do::Stop => if room.try_(room.store.keep_code(None)) { room.cut(None, None) },
            Do::Compared(w, y) => { if let Some(p) = room.me.lock().unwrap().pal_mut(&w) { p.b.compared = y } room.save() }
            Do::Forget(Some(w)) => { { let mut m = room.me.lock().unwrap(); if let Some(p) = m.pal_mut(&w) { p.gone = true } m.intros.retain(|i| i.to != w && i.who != w) } room.save(); room.cut(Some(w), None) }
            Do::Back(w) => { let len = room.talk.lock().unwrap().mine.len() as i64; let ok = { let mut m = room.me.lock().unwrap(); let some = m.here().count() + 1 < MOST; match m.pals.iter_mut().find(|p| p.b.who == w && p.gone) { Some(p) if some => { p.gone = false; p.fresh = true; p.from = len; true } _ => false } }; if ok { room.save(); room.begin(Some(w), None) } else { room.say(News::Full) } }
            Do::Forget(None) => room.forget_all(),
            // the code that waits for a real friend is put away as long as the test friend is here
            Do::Trial(true) => { if !room.me.lock().unwrap().pals.is_empty() || !room.try_(room.store.aside()) { continue } room.invite() }
            Do::Trial(false) => { room.forget_all(); if room.try_(room.store.back().map(|_| ())) { room.wait() } }
            Do::Say { room: r, text, answers } => { let text: String = text.chars().take(LONGEST).collect(); let op = room.talk.lock().unwrap().say(r, text, answers, None); room.add(None, op.only_for(only)) }
            Do::Send { room: r, name, bytes, picture } => if bytes.len() as u64 > BIGGEST { room.say(News::TooBig) } else { let hash = match room.store.keep(&bytes) { Ok(h) => h, Err(e) => { room.say(News::Broken(e.to_string())); continue } }; let f = File { name: name.chars().take(100).collect(), size: bytes.len() as u64, hash, picture }; let op = room.talk.lock().unwrap().say(r, String::new(), None, Some(f)); room.add(None, op.only_for(only)); room.say(News::File(hash, bytes)) },
            Do::Edit(id, text) => { let text = text.chars().take(LONGEST).collect(); room.add(None, Op::Edit { id, text }.only_for(room.with(id))) }
            Do::Delete(id) => room.add(None, Op::Delete { id }.only_for(room.with(id))),
            Do::Like(id, emoji) => { let on = room.talk.lock().unwrap().get(id).is_some_and(|m| !m.likes.iter().any(|l| l.0 == emoji && l.1)); room.add(None, Op::Like { id, emoji, on }.only_for(room.with(id))) }
            Do::Quit => break,
            Do::Typing(y) => room.tell(only, Frame::Typing(y)), Do::Private(..) => {}
            Do::Want(h) => if room.store.has(&h) { let r = room.clone(); tokio::task::spawn_blocking(move || match r.store.file(&h) { Ok(b) => r.say(News::File(h, Arc::new(b))), Err(e) => r.say(News::Broken(e.to_string())) }); } else if !room.coming.lock().unwrap().contains(&h) && room.wanted.lock().unwrap().insert(h) { let all: Vec<_> = room.talk.lock().unwrap().msgs.iter().filter(|m| m.file.as_ref().is_some_and(|f| f.hash == h)).filter_map(|m| m.who).collect(); for w in all { room.tell(Some(w), Frame::Want(h)) } },
        }
    }
    watcher.abort(); if room.behind.load(Relaxed) { let _ = room.store.rewrite(&room.talk.lock().unwrap()); }
    let mut ends = tokio::task::JoinSet::new(); for l in std::mem::take(&mut *room.lines.lock().unwrap()) { if let Some(e) = l.end.lock().unwrap().take() { e.close(0u32.into(), b"bye"); let l = l.clone(); ends.spawn(async move { let _ = timeout(Duration::from_millis(900), e.wait_idle()).await; if let Some(t) = l.task.lock().unwrap().take() { t.abort() } }); } } while ends.join_next().await.is_some() {}
    Ok(())
}

/// Finds one friend, talks until the connection ends, and starts looking again. For ever.
async fn keep_going(room: Arc<Room>, line: Arc<Line>) {
    loop {
        let one = async { let near = (room.setup)().near.is_some(); let dht = if near { Link::notes(&(room.setup)())? } else { let mut n = room.notes.lock().await; match &*n { Some(d) => d.clone(), None => { let d = Link::notes(&(room.setup)())?; *n = Some(d.clone()); d } } }; if !near && !dht.bootstrapped().await { *room.notes.lock().await = None; return Err(OFFLINE.into()) }
            let link = Arc::new(Link::with(room.key.clone(), (room.setup)(), dht)?); *line.end.lock().unwrap() = Some(link.end.clone());
            let (l, r) = (link.clone(), room.clone()); let _eye = Drop_(tokio::spawn(async move { loop { sleep(Duration::from_secs(6)).await; r.say(News::Seen(l.seen_as().await.map(|a| a.ip().to_string()))); sleep(Duration::from_secs(60)).await } }));
            loop {
                let f = match line.who() { Some(w) => room.me.lock().unwrap().pal(&w).map(|p| p.friend()).ok_or("not a friend any more")?, None => { let (c, side) = line.code.lock().unwrap().clone().ok_or("nobody to look for")?; Friend { secrets: vec![(c.secret(), side)], who: None } } };
                let (r, at) = (room.clone(), line.who()); let (c, who) = link.meet(&f, move |s| r.say(News::Dot(at, s))).await?; let e = session(&room, &line, c.clone(), who).await; c.close(0u32.into(), b""); if line.who().is_some() { room.alone(&who) }
                // gone without a word: perhaps it is me who has a new address outside. Then what I knew about the others out there is old
                if e.is_err() { sleep(Duration::from_millis(400)).await; if !near { *room.notes.lock().await = None; break } }
            }
            #[allow(unreachable_code)] Ok::<(), crate::Error>(()) };
        // should anything in there fail badly, only this part starts again. After a lost friend it starts again at once
        if let Err(e) = one.await { let e = e.to_string(); if e != OFFLINE { eprintln!("alcove: {e}") } else { room.say(News::Dot(line.who(), Step::Looking { seen_from_outside: false, steady: false })) } if line.who().is_some_and(|w| room.me.lock().unwrap().pal(&w).is_none()) { return } sleep(Duration::from_secs(5)).await }
    }
}
struct Drop_(tokio::task::JoinHandle<()>);
impl Drop for Drop_ { fn drop(&mut self) { self.0.abort() } }

async fn session(room: &Arc<Room>, line: &Arc<Line>, c: Connection, who: Public) -> Result<()> {
    // the lower key speaks first here too, so there is exactly one stream for the conversation
    let key = &room.key; let (mut s, mut r) = if key.public() < who { let mut x = c.open_bi().await?; x.0.write_all(b"T").await?; x } else { let mut x = timeout(Duration::from_secs(10), c.accept_bi()).await??; let mut t = [0]; x.1.read_exact(&mut t).await?; x };
    let mut heard = room.live.subscribe(); let mut fresh = room.fresh.subscribe(); let mut intro = room.intro.subscribe(); let mut again = room.air.film.again.subscribe();
    let mut shared = [0u8; 32]; c.export_keying_material(&mut shared, b"alcove 2026 our secret", b"").map_err(|_| "no shared secret")?;
    let known = room.me.lock().unwrap().pal(&who).is_some_and(|p| !p.given); let name = room.me.lock().unwrap().name.clone(); if !known { put(&mut s, &Frame::Pair { name: name.clone() }).await?; }
    let hello = |room: &Room| Frame::Hello { name: name.clone(), have: room.talk.lock().unwrap().heard(&who) as u64, secret: room.me.lock().unwrap().pal(&who).map_or([0; 32], |p| tag(&p.b.secret)) };
    let mut greeted = known; if known { put(&mut s, &hello(room)).await?; }
    let (into, mut frames) = mpsc::channel::<Frame>(64); let _ear = Drop_(tokio::spawn(async move { while let Ok(f) = get(&mut r).await { if into.send(f).await.is_err() { return } } }));
    let (r2, c2) = (room.clone(), c.clone()); let _files = Drop_(tokio::spawn(async move { while let Ok(x) = c2.accept_uni().await { let r = r2.clone(); let trip = c2.rtt(); tokio::spawn(async move { let mut x = x; let mut h = [0; 32]; if x.read_exact(&mut h).await.is_err() { return } if Shot::is(&h) { r.air.film.take(who, h, x, trip).await } else { let _ = take_file(&r, h, x).await; } }); } }));
    let level = speaks(&c); let sound = level >= 2;
    let (r3, c3) = (room.clone(), c.clone()); let _air = Drop_(tokio::spawn(async move { let mut once = Once::default(); while let Ok(b) = c3.read_datagram().await { if lost() { continue } if let Some(f) = &*r3.air.ear.lock().unwrap() { let mut go = |b: &[u8]| if once.first(b) { f(&who, b) }; if b.first() != Some(&TWICE) { go(&b) } else if let Some((before, now)) = halves(&b) { go(&before); go(&now) } } } }));
    let mut peeked: Option<std::time::Instant> = None; let mut tick = tokio::time::interval(Duration::from_secs(3)); let hello_by = tokio::time::Instant::now() + Duration::from_secs(12); let mut sent: Option<usize> = None;       // how far into my list the friend has come, once they told me
    let turns = Arc::new(tokio::sync::Semaphore::new(3)); let mut from = 0i64; let mut told: HashSet<Public> = HashSet::new(); let mut news = false;
    let here = |room: &Room| if let Some(p) = room.person(&who) { room.say(News::Friend(p)) };
    loop {
        // a few at a time, and listening in between: if both only talked, both would wait for ever
        let mut more = false; if let Some(n) = &mut sent { for _ in 0..16 { let op = room.for_them(&who, level, *n, from); more = op.is_some(); let Some(op) = op else { break }; *n += 1; put(&mut s, &Frame::Op { nr: (*n as i64 - from) as u64, op }).await?; } }
        if news && level >= 4 { news = false; let all: Vec<Frame> = { let m = room.me.lock().unwrap(); m.intros.iter().filter(|i| i.to == who && !told.contains(&i.who)).filter_map(|i| m.pal(&i.who).map(|p| Frame::Meet { who: i.who, name: p.b.name.clone(), secret: i.secret, first: i.first })).collect() }; for f in all { if let Frame::Meet { who, .. } = &f { told.insert(*who); } put(&mut s, &f).await?; } }
        tokio::select! {
            _ = std::future::ready(()), if more => {}
            f = frames.recv() => match f.ok_or("the friend left")? {
                Frame::Pair { name: n } => {
                    // both know each other's key now. From here on we meet at a place only this connection could give us
                    let len = room.talk.lock().unwrap().mine.len() as i64; let n = tidy_name(&n); {
                        let code = line.code.lock().unwrap().clone(); let mut m = room.me.lock().unwrap(); let old = m.pals.iter().position(|p| p.b.who == who); let is = old.is_some_and(|i| !m.pals[i].gone);
                        if !is { if code.is_none() || line.who().is_some() { return Err("not expected".into()) } if m.here().count() + 1 >= MOST { drop(m); room.say(News::Full); return Err("the room is full".into()) } }
                        let was = old.map(|i| m.pals.remove(i)); let (before, side) = match (was.as_ref().filter(|_| is), &code) { (Some(p), _) => (Some(p.b.old.unwrap_or(p.b.secret)), if p.b.old.is_some() { p.was } else { p.b.inviter }), (None, Some(c)) => (Some(c.0.secret()), c.1 == Side::A), _ => (None, true) };
                        let b = Buddy { who, name: n, secret: shared, old: before, inviter: was.as_ref().filter(|_| is).map_or(code.as_ref().is_some_and(|c| c.1 == Side::A), |p| p.b.inviter), compared: was.as_ref().is_some_and(|p| p.b.compared) };
                        // somebody new begins here; what was said before is not for them
                        let at = old.unwrap_or(m.pals.len()); m.pals.insert(at, match was { Some(p) if is => Pal { b, given: false, was: side, ..p }, _ => Pal { b, from: len, fresh: true, given: false, was: side, gone: false } });
                    } room.save(); *line.who.lock().unwrap() = Some(who); room.cut(Some(who), Some(line));
                    if known { put(&mut s, &Frame::Pair { name: name.clone() }).await?; } here(room); put(&mut s, &hello(room)).await?; greeted = true;
                }
                Frame::Hello { name: n, have, secret } => {
                    let n = tidy_name(&n); let mut changed = false; { let mut m = room.me.lock().unwrap(); let p = m.pal_mut(&who).ok_or("not a friend yet")?; if p.b.name != n { p.b.name = n; changed = true } if tag(&p.b.secret) == secret && p.b.old.take().is_some() { changed = true } if p.fresh { p.from -= have.min(1 << 40) as i64; p.fresh = false; changed = true } from = p.from } if changed { room.save() }
                    here(room); room.say(News::Speaks(who, level)); remember(room, &who, have)?; let at = from + have as i64; sent = Some(at.max(0) as usize); room.reach(at); room.say(News::Reached(who, at.max(0) as u64)); if level >= 7 { let mut v = room.store.able(); if !v.contains(&who) { v.push(who); let r = room.store.keep_able(&v); room.try_(r); } room.say(News::CanPrivate(who)) } if line.code.lock().unwrap().take().is_some() { let _ = room.store.keep_code(None); room.say(News::Used) }
                    if sound { room.air.conns.lock().unwrap().insert(who, (c.clone(), false)); } let call = room.call.lock().unwrap().clone(); if sound && call != CallState::default() { put(&mut s, &Frame::Call(call)).await?; } let show = room.show.lock().unwrap().clone(); if level >= 3 && show.is_some() { put(&mut s, &Frame::Show(show)).await?; } let playing = room.playing.lock().unwrap().clone(); if level >= 6 && playing.is_some() { put(&mut s, &Frame::Playing(playing)).await?; } if level >= 7 { let b = room.store.look(None); put(&mut s, &Frame::Look(b)).await?; } if !greeted { put(&mut s, &hello(room)).await?; greeted = true }
                    let mut miss: Vec<Hash> = room.talk.lock().unwrap().msgs.iter().filter(|m| m.who == Some(who)).filter_map(|m| m.file.as_ref()).filter(|f| !room.store.has(&f.hash) && (f.picture && f.size <= 25 << 20 || room.wanted.lock().unwrap().contains(&f.hash))).map(|f| f.hash).collect(); { let c = room.coming.lock().unwrap(); miss.sort_unstable(); miss.dedup(); miss.retain(|h| !c.contains(h)) } for h in miss { room.wanted.lock().unwrap().insert(h); put(&mut s, &Frame::Want(h)).await?; }
                    if level >= 4 { news = true; let all = room.me.lock().unwrap().pals.iter().map(|p| p.b.who).collect(); put(&mut s, &Frame::Room(all)).await?; }
                }
                // before the hello, only the hello is listened to
                _ if sent.is_none() => return Err("not a friend yet".into()),
                Frame::Op { nr, op } => { let op = match op { Op::Private { to, .. } if to != key.public() => Op::Delete { id: 0 }, o => o }; let have = room.talk.lock().unwrap().heard(&who) as u64; if nr == have + 1 { let want = match op.what() { Op::Say { file: Some(f), .. } if f.picture && f.size <= 25 << 20 && !room.store.has(&f.hash) => Some(f.hash), _ => None }; room.add(Some(who), op); put(&mut s, &Frame::Have(nr)).await?; if let Some(h) = want { room.wanted.lock().unwrap().insert(h); put(&mut s, &Frame::Want(h)).await?; } } else if nr > have + 1 { return Err("something is missing".into()) } }
                Frame::Room(v) => { let all: Vec<Public> = room.me.lock().unwrap().here().map(|p| p.b.who).filter(|w| *w != who && !v.contains(w)).collect(); for w in all { room.introduce(who, w) } }
                Frame::Meet { who: w, name: n, secret, first } => {
                    let b = Buddy { who: w, name: tidy_name(&n), secret, old: None, inviter: first, compared: false }; let len = room.talk.lock().unwrap().mine.len() as i64; let on = room.air.conns.lock().unwrap().contains_key(&w);
                    let go = w != key.public() && w != who && { let mut m = room.me.lock().unwrap(); let full = m.here().count() + 1 >= MOST; match m.pals.iter_mut().find(|p| p.b.who == w) {
                        Some(p) if p.gone || on => false,
                        // two of them introduced us at the same time: we look in both places, and agree on the lower
                        Some(p) if p.given => if secret < p.b.secret { p.move_to(secret, first); true } else if secret != p.b.secret && p.b.old.is_none_or(|o| secret < o) { p.b.old = Some(secret); p.was = first; true } else { false },
                        // they have lost my address and got a new one
                        Some(p) => { p.move_to(secret, first); p.given = true; true }
                        None if full => false, None => { m.pals.push(Pal { b, from: len, fresh: true, given: true, was: first, gone: false }); true } } };
                    if go { room.save(); if let Some(p) = room.person(&w) { room.say(News::Came { who: p, by: who }) } room.begin(Some(w), None) } put(&mut s, &Frame::Met(w)).await?;
                }
                Frame::Met(w) => { room.me.lock().unwrap().intros.retain(|i| i.to != who || i.who != w); room.save() }
                Frame::Call(c) => { if let Some(x) = room.air.conns.lock().unwrap().get_mut(&who) { x.1 = c.inside } room.say(News::Call(who, CallState { music: c.music.map(|m| tidy_name(&m)), ..c })) }
                Frame::Show(x) => room.say(News::Show(who, x.map(|x| Show { height: x.height.min(9999), fps: x.fps.min(999), ..x }))),
                Frame::Watch(h) => if h.is_none() || room.show.lock().unwrap().is_some() { room.watches(who, h, Some(c.clone())) },
                Frame::Key => room.say(News::Key), Frame::Ring(y) => room.say(News::Ring(who, y)),
                Frame::Playing(g) => room.say(News::Playing(who, g.filter(|g| g.icon.len() <= PICTURE).map(|g| Game { name: tidy_name(&g.name), ..g }))),
                // only while I stream, and not more often than once a second
                Frame::Peek => if room.show.lock().unwrap().is_some() && peeked.is_none_or(|t| t.elapsed() > Duration::from_millis(900)) { peeked = Some(std::time::Instant::now()); room.say(News::Peek(who)) },
                Frame::Peeked(b) => if b.len() <= PICTURE { room.say(News::Peeked(who, Arc::new(b))) },
                Frame::Have(n) => { let n = from + n.min(1 << 40) as i64; room.reach(n); room.say(News::Reached(who, n.max(0) as u64)) }
                Frame::Typing(y) => room.say(News::Typing(who, y)),
                // kept, so that it is there also when they are not
                Frame::Look(b) => if (b.is_empty() || is_look(&b)) && room.store.look(Some(&who)) != b { let r = room.store.keep_look(Some(&who), &b); room.try_(r); room.say(News::Look(Some(who), Arc::new(b))) },
                Frame::Name(n) => { let n = tidy_name(&n); if let Some(p) = room.me.lock().unwrap().pal_mut(&who) { p.b.name = n } room.save(); here(room) }
                Frame::Want(h) => { let mine = room.talk.lock().unwrap().msgs.iter().any(|m| m.mine && m.nr as i64 > from && m.with.is_none_or(|w| w == who) && m.file.as_ref().is_some_and(|f| f.hash == h)); if mine { let (c, r, turns) = (c.clone(), room.clone(), turns.clone()); tokio::spawn(async move { let Ok(_turn) = turns.acquire_owned().await else { return }; let b = tokio::task::spawn_blocking(move || r.store.file(&h)).await; if let Ok(Ok(b)) = b && let Ok(mut s) = c.open_uni().await { let _ = s.set_priority(i32::MIN); if s.write_all(&h).await.is_ok() && s.write_all(&b).await.is_ok() { let _ = s.finish(); let _ = s.stopped().await; } } }); } }
            },
            // a friend who never says hello is not really there: hang up and knock again
            _ = tokio::time::sleep_until(hello_by), if sent.is_none() => return Err("no hello".into()),
            _ = tick.tick() => if sent.is_some() { room.say(News::Ping(who, c.rtt().as_millis() as u32)) },
            f = heard.recv() => if let Ok((to, f)) = f && greeted && to.is_none_or(|w| w == who) && level >= match *f { Frame::Call(_) => 2, Frame::Show(_) | Frame::Watch(_) | Frame::Key => 3, Frame::Ring(_) => 5, Frame::Playing(_) | Frame::Peek | Frame::Peeked(_) => 6, Frame::Look(_) => 7, _ => 1 } { put(&mut s, &f).await?; },
            _ = again.changed(), if level >= 3 => if room.air.film.watching() == Some(who) { put(&mut s, &Frame::Key).await? },
            _ = intro.changed() => news = sent.is_some(),
            _ = fresh.changed() => {},
            e = c.closed() => return Err(e.into()),
        }
    }
}

/// The friend has heard more from me than I know of: my history was put back from a backup. The numbers go on where the friend
/// is, and what I have said since then is said again (what they already have is not shown twice).
fn remember(room: &Room, who: &Public, have: u64) -> Result<()> {
    let mut t = room.talk.lock().unwrap(); let len = t.mine.len(); let have = room.count_from(who) + have as i64; let gap = (have - len as i64).max(0) as usize; if gap == 0 { return Ok(()) } if gap > 200_000 { return Err("the friend has more than I ever said".into()) }
    let again: Vec<Op> = t.mine[room.start.min(len)..].to_vec(); for o in std::iter::repeat_n(Op::Delete { id: 0 }, gap).chain(again) { t.add(None, o); } let r = room.store.rewrite(&t); room.behind.store(r.is_err(), Relaxed); r
}

/// Only files we asked for, never bigger than promised, and only if they are what they said.
async fn take_file(room: &Arc<Room>, h: Hash, r: RecvStream) -> Result<()> {
    if !room.wanted.lock().unwrap().remove(&h) { return Err("not asked for".into()) } room.coming.lock().unwrap().insert(h); let x = take_it(room, h, r).await; room.coming.lock().unwrap().remove(&h); if x.is_err() { room.wanted.lock().unwrap().insert(h); } x      // cut off: asked for again next time
}
async fn take_it(room: &Arc<Room>, h: Hash, mut r: RecvStream) -> Result<()> {
    let size = room.talk.lock().unwrap().files().find(|f| f.hash == h).map(|f| f.size).filter(|s| *s <= BIGGEST).ok_or("not part of the talk")? as usize; let mut b = Vec::with_capacity(size.min(4 << 20)); let mut told = 0;
    while let Some(c) = r.read_chunk(256 << 10, true).await? { if b.len() + c.bytes.len() > size { return Err("more than promised".into()) } b.extend_from_slice(&c.bytes); if b.len() - told > size / 40 { told = b.len(); room.say(News::Progress(h, b.len() as f64 / size as f64)) } }
    if blake3::hash(&b).as_bytes() != &h { return Err("not what it should be".into()) } let r2 = room.clone(); let b = Arc::new(b); let b2 = b.clone(); let k = tokio::task::spawn_blocking(move || r2.store.keep(&b2)).await?; room.try_(k.map(|_| ())); room.say(News::File(h, b)); Ok(())
}

#[cfg(test)]
mod tests {
    #[test] fn every_piece_of_voice_is_played_once() {
        let p = |who: u8, n: u16| { let mut b = vec![1u8, 0x80, 96]; b.extend(n.to_be_bytes()); b.extend([0; 4]); b.extend([0, 0, 0, who, 7]); b }; let mut o = super::Once::default(); let mut go = |who, n| o.first(&p(who, n));
        assert!(go(1, 65534)); assert!(!go(1, 65534) && go(1, 65535)); assert!(!go(1, 65535) && go(1, 0), "past the last number"); assert!(go(1, 3) && go(1, 2) && !go(1, 3) && !go(1, 2) && go(1, 1) && !go(1, 1), "out of order");
        assert!(go(2, 4) && !go(2, 4) && go(2, 5), "another sound"); assert!(go(2, 40_000) && !go(2, 40_000) && go(2, 40_001), "begun anew"); assert!(!go(2, 40_001) && go(2, 39_990) && !go(2, 39_990)); assert!(super::Once::default().first(&[2, 1]) && super::Once::default().first(&[1]));
    }
    #[test] fn two_voice_packets_in_one() { let (a, b) = (vec![1u8, 2, 3], vec![1u8, 4]); assert_eq!(super::halves(&super::double(&a, &b)), Some((a, b))); assert!(super::halves(&[9]).is_none() && super::halves(&[9, 9, 9, 1]).is_none()) }
    use super::*; use crate::store::tests::dir; use std::sync::OnceLock;
    static NET: OnceLock<Vec<String>> = OnceLock::new(); fn setup() -> Setup { Setup { port: 0, bootstrap: NET.get().cloned(), ask_router: false, near: None } }
    fn net() { NET.get_or_init(|| { let n = mainline::Testnet::builder(20).build().unwrap(); let b = n.bootstrap.clone(); std::mem::forget(n); b }); }
    struct T { n: Node, d: PathBuf }
    impl T {
        fn at(d: PathBuf) -> Self { T { n: Node::start(Options { dir: d.clone(), keyring: false, setup }), d } }
        fn tell(&self, d: Do) { self.n.tell.send(d).unwrap() }
        async fn until<R>(&self, what: &str, mut f: impl FnMut(News) -> Option<R>) -> R { timeout(Duration::from_secs(50), async { loop { let x = self.n.hear.recv().await.unwrap(); if let News::Broken(e) = &x { panic!("{e}") } if let Some(r) = f(x) { return r } } }).await.unwrap_or_else(|_| panic!("never: {what}")) }
        async fn text(&self, s: &str) -> Msg { self.until(s, |n| match n { News::Changed(Change::New(_), Some(m)) if m.text == s => Some(m), _ => None }).await }
    }
    #[tokio::test(flavor = "multi_thread")] async fn a_whole_friendship() {
        net(); let (a, b) = (T::at(dir()), T::at(dir())); a.tell(Do::Name("Anna".into())); b.tell(Do::Name("Bo\u{202e}\n".into())); a.tell(Do::Invite);
        let code = a.until("a code", |n| if let News::Code(c) = n { Some(c) } else { None }).await; b.tell(Do::Join(Code::read(&code).unwrap()));
        let pal = |n| if let News::Friend(p) = n { Some((p.name, p.number)) } else { None }; let ((na, xa), (nb, xb)) = tokio::join!(a.until("a friend", pal), b.until("a friend", pal)); assert_eq!((na.as_str(), nb.as_str()), ("Bo", "Anna")); assert_eq!(xa, xb);
        a.tell(Do::Say { room: 0, text: "hello".into(), answers: None }); let m = b.text("hello").await; assert!(!m.mine); a.until("delivered", |n| matches!(n, News::Delivered(1)).then_some(())).await; b.tell(Do::Say { room: 0, text: "hi!".into(), answers: Some(m.id) }); assert_eq!(a.text("hi!").await.answers, Some(m.id));
        b.tell(Do::Like(m.id, "👍".into())); a.until("a like", |n| matches!(n, News::Changed(Change::Liked(..), Some(m)) if m.likes.len() == 1 && !m.likes[0].1 && m.likes[0].2.len() == 1).then_some(())).await; a.tell(Do::Edit(m.id, "hello there".into())); b.until("an edit", |n| matches!(n, News::Changed(Change::Edited(_), Some(m)) if m.text == "hello there").then_some(())).await;
        a.tell(Do::Typing(true)); b.until("typing", |n| matches!(n, News::Typing(_, true)).then_some(())).await;
        let pic: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7 >> 3) as u8).collect(); a.tell(Do::Send { room: 2, name: "p.png".into(), bytes: Arc::new(pic.clone()), picture: true }); let got = b.until("a picture", |n| if let News::File(_, b) = n { Some(b) } else { None }).await; assert_eq!(*got, pic);
        // one goes away; the other keeps writing; everything arrives when they are back, once, at a new address
        let d = b.d.clone(); drop(b); a.until("gone", |n| matches!(n, News::Away(_)).then_some(())).await; for i in 0..5 { a.tell(Do::Say { room: 1, text: format!("later {i}"), answers: None }) } a.tell(Do::Delete(m.id)); sleep(Duration::from_millis(300)).await;
        let b = T::at(d); let old = b.until("ready", |n| if let News::Ready { friends, msgs, .. } = n { assert_eq!(friends[0].name, "Anna"); Some(msgs) } else { None }).await; assert_eq!(old.len(), 3); for i in 0..5 { b.text(&format!("later {i}")).await; } b.until("taken back", |n| matches!(n, News::Changed(Change::Gone(i), _) if i == m.id).then_some(())).await;
        // both restart, and still find each other without a code
        let (da, db) = (a.d.clone(), b.d.clone()); drop(a); drop(b); sleep(Duration::from_millis(500)).await; let (a, b) = (T::at(da.clone()), T::at(db.clone())); let (x, y) = tokio::join!(a.until("a friend", pal), b.until("a friend", pal)); assert_eq!(x.1, y.1); b.tell(Do::Say { room: 0, text: "still here".into(), answers: None }); a.text("still here").await;
        // the lounge, and sound on the short way
        b.tell(Do::Call(CallState { inside: true, ..Default::default() })); let wb = a.until("they sit down", |n| if let News::Call(w, c) = n && c.inside { Some(w) } else { None }).await; a.tell(Do::Call(CallState { inside: true, music: Some("Song".into()), ..Default::default() })); let c = b.until("a call", |n| if let News::Call(_, c) = n && c.inside { Some(c) } else { None }).await; assert_eq!(c.music.as_deref(), Some("Song")); let (tx, rx) = std::sync::mpsc::channel(); b.n.air.listen(Some(Box::new(move |_, x| { let _ = tx.send(x.to_vec()); }))); for i in 0..50u8 { a.n.air.send(vec![i; 300]); sleep(Duration::from_millis(5)).await } sleep(Duration::from_millis(200)).await; assert!(rx.try_iter().count() > 45);
        // a stream: only sent to somebody who watches, whole and in order
        a.tell(Do::Show(Some(Show { height: 1440, fps: 60, sound: true }))); let wa = b.until("a stream", |n| if let News::Show(w, Some(s)) = n && s.height == 1440 { Some(w) } else { None }).await; assert_ne!(wa, wb); b.tell(Do::Watch(wa, 1080)); a.until("somebody watches", |n| matches!(n, News::Watch(Some(1080), _)).then_some(())).await;
        let (tx, rx) = std::sync::mpsc::channel(); b.n.air.film.watch(Some((wa, Box::new(move |x| { let _ = tx.send(x); })))); for i in 0..120u32 { let whole = i == 0; assert!(a.n.air.film.send(whole, i as u64, vec![i as u8; if whole { 900_000 } else { 40_000 }])); sleep(Duration::from_millis(8)).await } sleep(Duration::from_millis(400)).await;
        let got: Vec<_> = rx.try_iter().collect(); assert_eq!(got.len(), 120); for (i, g) in got.iter().enumerate() { assert_eq!((g.nr, g.at, g.data[0]), (i as u32, i as u64, i as u8)) } assert_eq!(a.n.air.film.line().age, Duration::ZERO); b.tell(Do::Watch(wa, 0)); a.until("nobody watches", |n| matches!(n, News::Watch(None, _)).then_some(())).await;
        for d in [da, db] { let _ = std::fs::remove_dir_all(d); }
    }
    async fn two() -> (T, T) { net(); let (a, b) = (T::at(dir()), T::at(dir())); a.tell(Do::Name("Anna".into())); b.tell(Do::Name("Bo".into())); a.tell(Do::Invite); let code = a.until("a code", |n| if let News::Code(c) = n { Some(c) } else { None }).await; b.tell(Do::Join(Code::read(&code).unwrap())); let pal = |n| matches!(n, News::Friend(_)).then_some(()); tokio::join!(a.until("a friend", pal), b.until("a friend", pal)); (a, b) }
    #[tokio::test(flavor = "multi_thread")] async fn it_rings_and_they_cannot() {
        net(); let (a, b) = (T::at(dir()), T::at(dir())); a.tell(Do::Invite); let code = a.until("a code", |n| if let News::Code(c) = n { Some(c) } else { None }).await; b.tell(Do::Join(Code::read(&code).unwrap())); let pal = |n| if let News::Friend(p) = n { Some(p.who) } else { None }; let (wb, wa) = tokio::join!(a.until("a friend", pal), b.until("a friend", pal)); sleep(Duration::from_millis(400)).await;
        a.tell(Do::Ring(wb, true)); assert_eq!(b.until("it rings", |n| if let News::Ring(w, true) = n { Some(w) } else { None }).await, wa); b.tell(Do::Ring(wa, false)); assert_eq!(a.until("not now", |n| if let News::Ring(w, false) = n { Some(w) } else { None }).await, wb);
    }
    #[tokio::test(flavor = "multi_thread")] async fn a_removed_friend_hears_nothing_more() {
        let (a, b) = two().await; a.tell(Do::Say { room: 0, text: "x".into(), answers: None }); b.text("x").await; b.tell(Do::Call(CallState { inside: true, ..Default::default() })); a.until("they sit down", |n| matches!(n, News::Call(_, c) if c.inside).then_some(())).await; let (tx, rx) = std::sync::mpsc::channel(); b.n.air.listen(Some(Box::new(move |_, x| { let _ = tx.send(x.to_vec()); }))); a.tell(Do::Forget(None)); sleep(Duration::from_millis(400)).await; let _ = rx.try_iter().count();
        for i in 0..50u8 { a.n.air.send(vec![i; 300]); sleep(Duration::from_millis(5)).await } sleep(Duration::from_millis(200)).await; assert_eq!(rx.try_iter().count(), 0, "the microphone still reached them"); timeout(Duration::from_secs(4), b.until("gone", |n| matches!(n, News::Away(_)).then_some(()))).await.expect("they still see me as here");
    }
    #[tokio::test(flavor = "multi_thread")] async fn an_old_backup_still_works() {
        let (a, b) = two().await; for i in 0..3 { a.tell(Do::Say { room: 0, text: format!("early {i}"), answers: None }); b.text(&format!("early {i}")).await; } sleep(Duration::from_millis(200)).await; let keep = std::fs::read(a.d.join("talk2")).unwrap(); for i in 0..3 { a.tell(Do::Say { room: 0, text: format!("late {i}"), answers: None }); b.text(&format!("late {i}")).await; }
        let d = a.d.clone(); drop(a); std::fs::write(d.join("talk2"), keep).unwrap(); let a = T::at(d); a.tell(Do::Say { room: 0, text: "written before we met again".into(), answers: None }); b.text("written before we met again").await; b.tell(Do::Say { room: 0, text: "good".into(), answers: None }); a.text("good").await; a.tell(Do::Say { room: 0, text: "after".into(), answers: None }); b.text("after").await;
    }
    #[tokio::test(flavor = "multi_thread")] async fn started_before_the_internet_was_there() {
        static EARLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true); fn late() -> Setup { if EARLY.load(std::sync::atomic::Ordering::Relaxed) { Setup { bootstrap: Some(vec!["not.there.invalid:6881".into()]), ..setup() } } else { setup() } }
        let (a, b) = two().await; let d = a.d.clone(); drop(a); let a = T { n: Node::start(Options { dir: d.clone(), keyring: false, setup: late }), d }; sleep(Duration::from_secs(6)).await; EARLY.store(false, std::sync::atomic::Ordering::Relaxed); a.until("a friend", |n| matches!(n, News::Friend(_)).then_some(())).await; b.tell(Do::Say { room: 0, text: "there you are".into(), answers: None }); a.text("there you are").await;
    }
    #[tokio::test(flavor = "multi_thread")] async fn a_file_that_was_cut_off_comes_later() {
        let (a, b) = two().await; let big: Vec<u8> = (0..60_000_000u32).map(|i| (i * 11 >> 4) as u8).collect(); a.tell(Do::Send { room: 0, name: "film.bin".into(), bytes: Arc::new(big.clone()), picture: false }); let h = b.until("the file's name", |n| if let News::Changed(_, Some(Msg { file: Some(f), .. })) = n { Some(f.hash) } else { None }).await; b.tell(Do::Want(h)); b.until("some of it", |n| matches!(n, News::Progress(_, p) if p < 0.9).then_some(())).await;
        let d = a.d.clone(); drop(a); b.until("gone", |n| matches!(n, News::Away(_)).then_some(())).await; let _a = T::at(d); assert!(b.until("all of it", |n| if let News::File(_, x) = n { Some(x) } else { None }).await[..] == big[..]);
    }
    #[tokio::test(flavor = "multi_thread")] async fn a_disk_that_says_no_is_not_the_end() {
        let (a, b) = two().await; std::fs::remove_dir_all(a.d.join("files")).unwrap(); std::fs::write(a.d.join("files"), "in the way").unwrap(); a.tell(Do::Send { room: 0, name: "x".into(), bytes: Arc::new(vec![1; 50]), picture: false }); sleep(Duration::from_millis(300)).await; a.tell(Do::Say { room: 0, text: "still alive".into(), answers: None }); b.text("still alive").await;
    }
    #[tokio::test(flavor = "multi_thread")] async fn a_code_survives_a_restart() {
        let d = dir(); let a = T::at(d.clone()); a.tell(Do::Invite); let c = a.until("a code", |n| if let News::Code(c) = n { Some(c) } else { None }).await; drop(a); let a = T::at(d.clone()); assert_eq!(a.until("ready", |n| if let News::Ready { code, .. } = n { Some(code) } else { None }).await, Some((c, true))); a.tell(Do::Stop); sleep(Duration::from_millis(200)).await; drop(a);
        let a = T::at(d.clone()); assert_eq!(a.until("ready", |n| if let News::Ready { code, .. } = n { Some(code) } else { None }).await, None); drop(a); let _ = std::fs::remove_dir_all(d);
    }
    /// Somebody in the room makes a code, and a new one comes in with it.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_picture_of_me() {
        let jpeg = |w: u8, n: usize| { let mut v = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xc0, 0, 11, 8, w, 0, w, 0, 1, 1, 0x11, 0]; v.resize(n, 7); v };
        assert!(is_look(&jpeg(1, 90)) && !is_look(&jpeg(9, 90)) && !is_look(&jpeg(1, PICTURE + 1)) && !is_look(b"GIF89a") && !is_look(&[0xff, 0xd8, 0xff]));
        let (a, b) = two().await; let x = Arc::new(jpeg(1, 30000)); a.tell(Do::Look(x.clone())); let of_them = |n| if let News::Look(Some(_), b) = n { Some(b) } else { None };
        assert_eq!(b.until("their picture", of_them).await, x); a.tell(Do::Look(Arc::new(jpeg(9, 90)))); a.tell(Do::Look(Arc::default())); assert!(b.until("no picture", of_them).await.is_empty());
    }
    async fn comes_in(a: &T, name: &str) -> T { let n = T::at(dir()); n.tell(Do::Name(name.into())); a.tell(Do::Invite); let code = a.until("a code", |n| if let News::Code(c) = n { Some(c) } else { None }).await; n.tell(Do::Join(Code::read(&code).unwrap())); let w = name.to_string(); a.until("the new one", |n| matches!(n, News::Friend(p) if p.name == w).then_some(())).await; n }
    async fn sees(t: &T, name: &str) -> Person { let w = name.to_string(); t.until(&format!("sees {name}"), move |n| if let News::Friend(p) = n && p.name == w { Some(p) } else { None }).await }
    fn say(t: &T, s: &str) { t.tell(Do::Say { room: 0, text: s.into(), answers: None }) }
    #[tokio::test(flavor = "multi_thread")] async fn private_between_two() {
        let (a, b) = two().await; let c = comes_in(&b, "Carl").await; let (to_c, _) = tokio::join!(sees(&a, "Carl"), sees(&c, "Anna")); let to_c = to_c.who; sleep(Duration::from_millis(500)).await;
        let only = |d: Do| Do::Private(to_c, Box::new(d)); a.tell(only(Do::Typing(true))); a.tell(only(Do::Say { room: 0, text: "a surprise for Bo".into(), answers: None })); let m = c.text("a surprise for Bo").await; assert_eq!(m.with, m.who); assert!(m.with.is_some());
        // what is done to it later is private as well, from both sides, and so is a file
        c.tell(Do::Like(m.id, "🎁".into())); a.until("the like", |n| matches!(n, News::Changed(Change::Liked(..), Some(m)) if m.likes.len() == 1).then_some(())).await; a.tell(Do::Edit(m.id, "a better surprise".into())); c.until("the edit", |n| matches!(n, News::Changed(Change::Edited(_), Some(m)) if m.text == "a better surprise").then_some(())).await;
        a.tell(only(Do::Send { room: 0, name: "gift.png".into(), bytes: Arc::new(vec![3; 5000]), picture: true })); let got = c.until("the picture", |n| if let News::File(h, b) = n { Some((h, b)) } else { None }).await; assert_eq!(got.1.len(), 5000);
        // Bo hears nothing of it, neither then nor when he comes back, and what is said to all still arrives
        say(&a, "hello all"); let mut heard = vec![]; b.until("only the last", |n| { let s = format!("{n:?}"); let end = s.contains("hello all"); heard.push(s); end.then_some(()) }).await; c.text("hello all").await; assert!(!heard.concat().contains("urprise") && !heard.concat().contains("Typing"), "{heard:?}");
        b.tell(Do::Want(got.0)); sleep(Duration::from_millis(300)).await; let d = b.d.clone(); drop(b); a.tell(only(Do::Say { room: 0, text: "while Bo is out".into(), answers: None })); c.text("while Bo is out").await; let b = T::at(d.clone()); say(&a, "welcome Bo"); b.text("welcome Bo").await; sleep(Duration::from_millis(200)).await;
        let t = Store::open(d, false).await.unwrap().talk().unwrap(); let s = format!("{:?}{:?}{:?}", t.msgs, t.mine, t.theirs); assert!(!s.contains("urprise") && !s.contains("gift") && !s.contains("Bo is out") && !s.contains("Private"), "{s}");
        // and it is all still private after a restart
        let d = c.d.clone(); drop(c); let c = T::at(d); let old = c.until("ready", |n| if let News::Ready { msgs, .. } = n { Some(msgs) } else { None }).await; assert_eq!(old.iter().filter(|m| m.with.is_some()).count(), 3); assert_eq!(old.iter().filter(|m| m.with.is_none()).count(), 2);
    }
    #[tokio::test(flavor = "multi_thread")] async fn four_in_a_room() {
        let (a, b) = two().await; say(&a, "before anybody else"); let old = b.text("before anybody else").await;
        // Bo lets Carl in, and Anna meets Carl without ever having seen the code
        let c = comes_in(&b, "Carl").await; let (x, y) = tokio::join!(sees(&a, "Carl"), sees(&c, "Anna")); assert_eq!(x.number, y.number); say(&a, "hello Carl"); b.text("hello Carl").await; assert_eq!(c.text("hello Carl").await.who, Some(y.who)); say(&c, "hello both"); assert_eq!(a.text("hello both").await.who, Some(x.who)); b.text("hello both").await;
        // the secret they meet with is not the one Bo gave them
        sleep(Duration::from_millis(500)).await; let me = |t: &T| { let d = t.d.clone(); async move { Store::open(d, false).await.unwrap().me().unwrap() } }; let (ma, mc) = (me(&a).await, me(&c).await); let (pa, pc) = (ma.pal(&x.who).unwrap(), mc.pal(&y.who).unwrap()); assert_eq!(pa.b.secret, pc.b.secret); assert!(!pa.given && !pc.given && pa.b.old.is_none()); assert!(me(&b).await.intros.is_empty());
        // and Carl never hears a word from before he came, not even when it is changed now
        a.tell(Do::Edit(old.id, "a secret from before".into())); b.until("the edit", |n| matches!(n, News::Changed(Change::Edited(_), _)).then_some(())).await; say(&a, "after the edit"); c.text("after the edit").await; let t = Store::open(c.d.clone(), false).await.unwrap().talk().unwrap(); assert!(!format!("{:?}{:?}", t.msgs, t.theirs).contains("before")); assert_eq!(t.msgs.len(), 3);
        // Carl may let somebody in too. While Anna is away; she meets Dan when she comes back
        let da = a.d.clone(); drop(a); let d = comes_in(&c, "Dan").await; tokio::join!(sees(&b, "Dan"), sees(&d, "Bo")); say(&d, "where is Anna"); b.text("where is Anna").await; let a = T::at(da); let (x, y) = tokio::join!(sees(&a, "Dan"), sees(&d, "Anna")); assert_eq!(x.number, y.number);
        say(&a, "I am back"); tokio::join!(b.text("I am back"), c.text("I am back"), d.text("I am back"));
        // the lounge: sound goes to those who sit there, and one can tell who is who
        for t in [&b, &d] { t.tell(Do::Call(CallState { inside: true, ..Default::default() })) } for _ in 0..2 { a.until("sits down", |n| matches!(n, News::Call(_, c) if c.inside).then_some(())).await } b.until("Dan sits down", |n| matches!(n, News::Call(_, c) if c.inside).then_some(())).await;
        let ear = |t: &T| { let (tx, rx) = std::sync::mpsc::channel(); t.n.air.listen(Some(Box::new(move |w, x| { let _ = tx.send((*w, x[0])); }))); rx }; let (eb, ec, ed) = (ear(&b), ear(&c), ear(&d)); for i in 0..20 { let mut voice = vec![1; 200]; voice[4] = i; a.n.air.send(voice); b.n.air.send(vec![2; 200]); sleep(Duration::from_millis(10)).await } sleep(Duration::from_millis(200)).await;
        let of = |r: &std::sync::mpsc::Receiver<(Public, u8)>| r.try_iter().fold(HashMap::new(), |mut m: HashMap<(Public, u8), u32>, x| { *m.entry(x).or_default() += 1; m }); assert_eq!(of(&eb).len(), 1); assert_eq!(of(&ec).len(), 0, "Carl is not in the lounge"); let m = of(&ed); assert_eq!(m.len(), 2); assert!(m.values().all(|n| (18..=20).contains(n)), "each piece once: {m:?}"); assert!(m.contains_key(&(y.who, 1)));
        // one stream, two who watch, one who does not
        a.tell(Do::Show(Some(Show { height: 1080, fps: 60, sound: false }))); let mut rs = vec![]; for (t, h) in [(&b, 1080), (&d, 720)] { let w = t.until("a stream", |n| if let News::Show(w, Some(_)) = n { Some(w) } else { None }).await; let (tx, rx) = std::sync::mpsc::channel(); t.n.air.film.watch(Some((w, Box::new(move |x: Shot| { let _ = tx.send(x.nr); })))); rs.push(rx); t.tell(Do::Watch(w, h)); a.until("somebody watches", |n| matches!(n, News::Watch(Some(1080), _)).then_some(())).await; } assert_eq!(a.n.air.film.watchers(), 2);
        for i in 0..60u32 { a.n.air.film.send(i == 0, 0, vec![0; 30_000]); sleep(Duration::from_millis(8)).await } sleep(Duration::from_millis(300)).await; for r in &rs { assert_eq!(r.try_iter().collect::<Vec<_>>(), (0..60).collect::<Vec<_>>()) }
        d.tell(Do::Quit); a.until("Dan is gone", |n| matches!(n, News::Away(w) if w == x.who).then_some(())).await; assert_eq!(a.n.air.film.watchers(), 1);
        // Anna removes Carl: only between the two of them, and he may come back without hearing what he missed
        let wc = me(&a).await.pals.iter().find(|p| p.b.name == "Carl").unwrap().b.who; a.tell(Do::Forget(Some(wc))); sleep(Duration::from_millis(500)).await; say(&a, "not for Carl"); b.text("not for Carl").await; say(&c, "still with Bo"); b.text("still with Bo").await; sleep(Duration::from_secs(2)).await; a.tell(Do::Back(wc)); sees(&a, "Carl").await; say(&a, "welcome back"); let mut got = vec![]; c.until("welcome back", |n| { if let News::Changed(Change::New(_), Some(m)) = n { got.push(m.text) } (got.last().map(String::as_str) == Some("welcome back")).then_some(()) }).await; assert!(!got.contains(&"not for Carl".to_string())); a.text("still with Bo").await;
    }
    /// Two let somebody in at the same moment. The two new ones have never heard of each other, and meet anyway.
    #[tokio::test(flavor = "multi_thread")] async fn two_new_ones_at_once() { let (a, b) = two().await; let (c, d) = tokio::join!(comes_in(&a, "Carl"), comes_in(&b, "Dan")); tokio::join!(sees(&c, "Dan"), sees(&d, "Carl")); say(&c, "all here?"); tokio::join!(a.text("all here?"), b.text("all here?"), d.text("all here?")); }
    #[tokio::test(flavor = "multi_thread")] async fn two_rooms_never_become_one() { let (a, _b) = two().await; let c = T::at(dir()); c.tell(Do::Invite); let code = c.until("a code", |n| if let News::Code(c) = n { Some(c) } else { None }).await; a.tell(Do::Join(Code::read(&code).unwrap())); a.until("no", |n| matches!(n, News::Full).then_some(())).await; }
}
