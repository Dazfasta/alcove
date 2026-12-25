//! Notes with "here I am now", left where only the two of you know to look.
//!
//! The place moves every day and the note is encrypted, so to everybody else it is random numbers that never come back.
use crate::{Result, keys::{Public, Secret, random}};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::Aead};
use mainline::{MutableItem, SigningKey, async_dht::AsyncDht};
use futures_lite::StreamExt;
use std::{net::{IpAddr, SocketAddr}, time::{Duration, SystemTime, UNIX_EPOCH}};
use tokio::{sync::mpsc, task::JoinSet};

const DAY: u64 = 86400;
/// Older notes than this are from somebody who has left.
const STALE: u64 = 3 * 3600;
pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side { A, B }
impl Side { pub fn other(self) -> Self { if self == Side::A { Side::B } else { Side::A } } }

#[derive(Clone, PartialEq, Debug)]
pub struct Note { pub who: Public, pub at: u64, pub addrs: Vec<SocketAddr>, /// My router gives me a new number for everybody I talk to.
    pub hard: bool }

fn derive(what: &str, secret: &Secret, side: Side, day: u64) -> [u8; 32] { let mut h = blake3::Hasher::new_derive_key(what); h.update(secret); h.update(&[side as u8]); h.update(&day.to_le_bytes()); *h.finalize().as_bytes() }
fn spot(s: &Secret, side: Side, day: u64) -> SigningKey { SigningKey::from_bytes(&derive("alcove 2026 where the note lies", s, side, day)) }
fn cipher(s: &Secret, side: Side, day: u64) -> XChaCha20Poly1305 { XChaCha20Poly1305::new(&derive("alcove 2026 what the note says", s, side, day).into()) }

impl Note {
    fn write(&self) -> Vec<u8> {
        let mut v = vec![1u8]; v.extend(self.who); v.extend(self.at.to_le_bytes()); let a = &self.addrs[..self.addrs.len().min(8)]; v.push(a.len() as u8);
        for x in a { match x.ip() { IpAddr::V4(i) => { v.push(4); v.extend(i.octets()) } IpAddr::V6(i) => { v.push(6); v.extend(i.octets()) } } v.extend(x.port().to_le_bytes()) } v.push(self.hard as u8);
        v.resize(v.len().max(230), 0); v       // always about as long, so the length says nothing
    }
    fn read(v: &[u8]) -> Option<Self> {
        let mut v = v; let mut take = |n: usize| { let (a, b) = v.split_at_checked(n)?; v = b; Some(a) };
        if take(1)? != [1] { return None } let who = take(32)?.try_into().ok()?; let at = u64::from_le_bytes(take(8)?.try_into().ok()?); let n = take(1)?[0]; if n > 8 { return None } let mut addrs = vec![];
        for _ in 0..n { let ip: IpAddr = match take(1)?[0] { 4 => <[u8; 4]>::try_from(take(4)?).ok()?.into(), 6 => <[u8; 16]>::try_from(take(16)?).ok()?.into(), _ => return None }; addrs.push(SocketAddr::new(ip, u16::from_le_bytes(take(2)?.try_into().ok()?))) }
        let hard = take(1).is_some_and(|b| b == [1]); Some(Note { who, at, addrs, hard })
    }
    pub fn seal(&self, s: &Secret, side: Side, day: u64) -> Vec<u8> { let n: [u8; 24] = random(); let mut v = n.to_vec(); v.extend(cipher(s, side, day).encrypt(&XNonce::from(n), self.write().as_slice()).expect("short enough")); v }
    pub fn open(b: &[u8], s: &Secret, side: Side, day: u64) -> Option<Self> { let (n, c) = b.split_at_checked(24)?; Note::read(&cipher(s, side, day).decrypt(&XNonce::from(<[u8; 24]>::try_from(n).ok()?), c).ok()?) }
}

/// Leaves a note. Around midnight also at tomorrow's or yesterday's place, for a friend whose clock is a little off.
pub async fn leave(dht: &AsyncDht, s: &Secret, side: Side, note: &Note) -> Result<usize> {
    let mut all = JoinSet::new(); for day in days(note.at) { let (item, dht) = (MutableItem::new(spot(s, side, day), &note.seal(s, side, day), note.at as i64, None), dht.clone()); all.spawn(async move { dht.put_mutable(item, None).await.map_err(|e| format!("{e:?}")) }); }
    let (mut stored, mut wrong) = (0, None); while let Some(r) = all.join_next().await { match r { Ok(Ok(_)) => stored += 1, Ok(Err(e)) => wrong = Some(e), Err(_) => {} } } match wrong { Some(e) if stored == 0 => Err(e.into()), _ => Ok(stored) }
}
/// Looks for the friend's newest note. The first answer starts a short wait for a newer one; the strangers who never answer are not waited for.
pub async fn look(dht: &AsyncDht, s: &Secret, side: Side) -> Option<Note> {
    let t = now(); let (to, mut from) = mpsc::unbounded_channel(); let mut all = JoinSet::new();
    for day in days(t) { let (mut answers, s, to) = (dht.get_mutable(&spot(s, side, day).verifying_key().to_bytes(), None, None), *s, to.clone()); all.spawn(async move { while let Some(i) = answers.next().await { if let Some(n) = Note::open(i.value(), &s, side, day) && n.at + STALE > t && n.at < t + 3600 { let _ = to.send(n); } } }); }
    drop(to); let mut best = from.recv().await?; let until = tokio::time::Instant::now() + Duration::from_millis(600); while let Ok(Some(n)) = tokio::time::timeout_at(until, from.recv()).await { if best.at < n.at { best = n } } Some(best)
}
fn days(t: u64) -> Vec<u64> { let (d, r) = (t / DAY, t % DAY); if r < 5400 { vec![d, d - 1] } else if r > DAY - 5400 { vec![d, d + 1] } else { vec![d] } }

#[cfg(test)]
mod tests {
    use super::*;
    fn note() -> Note { Note { who: [7; 32], at: now(), addrs: vec!["1.2.3.4:5".parse().unwrap(), "[2001:db8::1]:65535".parse().unwrap()], hard: true } }
    #[test] fn only_the_right_secret_opens_a_note() {
        let (s, n) = (random(), note()); let b = n.seal(&s, Side::A, 9); assert_eq!(Note::open(&b, &s, Side::A, 9), Some(n));
        assert_eq!(Note::open(&b, &random(), Side::A, 9), None); assert_eq!(Note::open(&b, &s, Side::B, 9), None); assert_eq!(Note::open(&b, &s, Side::A, 10), None);
        for i in 0..b.len() { let mut c = b.clone(); c[i] ^= 1; assert_eq!(Note::open(&c, &s, Side::A, 9), None) } assert_eq!(Note::open(&b[..20], &s, Side::A, 9), None);
    }
    #[test] fn a_note_fits_and_never_shows_how_many_addresses() {
        let s = random(); let len = |k: usize| Note { addrs: vec!["[2001:db8::1]:9".parse().unwrap(); k], ..note() }.seal(&s, Side::A, 1).len(); assert_eq!(len(0), len(8)); assert!(len(8) < 1000);
    }
    #[test] fn rubbish_is_refused() { for n in 0..300 { let v: Vec<u8> = random::<300>()[..n].to_vec(); let _ = Note::read(&v); let mut w = vec![1; n]; w.truncate(n); let _ = Note::read(&w); } }
    #[test] fn midnight() { assert_eq!(days(DAY * 5 + 10), [5, 4]); assert_eq!(days(DAY * 6 - 10), [5, 6]); assert_eq!(days(DAY * 5 + 43200), [5]) }
}
