//! Moving pictures. Every picture goes on a stream of its own inside the encrypted connection, the oldest first. What gets lost
//! on the way is sent again, and a late picture never holds up the voices or the chat. When the line cannot keep up, what is
//! waiting is thrown away and a fresh whole picture is asked for: better a small jump than falling further and further behind.
use crate::{keys::Public, road::{self, Road}};
use quinn::{Connection, RecvStream};
use std::{collections::{BTreeMap, HashMap}, sync::{Arc, Mutex, OnceLock}, time::{Duration, Instant}};
use tokio::sync::watch;

const MARK: [u8; 8] = *b"alcovepx"; const BIG: usize = 12 << 20;
/// One picture, packed. `whole` = it can be shown without the ones before it.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot { pub nr: u32, pub whole: bool, pub at: u64, pub data: Vec<u8> }
impl Shot {
    /// Files begin with their hash, pictures with this.
    pub fn is(h: &[u8; 32]) -> bool { h[..8] == MARK }
    fn head(nr: u32, whole: bool, at: u64) -> [u8; 32] { let mut h = [0; 32]; h[..8].copy_from_slice(&MARK); h[8..12].copy_from_slice(&nr.to_le_bytes()); h[12] = whole as u8; h[16..24].copy_from_slice(&at.to_le_bytes()); h }
}
type Eye = Box<dyn Fn(Shot) + Send + Sync>;
/// The way to one of those who watch. One with a slow line does not hold up the others.
struct Way { c: Connection, out: Arc<Mutex<Out>>, drop: watch::Sender<u64> }
#[derive(Default)]
struct Out { nr: u32, waiting: BTreeMap<u32, (Instant, usize, bool)>, skip: bool, /// How heavy a picture usually is.
    one: u64 }
impl Way {
    fn clear(&self) { let mut o = self.out.lock().unwrap(); o.waiting.clear(); o.skip = true; self.drop.send_modify(|n| *n += 1) }
    fn lag(&self) -> Duration { self.out.lock().unwrap().waiting.values().next().map_or(Duration::ZERO, |t| t.0.elapsed()) }
    fn line(&self) -> Line { let road = road::to(&self.c); let o = self.out.lock().unwrap(); Line { road, age: o.waiting.values().next().map_or(Duration::ZERO, |t| t.0.elapsed()), home: o.waiting.values().map(|t| t.1 as u64).sum::<u64>().saturating_sub(road.flying), one: if o.one == 0 { 1 << 40 } else { o.one }, heavy: o.waiting.values().next().is_some_and(|t| t.2) } }
}
/// How it goes for the pictures on their way to somebody.
#[derive(Debug, Clone, Copy, Default)]
pub struct Line { pub road: Road, /// How long the oldest of them has been on its way.
    pub age: Duration, /// Bytes that are ready, but could not leave yet.
    pub home: u64, pub(crate) one: u64, /// That oldest one is a whole picture, which may take its time.
    pub(crate) heavy: bool }
impl Line {
    /// The last ones have not even left. One more would only stand in line behind them: better a fresh one in a moment.
    pub(crate) fn full(&self) -> bool { self.home > self.one * 3 / 2 || self.road.queue > Duration::from_millis(60) || self.age > self.road.trip * 3 + Duration::from_millis(150) }
    /// They stand in line out there: more is sent than the line carries.
    fn crowded(&self) -> bool { self.road.queue > (self.road.trip / 4).max(Duration::from_millis(30)) }
    /// They do not get away from here, many get lost, or something is missing for long. That can pass by itself. A whole picture may take its time.
    fn held(&self) -> bool { let ms = Duration::from_millis; if self.road.lost > 0.1 { return true } if self.heavy { return self.age > self.road.trip * 3 + ms(400) } self.home > self.one * 2 && self.age > self.road.trip + ms(60) || self.age > self.road.trip * 3 + ms(150) }
}
/// Bits per second for a good picture.
pub fn rate(h: u32, fps: u32) -> u32 { ((h as f64 * h as f64 * 16.0 / 9.0 * fps as f64 * 0.11) as u32).clamp(2_000_000, 50_000_000) }
/// How far a single picture may go beyond its share, in bits: a twentieth of a second of the stream, so that a new scene is
/// not a blur, but never so much that it takes long to get there.
pub fn burst(bits: u32, fps: u32) -> u32 { ((bits / 20).min(768_000)).max(bits / fps.max(1) * 13 / 10) }
/// Sizes and rates to fall back to, best first. A smaller picture, and fewer of them, rather than one that stutters or smears.
fn ladder(full: u32, fps: u32) -> Vec<(u32, u32)> {
    let mut v = vec![(full, fps), (full, fps.min(60))]; v.extend([1080, 720].into_iter().filter(|h| *h < full).map(|h| (h, fps.min(60)))); v.push((full.min(720), fps.min(30))); v.extend([480, 360].into_iter().filter(|h| *h < full).map(|h| (h, fps.min(30)))); v.dedup(); v
}
/// Bits per second below which a picture of this size and rate is no longer worth sending.
fn need(s: (u32, u32)) -> u32 { (s.0 as f64 * s.0 as f64 * 16.0 / 9.0 * s.1 as f64 * 0.044) as u32 }
/// How far down the ladder a stream is. `resize` false: this packer cannot change the size, only go down to sixty a second.
#[derive(Default)]
pub struct Fit { at: usize, changed: Option<Instant> }
impl Fit {
    /// Goes on where another packer stopped: the first step this many bits are enough for.
    pub fn from(bits: u32, full: u32, fps: u32) -> Self { let v = ladder(full, fps); Fit { at: v.iter().position(|s| need(*s) <= bits).unwrap_or(v.len() - 1), changed: Some(Instant::now()) } }
    /// The picture has to get smaller, and that cannot be done here: another packer has to.
    pub fn stuck(&self, bits: u32, full: u32, fps: u32) -> bool { let v = Self::ladder(full, fps, false); self.at + 1 >= v.len() && bits < need(v[v.len() - 1]) && full > 360 && self.changed.is_none_or(|t| t.elapsed() > Duration::from_millis(1500)) }
    /// At its best again, for this long.
    pub fn best_for(&self) -> Duration { if self.at > 0 { return Duration::ZERO } self.changed.map_or(Duration::MAX, |t| t.elapsed()) }
    fn ladder(full: u32, fps: u32, resize: bool) -> Vec<(u32, u32)> { if resize { return ladder(full, fps) } let mut v = vec![(full, fps), (full, fps.min(60))]; v.dedup(); v }
    /// The size and rate to send, now that the line carries `bits` a second. Down only while pictures really pile up (`slow`):
    /// a stream starts carefully, and that says nothing about the line. Up only when it has been calm.
    pub fn now(&mut self, bits: u32, full: u32, fps: u32, resize: bool, slow: bool) -> (u32, u32) {
        let v = Self::ladder(full, fps, resize); self.at = self.at.min(v.len() - 1); let since = self.changed.map_or(Duration::MAX, |t| t.elapsed());
        if slow && bits < need(v[self.at]) && self.at + 1 < v.len() && since > Duration::from_millis(1500) { self.at += 1; self.changed = Some(Instant::now()) }
        else if self.at > 0 && bits as f64 > need(v[self.at - 1]) as f64 * 1.3 && since > Duration::from_secs(6) { self.at -= 1; self.changed = Some(Instant::now()) }
        v[self.at]
    }
    /// How high the bits may be pushed to see whether the line carries the next step up, given what `full` would take.
    pub fn top(&self, most: u32, here: u32, full: u32, fps: u32, resize: bool) -> u32 { if self.at == 0 { return most } let v = Self::ladder(full, fps, resize); here.max((need(v[(self.at - 1).min(v.len() - 1)]) as f64 * 1.5) as u32).min(most) }
}
/// What a stream should be right now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Plan { pub bits: u32, pub height: u32, pub fps: u32 }
/// Steers a stream. It looks at the line some twenty times a second: down at once to what really comes through when pictures
/// pile up, quickly up again to just below where it went wrong, and from there only carefully.
pub struct Helm { bits: u32, fit: Fit, /// Until the line said stop for the first time.
    eager: bool, /// Pictures do not get away since then.
    held: Option<Instant>, bad: Option<Instant>, cut: Instant, grew: Instant, wall: Option<(u32, Instant)> }
impl Helm {
    /// Begins carefully, and is at its best after a second if the line carries it.
    pub fn new(bits: u32) -> Self { let t = Instant::now(); Helm { bits: bits.min(8_000_000), fit: Fit::default(), eager: true, held: None, bad: None, cut: t, grew: t, wall: None } }
    /// Goes on where another packer stopped, on a line that carried only this much.
    pub fn from(bits: u32, full: u32, fps: u32) -> Self { let t = Instant::now(); Helm { bits, fit: Fit::from(bits, full, fps), eager: false, held: None, bad: Some(t), cut: t, grew: t, wall: Some((bits, t)) } }
    pub fn stuck(&self, full: u32, fps: u32) -> bool { self.slow(Instant::now()) && self.fit.stuck(self.bits, full, fps) }
    pub fn best_for(&self) -> Duration { self.fit.best_for() }
    pub fn bits(&self) -> u32 { self.bits }
    fn slow(&self, now: Instant) -> bool { self.bad.is_some_and(|t| now - t < Duration::from_secs(3)) }
    /// `most`: the bits of a good picture at full size and rate, `here`: at the size and rate it has now.
    pub fn look(&mut self, l: &Line, now: Instant, most: u32, here: u32, full: u32, fps: u32, resize: bool) -> Plan {
        let top = self.fit.top(most, here, full, fps, resize); let ms = Duration::from_millis;
        if l.crowded() || l.held() {
            let since = *self.held.get_or_insert(now); self.grew = now; if l.crowded() || now - since > l.road.trip * 2 + ms(if l.road.lost > 0.1 { 500 } else { 60 }) { self.bad = Some(now); if self.eager || now - self.cut > (l.road.trip + l.road.queue + ms(100)).max(ms(250)) {
                // what comes through while it piles up is what the line carries. Then wait and see what that did
                self.eager = false; self.cut = now; let (b, t) = (self.bits as f64, l.road.through as f64); if l.crowded() || t < b * 0.9 { self.wall = Some((t.min(b) as u32, now)) } self.bits = (t * 0.85).clamp(b * 0.4, b * 0.85) as u32
            } }
        } else { self.held = None; if self.bits < top && now - self.grew >= ms(200) && self.bad.is_none_or(|t| now - t > ms(1200)) {
            // up to just below where it went wrong, and stay there for a while. Then feel the way forward, and if nothing happens the line has got better
            let near = self.wall.filter(|(w, _)| (0.88..1.12).contains(&(self.bits as f64 / *w as f64))); self.bits = (self.bits as f64 * if self.eager { 1.3 } else if near.is_some_and(|(_, t)| now - t < Duration::from_secs(20)) { 1.0 } else if near.is_some() { 1.008 } else { 1.06 }) as u32; self.grew = now
        } }
        self.bits = self.bits.clamp(700_000.min(top), top); let (height, fps) = self.fit.now(self.bits, full, fps, resize, self.slow(now)); Plan { bits: self.bits, height, fps }
    }
}
/// For tests: a line that carries only this many kilobits a second. 0: as it is.
pub static THIN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
async fn thin(bytes: usize) { static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(()); let k = THIN.load(std::sync::atomic::Ordering::Relaxed); if k == 0 { return } let _turn = ONE.lock().await; tokio::time::sleep(Duration::from_secs_f64(bytes as f64 * 8.0 / (k as f64 * 1000.0))).await }
/// Whoever shows the pictures stood still for a moment, or cannot keep up: what waits is old by now. It goes on with a whole
/// new picture, for with one missing the rest would be a mess.
#[derive(Default)]
pub struct Behind { yes: bool, asked: Option<Instant>, times: Vec<Instant> }
impl Behind {
    /// Whether to show this one when so many wait already, and whether to ask for a whole one.
    pub fn take(&mut self, whole: bool, waiting: usize) -> (bool, bool) {
        if whole { self.yes = false } else if waiting > 30 && !self.yes { self.yes = true; self.times.push(Instant::now()) } if !self.yes { return (true, false) }
        let ask = self.asked.is_none_or(|t| t.elapsed() > Duration::from_millis(500)); if ask { self.asked = Some(Instant::now()) } (false, ask)
    }
    /// Again and again within a short while: this computer cannot show pictures as big as these. Says so once.
    pub fn too_much(&mut self) -> bool { self.times.retain(|t| t.elapsed() < Duration::from_secs(20)); let y = self.times.len() >= 3; if y { self.times.clear() } y }
}
/// Puts the pictures back in order.
#[derive(Default)]
struct In { next: Option<u32>, early: BTreeMap<u32, Shot>, gap: Option<Instant>, asked: Option<Instant>, /// There and back: what got lost is sent again, and that takes longer to a friend far away.
    trip: Duration }
impl In {
    /// What can be shown now, and whether something is lost for good.
    fn put(&mut self, s: Shot, now: Instant) -> (Vec<Shot>, bool) {
        let patience = (self.trip * 3).max(Duration::from_millis(250)); let mut out = vec![]; if self.next.is_some_and(|n| s.nr < n) { return (out, false) } self.early.insert(s.nr, s);
        // a whole picture further on makes everything before it unimportant, once the ones in between are late
        let late = self.gap.is_some_and(|t| now - t > patience); if (self.next.is_none() || late) && let Some(k) = self.early.values().rev().find(|s| s.whole).map(|s| s.nr) { self.early.retain(|n, _| *n >= k); self.next = Some(k) }
        while let Some(n) = self.next && let Some(s) = self.early.remove(&n) { out.push(s); self.next = Some(n.wrapping_add(1)) }
        if self.early.is_empty() { self.gap = None } else if !out.is_empty() || self.gap.is_none() { self.gap = Some(now) } if self.early.len() > 400 { self.early.clear(); self.next = None }
        let lost = self.next.is_none() || self.gap.is_some_and(|t| now - t > patience); let ask = lost && self.asked.is_none_or(|t| now - t > Duration::from_millis(500)); if ask { self.asked = Some(now) } (out, ask)
    }
}
#[derive(Clone, Default)]
pub struct Film { ways: Arc<Mutex<HashMap<Public, Way>>>, rt: Arc<OnceLock<tokio::runtime::Handle>>, eye: Arc<Mutex<Option<(Public, In, Eye)>>>, asked: Arc<Mutex<Option<Instant>>>, pub(crate) again: Arc<watch::Sender<u64>> }
impl Film {
    pub(crate) fn here(&self) { let _ = self.rt.set(tokio::runtime::Handle::current()); }
    /// Somebody watches from now on, or not any more.
    pub(crate) fn way(&self, who: Public, c: Option<Connection>) { let mut w = self.ways.lock().unwrap(); match c { Some(c) => if w.get(&who).is_none_or(|x| x.c.stable_id() != c.stable_id()) { w.insert(who, Way { c, out: Arc::new(Mutex::new(Out { skip: true, ..Default::default() })), drop: watch::channel(0).0 }); } None => if let Some(x) = w.remove(&who) { x.clear() } } }
    pub(crate) fn watched_by(&self, w: &Public) -> bool { self.ways.lock().unwrap().contains_key(w) }
    pub fn watchers(&self) -> usize { self.ways.lock().unwrap().len() }
    /// Throws away everything that has not arrived yet.
    pub fn clear(&self) { self.ways.lock().unwrap().values().for_each(Way::clear) }
    /// The way to the slowest of those who watch.
    pub fn line(&self) -> Line { self.ways.lock().unwrap().values().map(Way::line).max_by_key(|l| l.age + l.road.queue).unwrap_or_default() }
    /// Whether a new picture could leave now, to one of them at least. Asked before it is made, so nothing has to be thrown away.
    pub fn room(&self) -> bool { let w = self.ways.lock().unwrap(); w.is_empty() || w.values().any(|w| !w.line().full()) }
    /// Sends a picture to everybody who watches. False means: start over with a whole one, please.
    pub fn send(&self, whole: bool, at: u64, data: Vec<u8>) -> bool {
        let Some(rt) = self.rt.get() else { return true }; if data.len() > BIG { return false } let ways = self.ways.lock().unwrap(); let (data, many, mut again) = (Arc::new(data), ways.len() > 1, false);
        for w in ways.values() {
            if w.lag() > Duration::from_millis(900) { w.clear() }
            let nr = { let mut o = w.out.lock().unwrap(); if o.skip && !whole { again = true; continue } o.skip = false; let n = o.nr; o.nr += 1; o.waiting.insert(n, (Instant::now(), data.len(), whole)); if !whole { o.one = if o.one == 0 { data.len() as u64 } else { (o.one * 15 + data.len() as u64) / 16 } } n }; let (c, out, mut gone, data) = (w.c.clone(), w.out.clone(), w.drop.subscribe(), data.clone());
            rt.spawn(async move {
                let go = async { let mut s = c.open_uni().await.ok()?; let _ = s.set_priority(-10 - (nr & 0x3fff_ffff) as i32); let done = async { thin(data.len()).await; s.write_all(&Shot::head(nr, whole, at)).await.ok()?; s.write_all(&data).await.ok()?; s.finish().ok()?; s.stopped().await.ok() }; tokio::select! { _ = done => {}, _ = gone.changed() => { let _ = s.reset(0u32.into()); } } Some(()) };
                let _ = go.await; out.lock().unwrap().waiting.remove(&nr);
            });
        }
        // whole pictures are heavy: one slow friend may not make every picture a whole one for the rest
        if again && many { let mut a = self.asked.lock().unwrap(); if a.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) { return true } *a = Some(Instant::now()) } !again
    }
    /// Asks the one I watch for a whole new picture. Their line hears it even if it is busy right now.
    pub fn again(&self) { self.again.send_modify(|n| *n += 1) }
    /// Pictures are only taken in from the one I watch.
    pub fn watch(&self, f: Option<(Public, Eye)>) { *self.eye.lock().unwrap() = f.map(|(w, f)| (w, In::default(), f)) }
    pub(crate) fn watching(&self) -> Option<Public> { self.eye.lock().unwrap().as_ref().map(|e| e.0) }
    pub(crate) async fn take(&self, who: Public, h: [u8; 32], mut r: RecvStream, trip: Duration) {
        if self.watching() != Some(who) { let _ = r.stop(0u32.into()); return } let n = |a: usize| u32::from_le_bytes(h[a..a + 4].try_into().unwrap()); let Ok(data) = r.read_to_end(BIG).await else { return };
        let s = Shot { nr: n(8), whole: h[12] == 1, at: u64::from_le_bytes(h[16..24].try_into().unwrap()), data }; if let Some((w, i, f)) = &mut *self.eye.lock().unwrap() && *w == who { i.trip = trip; let (v, lost) = i.put(s, Instant::now()); for s in v { f(s) } if lost { self.again() } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(nr: u32, whole: bool) -> Shot { Shot { nr, whole, at: 0, data: vec![] } }
    fn nrs(v: Vec<Shot>) -> Vec<u32> { v.iter().map(|s| s.nr).collect() }
    #[test] fn in_order_whatever_comes_first() {
        let (mut i, t) = (In::default(), Instant::now()); let (v, ask) = i.put(s(4, false), t); assert!(v.is_empty() && ask); assert_eq!(nrs(i.put(s(5, true), t).0), [5]); assert!(i.put(s(7, false), t).0.is_empty()); assert_eq!(nrs(i.put(s(6, false), t).0), [6, 7]); assert!(i.put(s(3, true), t).0.is_empty());
    }
    #[test] fn a_weak_line_gets_a_smaller_picture() {
        let v = ladder(1440, 100); assert_eq!(v, [(1440, 100), (1440, 60), (1080, 60), (720, 60), (720, 30), (480, 30), (360, 30)]); assert_eq!(ladder(360, 30), [(360, 30)]);
        let mut f = Fit::default(); assert_eq!(f.now(30_000_000, 1440, 60, true, false), (1440, 60)); assert_eq!(f.now(2_000_000, 1440, 60, true, false), (1440, 60), "a careful start"); let mut s = (0, 0); for _ in 0..20 { f.changed = None; s = f.now(1_000_000, 1440, 60, true, true) } assert_eq!(s, (480, 30)); f.changed = Some(Instant::now()); assert_eq!(f.now(30_000_000, 1440, 60, true, false), (480, 30), "not up at once");
        for _ in 0..20 { f.changed = None; s = f.now(30_000_000, 1440, 60, true, true) } assert_eq!(s, (1440, 60)); let mut p = Fit::default(); for _ in 0..9 { p.changed = None; s = p.now(3_000_000, 1080, 100, false, true) } assert_eq!(s, (1080, 60)); p.changed = None; assert!(p.stuck(3_000_000, 1080, 100) && !p.stuck(9_000_000, 1080, 100));
    }
    #[test] fn a_viewer_that_stood_still_goes_on_with_a_whole_one() {
        let mut b = Behind::default(); assert_eq!(b.take(false, 30), (true, false)); assert_eq!(b.take(false, 31), (false, true)); assert_eq!(b.take(false, 2), (false, false), "one was left out, so the next ones are of no use"); assert_eq!(b.take(true, 2), (true, false)); assert_eq!(b.take(false, 3), (true, false));
        assert!(!b.too_much()); for _ in 0..2 { b.take(false, 31); b.take(true, 0); } assert!(b.too_much() && !b.too_much());
    }
    #[test] fn a_lost_picture_is_left_behind() {
        let (mut i, t) = (In::default(), Instant::now()); let ms = |n| t + Duration::from_millis(n); i.put(s(0, true), t); assert_eq!(i.put(s(2, false), ms(10)), (vec![], false)); assert_eq!(i.put(s(3, false), ms(300)), (vec![], true)); assert!(!i.put(s(4, false), ms(320)).1); assert_eq!(nrs(i.put(s(5, true), ms(400)).0), [5]); assert_eq!(nrs(i.put(s(6, false), ms(410)).0), [6]);
    }
}
