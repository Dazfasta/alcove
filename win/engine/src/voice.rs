//! Voice and music as small Opus packets, exactly as the Linux window makes them: one byte that says what it is, an RTP head,
//! and the sound. The window gives and takes plain samples; everything in between happens here.
use crate::tell; use alcove_core::{keys::Public, node::Air}; use opus::{Application, Bitrate, Channels, Decoder, Encoder};
use serde_json::json; use std::{collections::{BTreeMap, HashMap}, sync::Mutex, time::Instant};

pub const KINDS: usize = 3;      // 0 voice, 1 music, 2 the sound of a stream. On the wire they are 1, 2 and 3
pub const FRAME: usize = 960;    // 20 ms at 48000
const BITS: [i32; KINDS] = [64_000, 160_000, 192_000]; const WAIT: [usize; KINDS] = [3, 8, 4]; const WHO: [&str; KINDS] = ["theirs", "music", "show"];
fn loud(p: &[f32]) -> f64 { let r = (p.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / p.len().max(1) as f64).sqrt(); ((20.0 * r.max(1e-10).log10() + 52.0) / 36.0).clamp(0.0, 1.0) }

struct Out { enc: Encoder, seq: u16, ts: u32, kind: usize, gathered: Vec<f32>, n: u32, last: Instant }
impl Out {
    fn new(kind: usize) -> Option<Self> { let two = kind > 0; let mut enc = Encoder::new(48_000, if two { Channels::Stereo } else { Channels::Mono }, if two { Application::Audio } else { Application::Voip }).ok()?; let _ = enc.set_bitrate(Bitrate::Bits(BITS[kind])); if !two { let _ = enc.set_inband_fec(true); let _ = enc.set_packet_loss_perc(8); } Some(Out { enc, seq: 1, ts: 48_000, kind, gathered: vec![], n: 0, last: Instant::now() }) }
    /// Another microphone in the middle of a call: the numbers go on, so that the others never stumble over it.
    fn after(mut self, old: Option<&Out>) -> Self { if let Some(o) = old { self.seq = o.seq; self.ts = o.ts.wrapping_add((o.last.elapsed().as_secs_f64() * 48_000.0) as u32) } self }
    fn put(&mut self, pcm: &[f32], air: &Air, quiet: bool) {
        self.last = Instant::now(); self.gathered.extend_from_slice(pcm); let size = FRAME * if self.kind > 0 { 2 } else { 1 };
        while self.gathered.len() >= size {
            let f: Vec<f32> = self.gathered.drain(..size).collect(); self.n += 1; if self.kind == 0 && self.n.is_multiple_of(4) { tell(json!({ "is": "level", "who": "mine", "v": loud(&f) }), &[]) }
            self.ts = self.ts.wrapping_add(FRAME as u32); if quiet { continue } let mut b = vec![0u8; 1500]; let Ok(n) = self.enc.encode_float(&f, &mut b[13..]) else { continue }; b.truncate(13 + n);
            self.seq = self.seq.wrapping_add(1); b[0] = self.kind as u8 + 1; b[1] = 0x80; b[2] = 96 + self.kind as u8; b[3..5].copy_from_slice(&self.seq.to_be_bytes()); b[5..9].copy_from_slice(&self.ts.to_be_bytes()); b[9..13].copy_from_slice(&(0xA1C0 + self.kind as u32).to_be_bytes()); air.send(b);
        }
    }
}
/// Puts late and lost packets right. It waits a little at first, and then plays one after the other.
struct In { dec: Decoder, held: BTreeMap<i64, Vec<u8>>, last: Option<i64>, next: Option<i64>, dry: usize, ready: Vec<f32>, who: u32, n: u32, wait: usize }
impl In {
    fn new(wait: usize) -> Option<Self> { Some(In { dec: Decoder::new(48_000, Channels::Stereo).ok()?, held: BTreeMap::new(), last: None, next: None, dry: 0, ready: vec![], who: 0, n: 0, wait }) }
    fn take(&mut self, p: &[u8]) {
        if p.len() < 13 || p[0] >> 6 != 2 { return } let head = 12 + 4 * (p[0] & 15) as usize; if p.len() <= head { return } let (seq, who) = (u16::from_be_bytes([p[2], p[3]]), u32::from_be_bytes([p[8], p[9], p[10], p[11]]));
        if who != self.who { self.who = who; self.held.clear(); self.last = None; self.next = None }
        // the numbers start over after 65535: the nearest one is meant
        let s = match self.last { None => seq as i64, Some(l) => l + (seq.wrapping_sub(l as u16) as i16) as i64 }; if self.last.is_some_and(|l| (s - l).abs() > 500) { self.held.clear(); self.next = None } self.last = Some(self.last.map_or(s, |l| if (s - l).abs() > 500 { s } else { l.max(s) }));
        if self.next.is_none_or(|n| s >= n) && self.held.len() < 200 { self.held.insert(s, p[head..].to_vec()); }
    }
    fn frame(&mut self) -> Option<Vec<f32>> {
        let mut o = vec![0f32; FRAME * 2]; if self.next.is_none() { if self.held.len() < self.wait { return None } self.next = self.held.keys().next().copied(); self.dry = 0 }
        if self.held.len() > self.wait + 8 { let k = *self.held.keys().next()?; self.held.remove(&k); self.next = self.held.keys().next().copied() }      // too far behind: catch up a little
        let n = self.next?; self.next = Some(n + 1); let r = if let Some(p) = self.held.remove(&n) { self.dry = 0; self.dec.decode_float(&p, &mut o, false) } else { self.dry += 1; if self.dry > 12 && self.held.is_empty() { self.next = None; return None } match self.held.get(&(n + 1)).cloned() { Some(p) => self.dec.decode_float(&p, &mut o, true), None => self.dec.decode_float(&[], &mut o, false) } };
        self.held = self.held.split_off(&(n + 1)); match r { Ok(k) => { o.truncate(k * 2); Some(o) } Err(_) => None }
    }
    fn pull(&mut self, to: &mut [f32], who: &Public, kind: usize) -> bool {
        while self.ready.len() < to.len() { match self.frame() { Some(f) => { self.n += 1; if self.n.is_multiple_of(4) { tell(json!({ "is": "level", "who": WHO[kind], "from": crate::hex(who), "v": loud(&f) }), &[]) } self.ready.extend(f) } None => break } }
        let n = self.ready.len().min(to.len()); to[..n].copy_from_slice(&self.ready[..n]); to[n..].fill(0.0); self.ready.drain(..n); n > 0
    }
}
/// How loud everything is, and each of the others. Kept between two calls.
struct Loud { all: [f32; KINDS], one: Option<HashMap<Public, f32>>, deaf: bool }
static LOUD: Mutex<Loud> = Mutex::new(Loud { all: [1.0, 0.7, 1.0], one: None, deaf: false });
/// Everybody has their own way in, made when their first sound arrives.
struct Voice { air: Air, ins: HashMap<(Public, usize), In>, outs: [Option<Out>; KINDS], muted: bool }
static VOICE: Mutex<Option<Voice>> = Mutex::new(None);
static HELD: Mutex<Vec<(Public, Vec<u8>)>> = Mutex::new(vec![]);

pub fn on(air: Air) -> bool {
    let mut v = VOICE.lock().unwrap(); let muted = v.as_ref().is_some_and(|v| v.muted); let mine = Out::new(0).map(|o| o.after(v.as_ref().and_then(|v| v.outs[0].as_ref()))); *v = Some(Voice { air: air.clone(), ins: HashMap::new(), outs: [mine, None, None], muted }); drop(v); HELD.lock().unwrap().clear();
    air.listen(Some(Box::new(|w, b| if (1..=KINDS as u8).contains(b.first().unwrap_or(&0)) && b.len() < 4000 { let mut h = HELD.lock().unwrap(); if h.len() < 4000 { h.push((*w, b.to_vec())) } }))); true
}
pub fn off() { if let Some(v) = VOICE.lock().unwrap().take() { v.air.listen(None) } }
fn with<R>(f: impl FnOnce(&mut Voice) -> R) -> Option<R> { VOICE.lock().unwrap().as_mut().map(f) }
pub fn mute(y: bool) { with(|v| v.muted = y); }
pub fn deafen(y: bool) { LOUD.lock().unwrap().deaf = y }
pub fn volume(which: &str, x: f32) { let i = match which { "voice" => 0, "music" => 1, "show" => 2, _ => return }; LOUD.lock().unwrap().all[i] = x.clamp(0.0, 2.0) }
/// How loud one of the others is, only for me.
pub fn one(who: Public, x: f32) { LOUD.lock().unwrap().one.get_or_insert_default().insert(who, x.clamp(0.0, 2.0)); }
/// Somebody stood up.
pub fn gone(who: &Public) { with(|v| v.ins.retain(|k, _| k.0 != *who)); }
/// Samples from the microphone (one channel) or from music and streams (two).
pub fn give(kind: usize, pcm: &[f32]) { if kind >= KINDS { return } with(|v| { let quiet = kind == 0 && (v.muted || !v.air.company()); /* nobody hears it: only my own ring follows the microphone */ if v.outs[kind].is_none() { v.outs[kind] = Out::new(kind) } let air = v.air.clone(); if let Some(o) = &mut v.outs[kind] { o.put(pcm, &air, quiet) } }); }
/// The next sound for the speakers, everything mixed, two channels.
pub fn next(to: &mut [f32]) {
    to.fill(0.0); let new = std::mem::take(&mut *HELD.lock().unwrap()); with(|v| {
        for (w, b) in new { let k = b[0] as usize - 1; if let std::collections::hash_map::Entry::Vacant(e) = v.ins.entry((w, k)) { let Some(i) = In::new(WAIT[k]) else { continue }; e.insert(i); } if let Some(i) = v.ins.get_mut(&(w, k)) { i.take(&b[1..]) } }
        let loud = LOUD.lock().unwrap(); let mut one = vec![0f32; to.len()]; for ((w, k), i) in &mut v.ins { if i.pull(&mut one, w, *k) && !loud.deaf { let x = loud.all[*k] * if *k == 0 { loud.one.as_ref().and_then(|o| o.get(w)).copied().unwrap_or(1.0) } else { 1.0 }; for (a, b) in to.iter_mut().zip(&one) { *a += b * x } } } for x in to { *x = x.clamp(-1.0, 1.0) }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rtp(seq: u16, d: &[u8]) -> Vec<u8> { let mut b = vec![0x80, 96]; b.extend(seq.to_be_bytes()); b.extend([0; 4]); b.extend([0, 0, 0, 7]); b.extend(d); b }
    fn sounds(n: usize) -> Vec<Vec<u8>> { let mut e = Encoder::new(48_000, Channels::Mono, Application::Voip).unwrap(); (0..n).map(|k| { let f: Vec<f32> = (0..FRAME).map(|i| ((k * FRAME + i) as f32 * 0.05).sin() * 0.4).collect(); let mut b = vec![0; 900]; let n = e.encode_float(&f, &mut b).unwrap(); b.truncate(n); b }).collect() }
    #[test] fn out_of_order_lost_and_past_the_last_number() {
        let s = sounds(60); let mut i = In::new(3).unwrap(); let first = 65_520u16; let mut o = vec![0f32; FRAME * 2]; let mut heard = 0; for k in 0..60usize { let j = if k % 10 == 4 { k + 1 } else if k % 10 == 5 { k - 1 } else { k }; if k % 13 != 7 { i.take(&rtp(first.wrapping_add(j as u16), &s[j])) } if i.pull(&mut o, &[0; 32], 0) && loud(&o) > 0.5 { heard += 1 } } assert!(heard >= 54, "{heard}"); assert!(i.held.len() < 8);
    }
    #[test] fn another_microphone_goes_on_with_the_same_numbers() { let mut a = Out::new(0).unwrap(); (a.seq, a.ts, a.last) = (700, 9000, Instant::now() - std::time::Duration::from_secs(1)); let b = Out::new(0).unwrap().after(Some(&a)); assert!(b.seq == 700 && (56_000..60_000).contains(&b.ts), "{} {}", b.seq, b.ts); assert_eq!(Out::new(0).unwrap().after(None).seq, 1) }
    #[test] fn it_stops_when_nothing_comes_and_starts_again() { let s = sounds(20); let mut i = In::new(3).unwrap(); let mut o = vec![0f32; FRAME * 2]; for k in 0..6 { i.take(&rtp(k, &s[k as usize])) } for _ in 0..40 { i.pull(&mut o, &[0; 32], 0); } assert!(i.next.is_none()); for k in 9000..9004u16 { i.take(&rtp(k, &s[(k - 9000) as usize])) } assert!(i.pull(&mut o, &[0; 32], 0)); i.take(&[1, 2, 3]); i.take(&rtp(9005, &[])) }
}
