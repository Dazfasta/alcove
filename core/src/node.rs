//! All of it together, running in its own thread beside the window. The window sends `Do`, and hears `News`.
use crate::{Result, keys::{Code, Me, Secret, compare}, film::{Film, Shot}, link::{Friend, Link, OFFLINE, Setup, Step, speaks}, place::Side, store::{Buddy, Self_, Store}, talk::{Change, File, Hash, Id, LONGEST, Msg, Op, Talk}};
use quinn::{Connection, RecvStream, SendStream};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::PathBuf, sync::{Arc, Mutex}, time::Duration};
use std::sync::atomic::Ordering::Relaxed;
use tokio::{sync::{mpsc, watch}, time::{sleep, timeout}};

pub const BIGGEST: u64 = 100 << 20;
#[derive(Debug, Clone)]
pub enum Do { Name(String), Color(u8), Invite, Join(Code), Stop, Compared(bool), Forget, Say { room: u8, text: String, answers: Option<Id> }, Send { room: u8, name: String, bytes: Arc<Vec<u8>>, picture: bool }, Edit(Id, String), Delete(Id), Like(Id, String), Typing(bool), Want(Hash), Call(CallState), Show(Option<Show>), Watch(Option<u32>), Quit }
/// What somebody streams. Nothing is sent until the friend wants to watch.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Show { pub height: u32, pub fps: u32, pub sound: bool }
/// Who sits in the lounge, and what they share. `music` is what they are playing for both.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CallState { pub inside: bool, pub muted: bool, pub music: Option<String> }
#[derive(Debug, Clone)]
pub enum News {
    Ready { name: String, color: u8, friend: Option<(String, String, bool)>, msgs: Vec<Msg>, delivered: u64, keyring: bool, code: Option<(String, bool)> }, Broken(String),
    Code(String), Dot(Step), Away, Friend { name: String, number: String, compared: bool }, Changed(Change, Option<Msg>), Delivered(u64), Typing(bool), Seen(Option<String>), File(Hash, Arc<Vec<u8>>), Progress(Hash, f64), TooBig, Call(CallState), Old, Ping(u32), Show(Option<Show>), Watch(Option<u32>), Key, CanStream(bool),
}
#[derive(Serialize, Deserialize, Debug)]
enum Frame { Hello { name: String, have: u64, secret: Hash }, Pair { name: String }, Op { nr: u64, op: Op }, Have(u64), Typing(bool), Want(Hash), Name(String), Call(CallState), Show(Option<Show>), Watch(Option<u32>), Key }
const FRAME: usize = 64 << 10;

async fn put(s: &mut SendStream, f: &Frame) -> Result<()> { let b = postcard::to_allocvec(f)?; s.write_all(&(b.len() as u32).to_le_bytes()).await?; s.write_all(&b).await?; Ok(()) }
async fn get(r: &mut RecvStream) -> Result<Frame> { let mut n = [0; 4]; r.read_exact(&mut n).await?; let n = u32::from_le_bytes(n) as usize; if n > FRAME { return Err("too long".into()) } let mut b = vec![0; n]; r.read_exact(&mut b).await?; Ok(postcard::from_bytes(&b)?) }
fn tag(s: &Secret) -> Hash { blake3::derive_key("alcove 2026 do we have the same secret", s) }
fn tidy_name(s: &str) -> String { s.chars().filter(|c| !c.is_control() && !matches!(*c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).take(32).collect::<String>().trim().into() }

pub struct Node { pub tell: mpsc::UnboundedSender<Do>, pub hear: async_channel::Receiver<News>, done: Option<std::sync::mpsc::Receiver<()>>, pub air: Air }
/// Says goodbye properly, so the friend sees it at once instead of after twenty seconds.
impl Drop for Node { fn drop(&mut self) { let _ = self.tell.send(Do::Quit); if let Some(d) = self.done.take() { let _ = d.recv_timeout(Duration::from_millis(1500)); } } }
type Ear = Box<dyn Fn(&[u8]) + Send + Sync>;
/// The short way for sound: no queue, no waiting. What is lost is lost, as it has to be when people talk.
#[derive(Clone, Default)]
pub struct Air { conn: Arc<Mutex<Option<Connection>>>, ear: Arc<Mutex<Option<Ear>>>, pub film: Film }
impl Air {
    pub fn send(&self, b: Vec<u8>) { if let Some(c) = &*self.conn.lock().unwrap() { let _ = c.send_datagram(b.into()); } }
    pub fn listen(&self, f: Option<Ear>) { *self.ear.lock().unwrap() = f }
}
pub struct Options { pub dir: PathBuf, pub keyring: bool, pub setup: fn() -> Setup }
impl Node {
    pub fn start(o: Options) -> Self {
        let (tell, todo) = mpsc::unbounded_channel(); let (out, hear) = async_channel::unbounded(); let (bye, done) = std::sync::mpsc::channel(); let air = Air::default(); let air2 = air.clone();
        std::thread::Builder::new().name("alcove".into()).spawn(move || { let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("threads"); rt.block_on(async { if let Err(e) = run(o, todo, out.clone(), air2).await { let _ = out.send(News::Broken(e.to_string())).await; } }); let _ = bye.send(()); rt.shutdown_background(); }).expect("a thread");
        Node { tell, hear, done: Some(done), air }
    }
}

struct Room { store: Store, me: Mutex<Self_>, talk: Mutex<Talk>, out: async_channel::Sender<News>, fresh: watch::Sender<u64>, wanted: Mutex<HashSet<Hash>>, end: Mutex<Option<quinn::Endpoint>>, air: Air, call: Mutex<CallState>, show: Mutex<Option<Show>>, coming: Mutex<HashSet<Hash>>, /// The disk is behind: something could not be written.
    behind: std::sync::atomic::AtomicBool, /// How much I had said when the program started.
    start: usize }
impl Room {
    /// Really ends it: nothing we send after this reaches anybody.
    fn hang_up(&self) { *self.air.conn.lock().unwrap() = None; self.air.film.connect(None); if let Some(e) = self.end.lock().unwrap().take() { e.close(0u32.into(), b"bye") } }
    /// Nobody is there: no call, no stream, nobody writing.
    fn alone(&self) { for n in [News::Typing(false), News::Call(CallState::default()), News::Show(None), News::Watch(None), News::Away] { self.say(n) } }
    fn try_(&self, r: Result<()>) -> bool { if let Err(e) = &r { self.say(News::Broken(e.to_string())) } r.is_ok() }
    fn say(&self, n: News) { let _ = self.out.try_send(n); }
    fn save(&self) { let m = self.me.lock().unwrap().clone(); if let Err(e) = self.store.save(&m) { self.say(News::Broken(e.to_string())) } }
    fn add(&self, mine: bool, op: Op) {
        let mut t = self.talk.lock().unwrap(); let i = (t.mine.len() + t.theirs.len()) as u64; let (change, scrub) = t.add(mine, op.clone());
        let r = if scrub || self.behind.load(Relaxed) { self.store.rewrite(&t) } else { self.store.append(i, mine, if mine { t.mine.last() } else { t.theirs.last() }.expect("just added")) }; self.behind.store(r.is_err(), Relaxed); if let Err(e) = r { self.say(News::Broken(e.to_string())) } if matches!(change, Some(Change::Gone(_))) { self.store.tidy(&t) }
        if let Some(c) = change { let id = match &c { Change::New(i) | Change::Edited(i) | Change::Gone(i) | Change::Liked(i, _) => *i }; let m = t.get(id).cloned(); drop(t); self.say(News::Changed(c, m)) } else { drop(t) } if mine { self.fresh.send_modify(|n| *n += 1) }
    }
}

async fn run(o: Options, mut todo: mpsc::UnboundedReceiver<Do>, out: async_channel::Sender<News>, air: Air) -> Result<()> {
    let store = Store::open(o.dir, o.keyring).await?; let me = store.me()?; let talk = store.talk()?; store.tidy(&talk);
    let key = Me::from_seed(me.seed)?; let friend = me.buddy.as_ref().map(|b| (b.name.clone(), compare(&key.public(), &b.who), b.compared));
    let waiting = if me.buddy.is_none() { store.code() } else { None };
    out.send(News::Ready { name: me.name.clone(), color: me.color, friend, msgs: talk.msgs.clone(), delivered: 0, keyring: store.in_keyring, code: waiting.as_ref().map(|c| (c.0.to_string(), c.1)) }).await?;
    let start = talk.mine.len(); let room = Arc::new(Room { start, coming: Default::default(), behind: Default::default(), store, me: me.into(), talk: talk.into(), out, fresh: watch::channel(0).0, wanted: Default::default(), end: Default::default(), air, call: Default::default(), show: Default::default() }); room.air.film.here();
    let (live, _) = tokio::sync::broadcast::channel::<Arc<Frame>>(64); let mut code: Option<(Code, Side)> = waiting.map(|(c, made)| (c, if made { Side::A } else { Side::B })); let mut work: Option<tokio::task::JoinHandle<()>> = None;
    let begin = |code: Option<(Code, Side)>, old: Option<tokio::task::JoinHandle<()>>| { let (room, live, key, setup) = (room.clone(), live.clone(), key.clone(), o.setup); tokio::spawn(async move { if let Some(w) = old { w.abort(); let _ = w.await; } keep_going(room, live, key, setup, code).await }) };
    if room.me.lock().unwrap().buddy.is_some() || code.is_some() { work = Some(begin(code.clone(), None)) }
    while let Some(d) = todo.recv().await {
        match d {
            Do::Name(n) => { let n = tidy_name(&n); room.me.lock().unwrap().name = n.clone(); room.save(); let _ = live.send(Arc::new(Frame::Name(n))); }
            Do::Color(c) => { room.me.lock().unwrap().color = c; room.save() }
            Do::Invite => { let c = Code::new(); if !room.try_(room.store.keep_code(Some(&(c.clone(), true)))) { continue } room.say(News::Code(c.to_string())); code = Some((c, Side::A)); work = Some(begin(code.clone(), work.take())) }
            Do::Join(c) => { if !room.try_(room.store.keep_code(Some(&(c.clone(), false)))) { continue } code = Some((c, Side::B)); work = Some(begin(code.clone(), work.take())) }
            Do::Call(c) => { *room.call.lock().unwrap() = c.clone(); let _ = live.send(Arc::new(Frame::Call(c))); }
            Do::Show(s) => { *room.show.lock().unwrap() = s.clone(); let _ = live.send(Arc::new(Frame::Show(s))); }
            Do::Watch(h) => { let _ = live.send(Arc::new(Frame::Watch(h))); }
            Do::Stop => if room.store.keep_code(None).is_ok() && code.take().is_some() && let Some(w) = work.take() { let has = room.me.lock().unwrap().buddy.is_some(); if has { work = Some(w) } else { w.abort(); room.hang_up() } },
            Do::Compared(y) => { if let Some(b) = &mut room.me.lock().unwrap().buddy { b.compared = y } room.save() }
            Do::Forget => { if let Some(w) = work.take() { w.abort(); let _ = w.await; } room.hang_up(); code = None; room.wanted.lock().unwrap().clear(); room.me.lock().unwrap().buddy = None; room.save(); { let mut t = room.talk.lock().unwrap(); *t = Talk::default(); let r = room.store.rewrite(&t); room.behind.store(r.is_err(), Relaxed); room.try_(r); room.store.tidy(&t) } room.alone() }
            Do::Say { room: r, text, answers } => { let text: String = text.chars().take(LONGEST).collect(); let op = room.talk.lock().unwrap().say(r, text, answers, None); room.add(true, op) }
            Do::Send { room: r, name, bytes, picture } => if bytes.len() as u64 > BIGGEST { room.say(News::TooBig) } else { let hash = match room.store.keep(&bytes) { Ok(h) => h, Err(e) => { room.say(News::Broken(e.to_string())); continue } }; let f = File { name: name.chars().take(100).collect(), size: bytes.len() as u64, hash, picture }; let op = room.talk.lock().unwrap().say(r, String::new(), None, Some(f)); room.add(true, op); room.say(News::File(hash, bytes)) },
            Do::Edit(id, text) => { let text = text.chars().take(LONGEST).collect(); room.add(true, Op::Edit { id, text }) }
            Do::Delete(id) => room.add(true, Op::Delete { id }),
            Do::Like(id, emoji) => { let on = room.talk.lock().unwrap().get(id).is_some_and(|m| !m.likes.iter().any(|l| l.0 == emoji && l.1)); room.add(true, Op::Like { id, emoji, on }) }
            Do::Quit => break,
            Do::Typing(y) => { let _ = live.send(Arc::new(Frame::Typing(y))); }
            Do::Want(h) => if room.store.has(&h) { let r = room.clone(); tokio::task::spawn_blocking(move || match r.store.file(&h) { Ok(b) => r.say(News::File(h, Arc::new(b))), Err(e) => r.say(News::Broken(e.to_string())) }); } else if !room.coming.lock().unwrap().contains(&h) && room.wanted.lock().unwrap().insert(h) { let _ = live.send(Arc::new(Frame::Want(h))); },
        }
    }
    if room.behind.load(Relaxed) { let _ = room.store.rewrite(&room.talk.lock().unwrap()); } let end = room.end.lock().unwrap().take(); if let Some(e) = end { e.close(0u32.into(), b"bye"); let _ = timeout(Duration::from_millis(900), e.wait_idle()).await; } if let Some(w) = work { w.abort() }
    Ok(())
}

/// Finds the friend, talks until the connection ends, and starts looking again. For ever.
async fn keep_going(room: Arc<Room>, live: tokio::sync::broadcast::Sender<Arc<Frame>>, key: Me, setup: fn() -> Setup, code: Option<(Code, Side)>) {
    loop {
        let one = async { let link = Arc::new(Link::new(key.clone(), setup())?); *room.end.lock().unwrap() = Some(link.end.clone()); link.online().await?;
            let (l, r) = (link.clone(), room.clone()); let _eye = Drop_(tokio::spawn(async move { loop { sleep(Duration::from_secs(6)).await; r.say(News::Seen(l.seen_as().await.map(|a| a.ip().to_string()))); sleep(Duration::from_secs(60)).await } }));
            loop {
                let f = match room.me.lock().unwrap().buddy.clone() { Some(b) => b.friend(), None => { let (c, side) = code.clone().ok_or("nobody to look for")?; Friend { secrets: vec![c.secret()], side, who: None } } };
                let r = room.clone(); let (c, who) = link.meet(&f, move |s| r.say(News::Dot(s))).await?; let e = session(&room, &live, &key, c.clone(), who, code.as_ref()).await; c.close(0u32.into(), b""); *room.air.conn.lock().unwrap() = None; room.air.film.connect(None); room.alone(); if e.is_err() { sleep(Duration::from_millis(400)).await }
            }
            #[allow(unreachable_code)] Ok::<(), crate::Error>(()) };
        // should anything in there fail badly, only this part starts again
        if let Err(e) = one.await { let e = e.to_string(); if e != OFFLINE { eprintln!("alcove: {e}") } else { room.say(News::Dot(Step::Looking { seen_from_outside: false, steady: false })) } if code.is_none() && room.me.lock().unwrap().buddy.is_none() { return } } sleep(Duration::from_secs(5)).await
    }
}
struct Drop_(tokio::task::JoinHandle<()>);
impl Drop for Drop_ { fn drop(&mut self) { self.0.abort() } }

async fn session(room: &Arc<Room>, live: &tokio::sync::broadcast::Sender<Arc<Frame>>, key: &Me, c: Connection, who: [u8; 32], code: Option<&(Code, Side)>) -> Result<()> {
    // the lower key speaks first here too, so there is exactly one stream for the conversation
    let (mut s, mut r) = if key.public() < who { let mut x = c.open_bi().await?; x.0.write_all(b"T").await?; x } else { let mut x = timeout(Duration::from_secs(10), c.accept_bi()).await??; let mut t = [0]; x.1.read_exact(&mut t).await?; x };
    let mut heard = live.subscribe(); let mut fresh = room.fresh.subscribe(); let number = compare(&key.public(), &who);
    let mut shared = [0u8; 32]; c.export_keying_material(&mut shared, b"alcove 2026 our secret", b"").map_err(|_| "no shared secret")?;
    let known = room.me.lock().unwrap().buddy.as_ref().is_some_and(|b| b.who == who); let name = room.me.lock().unwrap().name.clone(); if !known { put(&mut s, &Frame::Pair { name: name.clone() }).await?; }
    let hello = |room: &Room| Frame::Hello { name: name.clone(), have: room.talk.lock().unwrap().theirs.len() as u64, secret: room.me.lock().unwrap().buddy.as_ref().map_or([0; 32], |b| tag(&b.secret)) };
    let mut greeted = known; if known { put(&mut s, &hello(room)).await?; }
    let (into, mut frames) = mpsc::channel::<Frame>(64); let _ear = Drop_(tokio::spawn(async move { while let Ok(f) = get(&mut r).await { if into.send(f).await.is_err() { return } } }));
    let (r2, c2) = (room.clone(), c.clone()); let _files = Drop_(tokio::spawn(async move { while let Ok(x) = c2.accept_uni().await { let r = r2.clone(); tokio::spawn(async move { let mut x = x; let mut h = [0; 32]; if x.read_exact(&mut h).await.is_err() { return } if Shot::is(&h) { r.air.film.take(h, x).await } else { let _ = take_file(&r, h, x).await; } }); } }));
    let level = speaks(&c); let new = level >= 2; room.say(News::CanStream(level >= 3)); if level >= 3 { room.air.film.connect(Some(c.clone())) } if new { *room.air.conn.lock().unwrap() = Some(c.clone()); } else { room.say(News::Old) }
    let (r3, c3) = (room.clone(), c.clone()); let _air = Drop_(tokio::spawn(async move { while let Ok(b) = c3.read_datagram().await { if let Some(f) = &*r3.air.ear.lock().unwrap() { f(&b) } } }));
    let mut tick = tokio::time::interval(Duration::from_secs(3)); let hello_by = tokio::time::Instant::now() + Duration::from_secs(12); let mut sent: Option<usize> = None;       // how far into my list the friend has come, once they told me
    let turns = Arc::new(tokio::sync::Semaphore::new(3));
    loop {
        // a few at a time, and listening in between: if both only talked, both would wait for ever
        let mut more = false; if let Some(n) = &mut sent { for _ in 0..16 { let op = room.talk.lock().unwrap().mine.get(*n).cloned(); more = op.is_some(); let Some(op) = op else { break }; *n += 1; put(&mut s, &Frame::Op { nr: *n as u64, op }).await?; } }
        tokio::select! {
            _ = std::future::ready(()), if more => {}
            f = frames.recv() => match f.ok_or("the friend left")? {
                Frame::Pair { name: n } => {
                    // both know each other's key now. From here on we meet at a place only this connection could give us
                    let fine = { let m = room.me.lock().unwrap(); match &m.buddy { Some(b) => b.who == who, None => code.is_some() } }; if !fine { return Err("not expected".into()) }
                    let n = tidy_name(&n); { let mut m = room.me.lock().unwrap(); let was = m.buddy.take(); let old = was.as_ref().map(|b| b.old.unwrap_or(b.secret)).or(code.map(|c| c.0.secret())); m.buddy = Some(Buddy { who, name: n.clone(), secret: shared, old, inviter: was.as_ref().map_or(code.is_some_and(|c| c.1 == Side::A), |b| b.inviter), compared: was.is_some_and(|b| b.compared) }); } room.save();
                    if known { put(&mut s, &Frame::Pair { name: name.clone() }).await?; } room.say(News::Friend { name: n, number: number.clone(), compared: room.me.lock().unwrap().buddy.as_ref().is_some_and(|b| b.compared) }); put(&mut s, &hello(room)).await?; greeted = true;
                }
                Frame::Hello { name: n, have, secret } => {
                    let n = tidy_name(&n); let mut changed = false; { let mut m = room.me.lock().unwrap(); if let Some(b) = &mut m.buddy { if b.name != n { b.name = n.clone(); changed = true } if tag(&b.secret) == secret && b.old.take().is_some() { changed = true } } } if changed { room.save() }
                    let compared = room.me.lock().unwrap().buddy.as_ref().is_some_and(|b| b.compared); room.say(News::Friend { name: n, number: number.clone(), compared }); remember(room, have)?; sent = Some(have as usize); room.say(News::Delivered(have)); let _ = room.store.keep_code(None); let call = room.call.lock().unwrap().clone(); if new && call != CallState::default() { put(&mut s, &Frame::Call(call)).await?; } let show = room.show.lock().unwrap().clone(); if level >= 3 && show.is_some() { put(&mut s, &Frame::Show(show)).await?; } if !greeted { put(&mut s, &hello(room)).await?; greeted = true }
                    let mut miss: Vec<Hash> = room.talk.lock().unwrap().msgs.iter().filter(|m| !m.mine).filter_map(|m| m.file.as_ref()).filter(|f| f.picture && f.size <= 25 << 20 && !room.store.has(&f.hash)).map(|f| f.hash).collect(); { let c = room.coming.lock().unwrap(); miss.extend(room.wanted.lock().unwrap().iter()); miss.sort_unstable(); miss.dedup(); miss.retain(|h| !c.contains(h)) } for h in miss { room.wanted.lock().unwrap().insert(h); put(&mut s, &Frame::Want(h)).await?; }
                }
                Frame::Op { nr, op } => { if room.me.lock().unwrap().buddy.is_none() { return Err("not a friend yet".into()) } let have = room.talk.lock().unwrap().theirs.len() as u64; if nr == have + 1 { let want = match &op { Op::Say { file: Some(f), .. } if f.picture && f.size <= 25 << 20 && !room.store.has(&f.hash) => Some(f.hash), _ => None }; room.add(false, op); put(&mut s, &Frame::Have(nr)).await?; if let Some(h) = want { room.wanted.lock().unwrap().insert(h); put(&mut s, &Frame::Want(h)).await?; } } else if nr > have + 1 { return Err("something is missing".into()) } }
                Frame::Call(c) => room.say(News::Call(CallState { music: c.music.map(|m| tidy_name(&m)), ..c })),
                Frame::Show(x) => room.say(News::Show(x.map(|x| Show { height: x.height.min(9999), fps: x.fps.min(999), ..x }))),
                Frame::Watch(h) => if h.is_none() || room.show.lock().unwrap().is_some() { room.say(News::Watch(h)) },
                Frame::Key => room.say(News::Key),
                Frame::Have(n) => room.say(News::Delivered(n)),
                Frame::Typing(y) => room.say(News::Typing(y)),
                Frame::Name(n) => { let n = tidy_name(&n); if let Some(b) = &mut room.me.lock().unwrap().buddy { b.name = n.clone() } room.save(); let compared = room.me.lock().unwrap().buddy.as_ref().is_some_and(|b| b.compared); room.say(News::Friend { name: n, number: number.clone(), compared }) }
                Frame::Want(h) => { let mine = room.talk.lock().unwrap().msgs.iter().any(|m| m.mine && m.file.as_ref().is_some_and(|f| f.hash == h)); if mine { let (c, r, turns) = (c.clone(), room.clone(), turns.clone()); tokio::spawn(async move { let Ok(_turn) = turns.acquire_owned().await else { return }; let b = tokio::task::spawn_blocking(move || r.store.file(&h)).await; if let Ok(Ok(b)) = b && let Ok(mut s) = c.open_uni().await { let _ = s.set_priority(i32::MIN); if s.write_all(&h).await.is_ok() && s.write_all(&b).await.is_ok() { let _ = s.finish(); let _ = s.stopped().await; } } }); } }
            },
            // a friend who never says hello is not really there: hang up and knock again
            _ = tokio::time::sleep_until(hello_by), if sent.is_none() => return Err("no hello".into()),
            _ = tick.tick() => room.say(News::Ping(c.rtt().as_millis() as u32)),
            f = heard.recv() => if let Ok(f) = f && greeted && level >= match *f { Frame::Call(_) => 2, Frame::Show(_) | Frame::Watch(_) | Frame::Key => 3, _ => 1 } { put(&mut s, &f).await?; },
            _ = room.air.film.lost.notified(), if level >= 3 => put(&mut s, &Frame::Key).await?,
            _ = fresh.changed() => {},
            e = c.closed() => return Err(e.into()),
        }
    }
}

/// The friend has heard more from me than I know of: my history was put back from a backup. The numbers go on where the friend
/// is, and what I have said since then is said again (what they already have is not shown twice).
fn remember(room: &Room, have: u64) -> Result<()> {
    let mut t = room.talk.lock().unwrap(); let len = t.mine.len(); let gap = (have as usize).saturating_sub(len); if gap == 0 { return Ok(()) } if gap > 200_000 { return Err("the friend has more than I ever said".into()) }
    let again: Vec<Op> = t.mine[room.start.min(len)..].to_vec(); for o in std::iter::repeat_n(Op::Delete { id: 0 }, gap).chain(again) { t.add(true, o); } let r = room.store.rewrite(&t); room.behind.store(r.is_err(), Relaxed); r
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
    use super::*; use crate::store::tests::dir; use std::sync::OnceLock;
    static NET: OnceLock<Vec<String>> = OnceLock::new(); fn setup() -> Setup { Setup { port: 0, bootstrap: NET.get().cloned(), ask_router: false } }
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
        let pal = |n| if let News::Friend { name, number, .. } = n { Some((name, number)) } else { None }; let ((na, xa), (nb, xb)) = tokio::join!(a.until("a friend", pal), b.until("a friend", pal)); assert_eq!((na.as_str(), nb.as_str()), ("Bo", "Anna")); assert_eq!(xa, xb);
        a.tell(Do::Say { room: 0, text: "hello".into(), answers: None }); let m = b.text("hello").await; assert!(!m.mine); a.until("delivered", |n| matches!(n, News::Delivered(1)).then_some(())).await; b.tell(Do::Say { room: 0, text: "hi!".into(), answers: Some(m.id) }); assert_eq!(a.text("hi!").await.answers, Some(m.id));
        b.tell(Do::Like(m.id, "👍".into())); a.until("a like", |n| matches!(n, News::Changed(Change::Liked(..), Some(m)) if m.likes == [("👍".to_string(), false, true)]).then_some(())).await; a.tell(Do::Edit(m.id, "hello there".into())); b.until("an edit", |n| matches!(n, News::Changed(Change::Edited(_), Some(m)) if m.text == "hello there").then_some(())).await;
        a.tell(Do::Typing(true)); b.until("typing", |n| matches!(n, News::Typing(true)).then_some(())).await;
        let pic: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7 >> 3) as u8).collect(); a.tell(Do::Send { room: 2, name: "p.png".into(), bytes: Arc::new(pic.clone()), picture: true }); let got = b.until("a picture", |n| if let News::File(_, b) = n { Some(b) } else { None }).await; assert_eq!(*got, pic);
        // one goes away; the other keeps writing; everything arrives when they are back, once, at a new address
        let d = b.d.clone(); drop(b); a.until("gone", |n| matches!(n, News::Away).then_some(())).await; for i in 0..5 { a.tell(Do::Say { room: 1, text: format!("later {i}"), answers: None }) } a.tell(Do::Delete(m.id)); sleep(Duration::from_millis(300)).await;
        let b = T::at(d); let old = b.until("ready", |n| if let News::Ready { friend, msgs, .. } = n { assert_eq!(friend.unwrap().0, "Anna"); Some(msgs) } else { None }).await; assert_eq!(old.len(), 3); for i in 0..5 { b.text(&format!("later {i}")).await; } b.until("taken back", |n| matches!(n, News::Changed(Change::Gone(i), _) if i == m.id).then_some(())).await;
        // both restart, and still find each other without a code
        let (da, db) = (a.d.clone(), b.d.clone()); drop(a); drop(b); sleep(Duration::from_millis(500)).await; let (a, b) = (T::at(da.clone()), T::at(db.clone())); let (x, y) = tokio::join!(a.until("a friend", pal), b.until("a friend", pal)); assert_eq!(x.1, y.1); b.tell(Do::Say { room: 0, text: "still here".into(), answers: None }); a.text("still here").await;
        // the lounge, and sound on the short way
        a.tell(Do::Call(CallState { inside: true, muted: false, music: Some("Song".into()) })); let c = b.until("a call", |n| if let News::Call(c) = n && c.inside { Some(c) } else { None }).await; assert_eq!(c.music.as_deref(), Some("Song")); let (tx, rx) = std::sync::mpsc::channel(); b.n.air.listen(Some(Box::new(move |x| { let _ = tx.send(x.to_vec()); }))); for i in 0..50u8 { a.n.air.send(vec![i; 300]); sleep(Duration::from_millis(5)).await } sleep(Duration::from_millis(200)).await; assert!(rx.try_iter().count() > 45);
        // a stream: only sent to somebody who watches, whole and in order
        a.tell(Do::Show(Some(Show { height: 1440, fps: 60, sound: true }))); b.until("a stream", |n| matches!(n, News::Show(Some(s)) if s.height == 1440).then_some(())).await; b.tell(Do::Watch(Some(1080))); a.until("somebody watches", |n| matches!(n, News::Watch(Some(1080))).then_some(())).await;
        let (tx, rx) = std::sync::mpsc::channel(); b.n.air.film.watch(Some(Box::new(move |x| { let _ = tx.send(x); }))); for i in 0..120u32 { let whole = i == 0; assert!(a.n.air.film.send(whole, i as u64, vec![i as u8; if whole { 900_000 } else { 40_000 }])); sleep(Duration::from_millis(8)).await } sleep(Duration::from_millis(400)).await;
        let got: Vec<_> = rx.try_iter().collect(); assert_eq!(got.len(), 120); for (i, g) in got.iter().enumerate() { assert_eq!((g.nr, g.at, g.data[0]), (i as u32, i as u64, i as u8)) } assert_eq!(a.n.air.film.lag().0, Duration::ZERO); b.tell(Do::Watch(None)); a.until("nobody watches", |n| matches!(n, News::Watch(None)).then_some(())).await;
        for d in [da, db] { let _ = std::fs::remove_dir_all(d); }
    }
    async fn two() -> (T, T) { net(); let (a, b) = (T::at(dir()), T::at(dir())); a.tell(Do::Name("Anna".into())); b.tell(Do::Name("Bo".into())); a.tell(Do::Invite); let code = a.until("a code", |n| if let News::Code(c) = n { Some(c) } else { None }).await; b.tell(Do::Join(Code::read(&code).unwrap())); let pal = |n| matches!(n, News::Friend { .. }).then_some(()); tokio::join!(a.until("a friend", pal), b.until("a friend", pal)); (a, b) }
    #[tokio::test(flavor = "multi_thread")] async fn a_removed_friend_hears_nothing_more() {
        let (a, b) = two().await; a.tell(Do::Say { room: 0, text: "x".into(), answers: None }); b.text("x").await; let (tx, rx) = std::sync::mpsc::channel(); b.n.air.listen(Some(Box::new(move |x| { let _ = tx.send(x.to_vec()); }))); a.tell(Do::Forget); sleep(Duration::from_millis(400)).await; let _ = rx.try_iter().count();
        for i in 0..50u8 { a.n.air.send(vec![i; 300]); sleep(Duration::from_millis(5)).await } sleep(Duration::from_millis(200)).await; assert_eq!(rx.try_iter().count(), 0, "the microphone still reached them"); timeout(Duration::from_secs(4), b.until("gone", |n| matches!(n, News::Away).then_some(()))).await.expect("they still see me as here");
    }
    #[tokio::test(flavor = "multi_thread")] async fn an_old_backup_still_works() {
        let (a, b) = two().await; for i in 0..3 { a.tell(Do::Say { room: 0, text: format!("early {i}"), answers: None }); b.text(&format!("early {i}")).await; } sleep(Duration::from_millis(200)).await; let keep = std::fs::read(a.d.join("talk")).unwrap(); for i in 0..3 { a.tell(Do::Say { room: 0, text: format!("late {i}"), answers: None }); b.text(&format!("late {i}")).await; }
        let d = a.d.clone(); drop(a); std::fs::write(d.join("talk"), keep).unwrap(); let a = T::at(d); a.tell(Do::Say { room: 0, text: "written before we met again".into(), answers: None }); b.text("written before we met again").await; b.tell(Do::Say { room: 0, text: "good".into(), answers: None }); a.text("good").await; a.tell(Do::Say { room: 0, text: "after".into(), answers: None }); b.text("after").await;
    }
    #[tokio::test(flavor = "multi_thread")] async fn started_before_the_internet_was_there() {
        static EARLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true); fn late() -> Setup { if EARLY.load(std::sync::atomic::Ordering::Relaxed) { Setup { bootstrap: Some(vec!["not.there.invalid:6881".into()]), ..setup() } } else { setup() } }
        let (a, b) = two().await; let d = a.d.clone(); drop(a); let a = T { n: Node::start(Options { dir: d.clone(), keyring: false, setup: late }), d }; sleep(Duration::from_secs(6)).await; EARLY.store(false, std::sync::atomic::Ordering::Relaxed); a.until("a friend", |n| matches!(n, News::Friend { .. }).then_some(())).await; b.tell(Do::Say { room: 0, text: "there you are".into(), answers: None }); a.text("there you are").await;
    }
    #[tokio::test(flavor = "multi_thread")] async fn a_file_that_was_cut_off_comes_later() {
        let (a, b) = two().await; let big: Vec<u8> = (0..60_000_000u32).map(|i| (i * 11 >> 4) as u8).collect(); a.tell(Do::Send { room: 0, name: "film.bin".into(), bytes: Arc::new(big.clone()), picture: false }); let h = b.until("the file's name", |n| if let News::Changed(_, Some(Msg { file: Some(f), .. })) = n { Some(f.hash) } else { None }).await; b.tell(Do::Want(h)); b.until("some of it", |n| matches!(n, News::Progress(_, p) if p < 0.9).then_some(())).await;
        let d = a.d.clone(); drop(a); b.until("gone", |n| matches!(n, News::Away).then_some(())).await; let _a = T::at(d); assert!(b.until("all of it", |n| if let News::File(_, x) = n { Some(x) } else { None }).await[..] == big[..]);
    }
    #[tokio::test(flavor = "multi_thread")] async fn a_disk_that_says_no_is_not_the_end() {
        let (a, b) = two().await; std::fs::remove_dir_all(a.d.join("files")).unwrap(); std::fs::write(a.d.join("files"), "in the way").unwrap(); a.tell(Do::Send { room: 0, name: "x".into(), bytes: Arc::new(vec![1; 50]), picture: false }); sleep(Duration::from_millis(300)).await; a.tell(Do::Say { room: 0, text: "still alive".into(), answers: None }); b.text("still alive").await;
    }
    #[tokio::test(flavor = "multi_thread")] async fn a_code_survives_a_restart() {
        let d = dir(); let a = T::at(d.clone()); a.tell(Do::Invite); let c = a.until("a code", |n| if let News::Code(c) = n { Some(c) } else { None }).await; drop(a); let a = T::at(d.clone()); assert_eq!(a.until("ready", |n| if let News::Ready { code, .. } = n { Some(code) } else { None }).await, Some((c, true))); a.tell(Do::Stop); sleep(Duration::from_millis(200)).await; drop(a);
        let a = T::at(d.clone()); assert_eq!(a.until("ready", |n| if let News::Ready { code, .. } = n { Some(code) } else { None }).await, None); drop(a); let _ = std::fs::remove_dir_all(d);
    }
}
