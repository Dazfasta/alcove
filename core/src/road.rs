//! How much may be on its way at once. The usual answer is made for files: it halves at every packet that gets lost, and never
//! dares much more than what was sent just before, so a picture stands and waits at home although the road is free. This one
//! looks for what a queue really is: packets that take longer than they have to. While they do not, nothing is held back, and
//! a packet that the wifi dropped changes nothing. When they do, no more is sent than what comes through, so the queue goes away.
use quinn_proto::{RttEstimator, congestion::{Controller, ControllerFactory}};
use std::{any::Any, collections::VecDeque, sync::Arc, time::{Duration, Instant}};

const MOMENT: Duration = Duration::from_millis(25);      // what happened is kept in small pieces of time
const LATELY: Duration = Duration::from_millis(300); const SHORT: Duration = Duration::from_millis(100); const LONG: Duration = Duration::from_secs(8);
/// What the road is like right now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Road { /// The shortest trip there and back, these last seconds.
    pub trip: Duration, /// How much longer it takes now: time spent standing in line somewhere.
    pub queue: Duration, /// Bits a second that came through lately.
    pub through: u32, /// The part of the packets that got lost lately, 0 to 1.
    pub lost: f32, /// Bytes that have left and not been answered for.
    pub flying: u64 }
impl Road { /// Longer than this in line is a real queue, not just the wifi taking a breath.
    pub fn patience(&self) -> Duration { (self.trip / 5).max(Duration::from_millis(20)) } }

#[derive(Debug, Clone, Copy)]
struct Moment { at: Instant, came: u64, lost: u64, trips: u32, trip: Duration }
#[derive(Debug, Clone)]
pub struct Steady { mtu: u64, window: u64, flying: u64, now: VecDeque<Moment>, /// The shortest trip of every second.
    short: VecDeque<(Instant, Duration)>, batch: (u64, Option<Duration>), /// The most that was on its way, this second and the one before.
    most: [u64; 2], turned: Instant, cut: Option<Instant> }
impl Steady {
    pub fn new(now: Instant, mtu: u16) -> Self { let mtu = mtu as u64; Steady { mtu, window: 32 * mtu, flying: 0, now: VecDeque::new(), short: VecDeque::new(), batch: (0, None), most: [0; 2], turned: now, cut: None } }
    fn moment(&mut self, now: Instant) -> &mut Moment {
        if self.now.back().is_none_or(|m| now.saturating_duration_since(m.at) >= MOMENT) { self.now.push_back(Moment { at: now, came: 0, lost: 0, trips: 0, trip: Duration::MAX }); while self.now.front().is_some_and(|m| now.saturating_duration_since(m.at) > LATELY + MOMENT) { self.now.pop_front(); } }
        self.now.back_mut().expect("just put there")
    }
    pub fn road(&self, now: Instant) -> Road {
        let trip = self.short.iter().map(|s| s.1).min().unwrap_or_default(); let near = |m: &&Moment, d: Duration| now.saturating_duration_since(m.at) <= d; let (mut n, mut late) = (0, Duration::MAX); for m in self.now.iter().rev() { if n >= 4 && !near(&m, SHORT.max(trip / 2)) { break } n += m.trips; late = late.min(m.trip) }
        let (came, lost) = self.now.iter().filter(|m| near(m, LATELY)).fold((0, 0), |a, m| (a.0 + m.came, a.1 + m.lost));
        // what came through in all this time, or if that is more, in the last part of it: a stream has only just begun, or was held back for a moment
        let through = [LATELY, LATELY / 2].map(|d| { let since = self.now.iter().find(|m| near(m, d)).map_or(d, |m| now.saturating_duration_since(m.at)).max(Duration::from_millis(100)); self.now.iter().filter(|m| near(m, d)).map(|m| m.came).sum::<u64>() as f64 * 8.0 / since.as_secs_f64() }); let through = through[0].max(through[1]) as u32;
        // one or two answers say nothing: the friend may have waited a moment before answering
        Road { trip, queue: if n >= 4 { late.saturating_sub(trip) } else { Duration::ZERO }, through, lost: if lost >= 8 * self.mtu { lost as f32 / (came + lost) as f32 } else { 0.0 }, flying: self.flying }
    }
    pub(crate) fn answered(&mut self, trip: Duration, bytes: u64) { self.batch.0 += bytes; self.batch.1 = Some(self.batch.1.map_or(trip, |b| b.min(trip))) }
    /// No more than what comes through, for as long as a trip takes when nobody is in the way.
    fn less(&mut self, now: Instant, r: &Road) {
        if self.cut.is_some_and(|t| now.saturating_duration_since(t) < r.trip + r.queue) { return } self.cut = Some(now); let fits = r.through as f64 / 8.0 * (r.trip.as_secs_f64() + 0.010); self.window = (fits as u64).min(self.window * 9 / 10).max(4 * self.mtu); self.most = [self.window / 4; 2]
    }
}
impl Controller for Steady {
    fn on_sent(&mut self, _: Instant, bytes: u64, _: u64) { self.flying += bytes; self.most[0] = self.most[0].max(self.flying) }
    fn on_ack(&mut self, now: Instant, sent: Instant, bytes: u64, _: bool, _: &RttEstimator) { self.answered(now.saturating_duration_since(sent), bytes) }
    fn on_end_acks(&mut self, now: Instant, in_flight: u64, _: bool, _: Option<u64>) {
        let (came, trip) = std::mem::take(&mut self.batch); self.flying = in_flight; if now.saturating_duration_since(self.turned) > Duration::from_secs(1) { self.most = [in_flight, self.most[0]]; self.turned = now }
        let m = self.moment(now); m.came += came; if let Some(t) = trip { m.trips += 1; m.trip = m.trip.min(t); if self.short.back().is_none_or(|s| now.saturating_duration_since(s.0) > Duration::from_secs(1)) { self.short.push_back((now, t)); while self.short.front().is_some_and(|s| now.saturating_duration_since(s.0) > LONG) { self.short.pop_front(); } } else if let Some(s) = self.short.back_mut() { s.1 = s.1.min(t) } }
        let r = self.road(now); if r.queue > r.patience() || r.lost > 0.1 { return self.less(now, &r) }
        // the road is free: room for several times what is sent now, so that a picture never waits. After a queue it opens slower
        let careful = self.cut.is_some_and(|t| now.saturating_duration_since(t) < Duration::from_secs(3)); let gain = if r.lost > 0.03 { 2 } else { 4 }; let top = (gain * self.most[0].max(self.most[1])).max(32 * self.mtu); if self.window < top { self.window = (self.window + if careful { came / 4 } else { came }).min(top) } else if self.window > 2 * top { self.window = 2 * top }
    }
    fn on_congestion_event(&mut self, now: Instant, _: Instant, dead: bool, lost: u64) {
        self.flying = self.flying.saturating_sub(lost); self.moment(now).lost += lost; if dead { self.window = 10 * self.mtu; self.short.clear(); self.now.clear(); self.most = [0; 2]; self.cut = Some(now) } else if lost == 0 { let r = self.road(now); self.less(now, &r) }     // a router on the way says that its line is getting long
    }
    fn on_mtu_update(&mut self, mtu: u16) { self.mtu = mtu as u64; self.window = self.window.max(4 * self.mtu) }
    fn window(&self) -> u64 { self.window }
    fn initial_window(&self) -> u64 { 32 * self.mtu }
    fn clone_box(&self) -> Box<dyn Controller> { Box::new(self.clone()) }
    fn into_any(self: Box<Self>) -> Box<dyn Any> { self }
}
/// One for every connection.
pub struct Free;
impl ControllerFactory for Free { fn build(self: Arc<Self>, now: Instant, mtu: u16) -> Box<dyn Controller> { Box::new(Steady::new(now, mtu)) } }
/// What the road to a friend is like.
pub fn to(c: &quinn::Connection) -> Road { c.congestion_state().into_any().downcast::<Steady>().map(|s| s.road(Instant::now())).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    /// A made-up line: this many bits a second, this long there and back, this part lost. Sends `size` bytes every `gap`,
    /// as soon as the window allows. Gives the longest a picture stood at home, the longest queue out there, and the window at the end.
    fn drive(bits: f64, trip: u64, loss: u32, size: u64, gap: u64, secs: u64) -> (Duration, Duration, Steady) {
        let t0 = Instant::now(); let ms = |n: f64| Duration::from_secs_f64(n / 1000.0); let mut s = Steady::new(t0, 1200); let mut home: VecDeque<(Instant, u64)> = VecDeque::new(); let mut out: VecDeque<(Instant, Instant, bool)> = VecDeque::new(); let (mut free, mut next, mut dice, mut stood, mut line) = (t0, t0, 7u32, Duration::ZERO, Duration::ZERO);
        for step in 0..secs * 4000 { let now = t0 + ms(step as f64 / 4.0); if now >= next { home.push_back((now, size)); next += ms(gap as f64) } let settled = step > 4000;
            let mut any = false; while out.front().is_some_and(|o| o.0 <= now) { let (_, sent, ok) = out.pop_front().unwrap(); if ok { s.answered(now - sent, 1200); any = true } else { s.on_congestion_event(now, sent, false, 1200) } } if any { let f = out.len() as u64 * 1200; s.on_end_acks(now, f, false, None) }
            while let Some(h) = home.front_mut() { if out.len() as u64 * 1200 + 1200 > s.window() { break } if settled { stood = stood.max(now - h.0) } dice = dice.wrapping_mul(1664525).wrapping_add(1013904223); let ok = (dice >> 16) % 1000 >= loss; free = free.max(now) + ms(1200.0 * 8000.0 / bits); if settled { line = line.max(free - now) } s.on_sent(now, 1200, 0); out.push_back((free + ms(trip as f64), now, ok)); if h.1 <= 1200 { home.pop_front(); } else { h.1 -= 1200 } }
            if home.len() > 4 { home.pop_front(); }
        } (stood, line, s)
    }
    #[test] fn a_free_road_holds_nothing_back() { let (stood, _, s) = drive(100e6, 16, 0, 30_000, 16, 6); assert!(stood < Duration::from_millis(2), "{stood:?}"); assert!(s.window() > 200_000, "{}", s.window()) }
    #[test] fn wifi_that_drops_a_packet_now_and_then() { let (stood, _, s) = drive(50e6, 30, 15, 30_000, 16, 8); assert!(stood < Duration::from_millis(4), "{stood:?} {}", s.window()) }
    #[test] fn too_much_for_the_line_does_not_pile_up_out_there() { let (_, line, s) = drive(8e6, 30, 0, 30_000, 16, 8); assert!(line < Duration::from_millis(110), "{line:?} {}", s.window()); let r = s.road(s.now.back().unwrap().at); assert!((6_500_000..9_000_000).contains(&r.through), "{r:?}") }
}
