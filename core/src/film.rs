//! Moving pictures. Every picture goes on a stream of its own inside the encrypted connection, the oldest first. What gets lost
//! on the way is sent again, and a late picture never holds up the voices or the chat. When the line cannot keep up, what is
//! waiting is thrown away and a fresh whole picture is asked for: better a small jump than falling further and further behind.
use quinn::{Connection, RecvStream};
use std::{collections::BTreeMap, sync::{Arc, Mutex, OnceLock}, time::{Duration, Instant}};
use tokio::sync::{Notify, watch};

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
#[derive(Default)]
struct Out { nr: u32, waiting: BTreeMap<u32, Instant>, skip: bool }
/// Puts the pictures back in order.
#[derive(Default)]
struct In { next: Option<u32>, early: BTreeMap<u32, Shot>, gap: Option<Instant>, asked: Option<Instant> }
impl In {
    /// What can be shown now, and whether something is lost for good.
    fn put(&mut self, s: Shot, now: Instant) -> (Vec<Shot>, bool) {
        let mut out = vec![]; if self.next.is_some_and(|n| s.nr < n) { return (out, false) } self.early.insert(s.nr, s);
        // a whole picture further on makes everything before it unimportant, once the ones in between are late
        let late = self.gap.is_some_and(|t| now - t > Duration::from_millis(250)); if (self.next.is_none() || late) && let Some(k) = self.early.values().rev().find(|s| s.whole).map(|s| s.nr) { self.early.retain(|n, _| *n >= k); self.next = Some(k) }
        while let Some(n) = self.next && let Some(s) = self.early.remove(&n) { out.push(s); self.next = Some(n.wrapping_add(1)) }
        if self.early.is_empty() { self.gap = None } else if !out.is_empty() || self.gap.is_none() { self.gap = Some(now) } if self.early.len() > 400 { self.early.clear(); self.next = None }
        let lost = self.next.is_none() || self.gap.is_some_and(|t| now - t > Duration::from_millis(250)); let ask = lost && self.asked.is_none_or(|t| now - t > Duration::from_millis(500)); if ask { self.asked = Some(now) } (out, ask)
    }
}
#[derive(Clone)]
pub struct Film { conn: Arc<Mutex<Option<Connection>>>, rt: Arc<OnceLock<tokio::runtime::Handle>>, out: Arc<Mutex<Out>>, eye: Arc<Mutex<Option<(In, Eye)>>>, drop: watch::Sender<u64>, pub lost: Arc<Notify> }
impl Default for Film { fn default() -> Self { Film { conn: Default::default(), rt: Default::default(), out: Default::default(), eye: Default::default(), drop: watch::channel(0).0, lost: Default::default() } } }
impl Film {
    pub(crate) fn here(&self) { let _ = self.rt.set(tokio::runtime::Handle::current()); }
    pub(crate) fn connect(&self, c: Option<Connection>) { self.clear(); *self.conn.lock().unwrap() = c }
    /// Throws away everything that has not arrived yet.
    pub fn clear(&self) { let mut o = self.out.lock().unwrap(); o.waiting.clear(); o.skip = true; self.drop.send_modify(|n| *n += 1) }
    /// How long the oldest picture on its way has been waiting, and how long the way there and back is.
    pub fn lag(&self) -> (Duration, Duration) { (self.out.lock().unwrap().waiting.values().next().map_or(Duration::ZERO, |t| t.elapsed()), self.conn.lock().unwrap().as_ref().map_or(Duration::ZERO, |c| c.rtt())) }
    /// Sends a picture. False means: start over with a whole one, please.
    pub fn send(&self, whole: bool, at: u64, data: Vec<u8>) -> bool {
        let (Some(c), Some(rt)) = (self.conn.lock().unwrap().clone(), self.rt.get()) else { return true }; if data.len() > BIG { return false }
        if self.lag().0 > Duration::from_millis(900) { self.clear(); if !whole { return false } }
        let nr = { let mut o = self.out.lock().unwrap(); if o.skip && !whole { return false } o.skip = false; let n = o.nr; o.nr += 1; o.waiting.insert(n, Instant::now()); n }; let (out, mut gone) = (self.out.clone(), self.drop.subscribe());
        rt.spawn(async move {
            let go = async { let mut s = c.open_uni().await.ok()?; let _ = s.set_priority(-10 - (nr & 0x3fff_ffff) as i32); let done = async { s.write_all(&Shot::head(nr, whole, at)).await.ok()?; s.write_all(&data).await.ok()?; s.finish().ok()?; s.stopped().await.ok() }; tokio::select! { _ = done => {}, _ = gone.changed() => { let _ = s.reset(0u32.into()); } } Some(()) };
            let _ = go.await; out.lock().unwrap().waiting.remove(&nr);
        }); true
    }
    /// Pictures are only taken in while somebody is watching.
    pub fn watch(&self, f: Option<Eye>) { *self.eye.lock().unwrap() = f.map(|f| (In::default(), f)) }
    pub(crate) async fn take(&self, h: [u8; 32], mut r: RecvStream) {
        if self.eye.lock().unwrap().is_none() { let _ = r.stop(0u32.into()); return } let n = |a: usize| u32::from_le_bytes(h[a..a + 4].try_into().unwrap()); let Ok(data) = r.read_to_end(BIG).await else { return };
        let s = Shot { nr: n(8), whole: h[12] == 1, at: u64::from_le_bytes(h[16..24].try_into().unwrap()), data }; if let Some((i, f)) = &mut *self.eye.lock().unwrap() { let (v, lost) = i.put(s, Instant::now()); for s in v { f(s) } if lost { self.lost.notify_one() } }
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
    #[test] fn a_lost_picture_is_left_behind() {
        let (mut i, t) = (In::default(), Instant::now()); let ms = |n| t + Duration::from_millis(n); i.put(s(0, true), t); assert_eq!(i.put(s(2, false), ms(10)), (vec![], false)); assert_eq!(i.put(s(3, false), ms(300)), (vec![], true)); assert!(!i.put(s(4, false), ms(320)).1); assert_eq!(nrs(i.put(s(5, true), ms(400)).0), [5]); assert_eq!(nrs(i.put(s(6, false), ms(410)).0), [6]);
    }
}
