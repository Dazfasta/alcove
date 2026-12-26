//! A made-up line for tuning the steering without two computers: packets, a queue with an end, answers, losses, and a stream on top.
use crate::{film::{Helm, Line, burst, rate}, road::{Road, Steady}};
use quinn_proto::congestion::Controller;
use std::{collections::{BTreeMap, VecDeque}, time::{Duration, Instant}};
const P: u64 = 1300;
#[derive(Clone, Copy)]
pub struct Net { /// Bits a second, and what they become after half the time.
    pub bits: f64, pub later: f64, /// Milliseconds there and back.
    pub trip: f64, pub shaky: f64, /// Packets lost by chance, in a thousand.
    pub loss: u32, /// Packets that fit in the queue.
    pub room: usize }
pub struct Told { pub mid: f64, pub p95: f64, pub p99: f64, pub shown: f64, pub mbit: f64, pub tall: u32, pub gap99: f64 }
struct Pic { made: Instant, left: u64, size: u64, unanswered: u64, missing: u64 }
/// A stream of `h` lines, `fps` a second, for `secs` seconds.
pub fn stream(n: Net, h: u32, fps: u32, secs: u64) -> Told {
    let t0 = Instant::now(); let ms = |x: f64| Duration::from_secs_f64(x.max(0.0) / 1000.0); let mut dice = 12345u64; let mut roll = move || { dice ^= dice << 13; dice ^= dice >> 7; dice ^= dice << 17; (dice >> 11) as f64 / (1u64 << 53) as f64 };
    let mut cc = Steady::new(t0, P as u16); let mut helm = Helm::new(rate(h, fps)); let mut plan = helm.look(&Line::default(), t0, rate(h, fps), rate(h, fps), h, fps, true);
    let mut pics: BTreeMap<u32, Pic> = BTreeMap::new(); let mut home: VecDeque<(u32, u64)> = VecDeque::new(); let mut flying: BTreeMap<u64, (u32, u64, Instant)> = BTreeMap::new(); let (mut nr, mut pn, mut one) = (0u32, 0u64, 0u64);
    let mut there: VecDeque<(Instant, u64, u32, u64)> = VecDeque::new(); let mut back: VecDeque<(Instant, Vec<u64>)> = VecDeque::new(); let mut unsaid: (Vec<u64>, Option<Instant>) = (vec![], None); let (mut free, mut next, mut look, mut tokens, mut filled) = (t0, t0, t0, 0f64, t0); let mut srtt = n.trip / 1000.0 + 0.002; for i in 0..40 { let at = t0 - ms(1000.0 - i as f64 * 20.0); cc.on_sent(at, 200, 0); cc.answered(ms(n.trip + 1.0), 200); cc.on_end_acks(at, 0, true, None) } let mut best = 0u64;
    let mut done: BTreeMap<u32, Instant> = BTreeMap::new(); let mut turn = 0u32; let mut seen: Vec<(Instant, f64)> = vec![]; let mut sent = 0u64; let mut heavy = true; let mut saved = 0f64;
    for step in 0..secs * 4000 {
        let now = t0 + ms(step as f64 / 4.0); let bits = if step * 2 > secs * 4000 { n.later } else { n.bits };
        while there.front().is_some_and(|x| x.0 <= now) { let (_, k, pic, size) = there.pop_front().unwrap(); unsaid.0.push(k); if unsaid.0.len() >= 2 { back.push_back((now + ms(n.trip / 2.0), std::mem::take(&mut unsaid.0))); unsaid.1 = None } else { unsaid.1 = Some(now + ms(25.0)) }
            if let Some(p) = pics.get_mut(&pic) { p.missing = p.missing.saturating_sub(size); if p.missing == 0 { done.entry(pic).or_insert(now); } } while done.contains_key(&turn) { let at = done.remove(&turn).unwrap().max(now); if let Some(p) = pics.get(&turn) { seen.push((at, (at - p.made).as_secs_f64() * 1000.0)) } turn += 1 } }
        if unsaid.1.is_some_and(|t| t <= now) { back.push_back((now + ms(n.trip / 2.0), std::mem::take(&mut unsaid.0))); unsaid.1 = None }
        while back.front().is_some_and(|x| x.0 <= now) { let (_, v) = back.pop_front().unwrap(); for k in v { if let Some((pic, size, at)) = flying.remove(&k) { best = best.max(k); let trip = now - at; srtt = srtt * 0.875 + trip.as_secs_f64() * 0.125; cc.answered(trip, size); if let Some(p) = pics.get_mut(&pic) { p.unanswered = p.unanswered.saturating_sub(size); if p.unanswered == 0 && pic < turn { pics.remove(&pic); } } } }
            let f: u64 = flying.values().map(|f| f.1).sum(); cc.on_end_acks(now, f, false, None); let late: Vec<u64> = flying.range(..best.saturating_sub(2)).map(|x| *x.0).collect(); let mut lost = 0; for k in late { let (pic, size, _) = flying.remove(&k).unwrap(); lost += size; home.push_front((pic, size)) } if lost > 0 { cc.on_congestion_event(now, now, false, lost) } }
        let flown: u64 = flying.values().map(|f| f.1).sum(); let line = Line { road: Road { flying: flown, ..cc.road(now) }, age: pics.values().find(|p| p.unanswered > 0).map_or(Duration::ZERO, |p| now - p.made), home: pics.values().map(|p| p.unanswered).sum::<u64>().saturating_sub(flown), one: if one == 0 { 1 << 40 } else { one }, heavy: pics.values().find(|p| p.unanswered > 0).is_some_and(|p| p.size > one * 3 / 2 && one > 0 && p.made == t0) };
        if now >= look { look += ms(50.0); let was = plan.bits; plan = helm.look(&line, now, rate(h, fps), rate(plan.height, plan.fps), h, fps, true); if plan.bits < was && std::env::var_os("CUTS").is_some() { println!("   {:6.2} s {:.1} -> {:.1} {line:?}", (now - t0).as_secs_f64(), was as f64 / 1e6, plan.bits as f64 / 1e6) } }
        if now >= next && !line.full() { next = (next + ms(1000.0 / plan.fps as f64)).max(now); // the packer: usually near its share, now and then a new scene, and never beyond what `burst` lets it save up
            let share = plan.bits as f64 / plan.fps as f64 / 8.0; let most = burst(plan.bits, plan.fps) as f64 / 8.0; saved = (saved + share).min(most); let want = if heavy { 9.0 } else { let r = roll(); if r < 0.02 { 5.0 } else if r < 0.12 { 2.0 } else { 0.7 + 0.4 * roll() } }; let size = ((share * want).min(saved.max(share * 0.3)) as u64).max(400); saved -= size as f64; heavy = false; one = if one == 0 { size } else { (one * 15 + size) / 16 }; pics.insert(nr, Pic { made: now, left: size, size, unanswered: size, missing: size }); home.push_back((nr, size)); nr += 1 }
        // quinn's own pacing
        let w = cc.window() as f64; let cap = (w * 0.002 / srtt).clamp(10.0 * P as f64, 256.0 * P as f64); tokens = (tokens + w * 1.25 * (now - filled).as_secs_f64() / srtt).min(cap); filled = now;
        while let Some((pic, left)) = home.front_mut() { let size = (*left).min(P); if flying.values().map(|f| f.1).sum::<u64>() + size > cc.window() || tokens < size as f64 { break } tokens -= size as f64; let pic = *pic; *left -= size; if *left == 0 { home.pop_front(); } if let Some(p) = pics.get_mut(&pic) { p.left = p.left.saturating_sub(size) } cc.on_sent(now, size, pn); flying.insert(pn, (pic, size, now)); sent += size; let waiting = if free > now { ((free - now).as_secs_f64() * bits / 8.0 / P as f64) as usize } else { 0 };
            if waiting < n.room && roll() * 1000.0 >= n.loss as f64 { free = free.max(now) + ms(size as f64 * 8000.0 / bits); let at = free + ms(n.trip / 2.0 + n.shaky * roll()); let at = there.back().map_or(at, |b| at.max(b.0)); there.push_back((at, pn, pic, size)) } pn += 1 }
        if flying.first_key_value().is_some_and(|f| now - f.1.2 > ms(srtt * 1000.0 * 3.0 + 60.0)) { let (_, (pic, size, _)) = flying.pop_first().unwrap(); home.push_front((pic, size)); cc.on_congestion_event(now, now, false, size) }
    }
    let _ = pics.values().map(|p| p.size + p.left).sum::<u64>(); let from = t0 + Duration::from_secs(1); let v: Vec<_> = seen.iter().filter(|s| s.0 > from).collect(); let mut l: Vec<f64> = v.iter().map(|s| s.1 - n.trip / 2.0).collect(); l.sort_by(f64::total_cmp); let mut g: Vec<f64> = v.windows(2).map(|w| (w[1].0 - w[0].0).as_secs_f64() * 1000.0).collect(); g.sort_by(f64::total_cmp); let q = |v: &[f64], k: f64| v.get((v.len() as f64 * k) as usize).copied().unwrap_or(9999.0);
    Told { mid: q(&l, 0.5), p95: q(&l, 0.95), p99: q(&l, 0.99), shown: v.len() as f64 / (secs - 1) as f64, mbit: sent as f64 * 8.0 / secs as f64 / 1e6, tall: plan.height, gap99: q(&g, 0.99) }
}
pub const LINES: [(&str, Net); 9] = [
    ("fibre 100", Net { bits: 100e6, later: 100e6, trip: 16.0, shaky: 0.5, loss: 0, room: 800 }), ("home 20", Net { bits: 20e6, later: 20e6, trip: 30.0, shaky: 0.5, loss: 0, room: 170 }), ("home 40", Net { bits: 40e6, later: 40e6, trip: 30.0, shaky: 1.0, loss: 0, room: 300 }), ("slow 8", Net { bits: 8e6, later: 8e6, trip: 30.0, shaky: 1.0, loss: 0, room: 100 }), ("very slow 3", Net { bits: 3e6, later: 3e6, trip: 40.0, shaky: 1.0, loss: 0, room: 80 }),
    ("wifi 50, 1 % lost", Net { bits: 50e6, later: 50e6, trip: 30.0, shaky: 6.0, loss: 10, room: 400 }), ("wifi 50, 3 % lost", Net { bits: 50e6, later: 50e6, trip: 30.0, shaky: 10.0, loss: 30, room: 400 }), ("far 50", Net { bits: 50e6, later: 50e6, trip: 140.0, shaky: 2.0, loss: 1, room: 800 }), ("drops 40 to 8", Net { bits: 40e6, later: 8e6, trip: 30.0, shaky: 1.0, loss: 0, room: 200 })];
#[test] fn table() { for (name, n) in LINES { let t = stream(n, 1440, 60, 20); println!("{name:20} middle {:5.0} ms  95% {:5.0}  99% {:5.0} | {:4.1} a second, gap 99% {:4.0} | {:5.1} Mbit/s, {}p", t.mid, t.p95, t.p99, t.shown, t.gap99, t.mbit, t.tall) } }
