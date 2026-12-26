//! One socket for everything. Besides the connection itself it asks a few strangers in the BitTorrent network what our
//! address looks like from outside, because the router gives this very socket its own number there.
use crate::{Result, keys::random};
use mainline::async_dht::AsyncDht;
use quinn::{AsyncUdpSocket, Runtime, TokioRuntime, UdpPoller, udp::{RecvMeta, Transmit}};
use std::{collections::{HashMap, HashSet}, io::{self, IoSliceMut}, net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket}, pin::Pin, sync::{Arc, Mutex}, task::{Context, Poll, Waker}, time::Duration};
use tokio::sync::mpsc;

#[derive(Debug)]
pub struct Wire { inner: Arc<dyn AsyncUdpSocket>, raw: UdpSocket, asked: Mutex<HashSet<SocketAddr>>, heard: mpsc::UnboundedSender<SocketAddr>, ear: tokio::sync::Mutex<mpsc::UnboundedReceiver<SocketAddr>>, six: bool, marks: Mutex<Vec<Mark>>, knocked: mpsc::UnboundedSender<SocketAddr>, pub knocks: tokio::sync::Mutex<mpsc::UnboundedReceiver<SocketAddr>>, door: Mutex<Option<(SocketAddr, Arc<dyn AsyncUdpSocket>)>>, waker: Mutex<Option<Waker>> }
/// What only the two of you can write on a knock. It begins with a zero, which the encrypted connection never does.
pub type Mark = [u8; 17];
pub fn mark(secret: &crate::keys::Secret) -> Mark { let mut m = [0; 17]; m[1..].copy_from_slice(&blake3::derive_key("alcove 2026 it is me knocking", secret)[..16]); m }

/// One socket for both kinds of addresses. Linux gives that by itself, Windows has to be asked.
fn both(port: u16) -> io::Result<UdpSocket> { let s = socket2::Socket::new(socket2::Domain::IPV6, socket2::Type::DGRAM, Some(socket2::Protocol::UDP))?; s.set_only_v6(false)?; s.bind(&SocketAddr::new(std::net::Ipv6Addr::UNSPECIFIED.into(), port).into())?; Ok(s.into()) }
fn plain(a: SocketAddr) -> SocketAddr { SocketAddr::new(a.ip().to_canonical(), a.port()) }

impl Wire {
    pub fn open(port: u16) -> Result<Arc<Self>> {
        let raw = both(port).or_else(|_| UdpSocket::bind(("0.0.0.0", port)))?; raw.set_nonblocking(true)?; let six = raw.local_addr()?.is_ipv6();
        let (heard, ear) = mpsc::unbounded_channel(); let (knocked, knocks) = mpsc::unbounded_channel(); Ok(Arc::new(Wire { inner: TokioRuntime.wrap_udp_socket(raw.try_clone()?)?, raw, asked: Default::default(), heard, ear: ear.into(), six, marks: Default::default(), knocked, knocks: knocks.into(), door: Default::default(), waker: Default::default() }))
    }
    pub fn port(&self) -> u16 { self.raw.local_addr().map_or(0, |a| a.port()) }
    /// Before looking for somebody: whose knocks count, and no door left open from last time.
    pub fn expect(&self, m: Vec<Mark>) { *self.marks.lock().unwrap() = m; *self.door.lock().unwrap() = None }
    fn as_ours(&self, to: SocketAddr) -> SocketAddr { match (self.six, to.ip()) { (true, IpAddr::V4(i)) => SocketAddr::new(i.to_ipv6_mapped().into(), to.port()), _ => to } }
    /// My router is a hard one, the friend's is not: open many doors towards the friend, who knocks on numbers at random.
    /// Where the two meet, that door becomes the way to them. 256 doors and 2500 knocks miss about once in twenty thousand.
    pub async fn many_doors(self: Arc<Self>, to: Vec<SocketAddr>, m: Vec<Mark>) {
        let (hit, mut hits) = mpsc::channel::<(Arc<tokio::net::UdpSocket>, SocketAddr)>(4); let mut doors = vec![]; let mut ears = tokio::task::JoinSet::new();
        for _ in 0..256 { let Ok(s) = (if self.six { both(0) } else { UdpSocket::bind("0.0.0.0:0") }) else { break }; if s.set_nonblocking(true).is_err() { break } let Ok(s) = tokio::net::UdpSocket::from_std(s) else { break }; let s = Arc::new(s); doors.push(s.clone()); let (hit, m) = (hit.clone(), m.clone()); ears.spawn(async move { let mut b = [0; 64]; loop { let (n, from) = match s.recv_from(&mut b).await { Ok(x) => x, Err(e) if e.kind() == io::ErrorKind::ConnectionReset => continue, Err(_) => return }; if m.iter().any(|m| b[..n] == *m) { let _ = hit.send((s.clone(), from)).await; return } } }); }
        let knock = async { for _ in 0..12 { for s in &doors { for a in &to { for m in &m { let _ = s.try_send_to(m, self.as_ours(*a)); } } tokio::time::sleep(Duration::from_micros(700)).await } tokio::time::sleep(Duration::from_millis(1500)).await } };
        tokio::select! { _ = knock => {}, Some((s, from)) = hits.recv() => {
            drop(ears); for _ in 0..3 { for m in &m { let _ = s.send_to(m, from).await; } } let Some(copy) = again(&s) else { return }; let Ok(q) = TokioRuntime.wrap_udp_socket(copy) else { return }; *self.door.lock().unwrap() = Some((from, q)); if let Some(w) = self.waker.lock().unwrap().take() { w.wake() }
        } }
    }
    /// The other half: the friend's router is the hard one.
    pub async fn knock_around(self: Arc<Self>, at: Vec<IpAddr>, m: Vec<Mark>) {
        let mut tried = HashSet::new(); for ip in at { for _ in 0..50 { for _ in 0..50 { let p = 1024 + u16::from_le_bytes(random()) % (u16::MAX - 1024); if tried.insert((ip, p)) { for m in &m { self.poke(SocketAddr::new(ip, p), m) } } } tokio::time::sleep(Duration::from_millis(80)).await } }
    }
    /// A bare packet. To a friend's router it is nothing; to our own it means "answers from there are welcome".
    pub fn poke(&self, to: SocketAddr, b: &[u8]) { let to = match (self.six, to.ip()) { (true, IpAddr::V4(i)) => SocketAddr::new(i.to_ipv6_mapped().into(), to.port()), _ => to }; let _ = self.raw.send_to(b, to); }

    /// What do others see when we send something? `None` when nobody answers. The bool: does the router use one number for
    /// everybody (good), or a new one for each (a hard router)?
    pub async fn outside(&self, dht: &AsyncDht) -> Option<(SocketAddr, bool)> {
        let mut ear = self.ear.lock().await; while ear.try_recv().is_ok() {}
        let near: Vec<SocketAddr> = dht.to_bootstrap().await.iter().filter_map(|s| s.parse().ok()).filter(|a: &SocketAddr| a.is_ipv4()).collect(); if near.is_empty() { return None }
        let start = u32::from_le_bytes(random()) as usize; let some: Vec<_> = (0..near.len().min(12)).map(|i| near[(start + i * 7) % near.len()]).collect(); *self.asked.lock().unwrap() = some.iter().copied().collect();
        let mut q = b"d1:ad2:id20:".to_vec(); q.extend(random::<20>()); q.extend(b"e1:q4:ping1:t4:alco1:y1:qe"); for a in &some { self.poke(*a, &q) }
        let mut votes: HashMap<SocketAddr, u32> = HashMap::new(); let until = tokio::time::Instant::now() + Duration::from_millis(1500);
        while let Ok(Some(a)) = tokio::time::timeout_at(until, ear.recv()).await { *votes.entry(a).or_default() += 1; if votes.len() == 1 && votes.values().sum::<u32>() >= 4 { break } }
        self.asked.lock().unwrap().clear(); let steady = votes.len() == 1 || votes.values().max() > Some(&(votes.values().sum::<u32>() / 2)); votes.into_iter().max_by_key(|v| v.1).map(|v| (v.0, steady))
    }
    /// Our addresses at home, for a friend in the same house, and real IPv6 ones that work from anywhere.
    pub fn inside(&self) -> Vec<SocketAddr> {
        ["8.8.8.8:9", "[2001:4860:4860::8888]:9"].iter().filter_map(|far| { let s = UdpSocket::bind(if far.starts_with('[') { "[::]:0" } else { "0.0.0.0:0" }).ok()?; s.connect(far).ok()?; let ip = s.local_addr().ok()?.ip(); (!ip.is_loopback() && !ip.is_unspecified()).then(|| SocketAddr::new(ip, self.port())) }).collect()      // "connect" only asks our own computer which way it would go; nothing is sent
    }
}

/// The addresses this computer would use to get out, one for each kind. Only asks the system; nothing is sent.
pub(crate) fn routes() -> Vec<std::net::IpAddr> { ["8.8.8.8:9", "[2001:4860:4860::8888]:9"].iter().filter_map(|far| { let s = UdpSocket::bind(if far.starts_with('[') { "[::]:0" } else { "0.0.0.0:0" }).ok()?; s.connect(far).ok()?; let ip = s.local_addr().ok()?.ip(); (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip) }).collect() }
#[cfg(windows)] fn again(s: &tokio::net::UdpSocket) -> Option<UdpSocket> { use std::os::windows::io::AsSocket; s.as_socket().try_clone_to_owned().ok().map(UdpSocket::from) }
#[cfg(unix)] fn again(s: &tokio::net::UdpSocket) -> Option<UdpSocket> { use std::os::fd::AsFd; s.as_fd().try_clone_to_owned().ok().map(UdpSocket::from) }
/// Knocks that come close together are handed over as one by Linux, `one` bytes each.
fn knock(marks: &[Mark], b: &[u8], one: usize) -> bool { one.min(b.len()) == 17 && b[0] == 0 && b.chunks(17).any(|k| marks.iter().any(|m| k == m)) }
/// `2:ip6:` and six bytes: "this is how I see you".
fn how_they_see_us(b: &[u8]) -> Option<SocketAddr> { let i = b.windows(6).position(|w| w == b"2:ip6:")? + 6; let v: [u8; 6] = b.get(i..i + 6)?.try_into().ok()?; let ip = Ipv4Addr::new(v[0], v[1], v[2], v[3]); let p = u16::from_be_bytes([v[4], v[5]]); (p != 0 && !ip.is_unspecified()).then(|| SocketAddr::new(ip.into(), p)) }

impl AsyncUdpSocket for Wire {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> { self.inner.clone().create_io_poller() }
    fn try_send(&self, t: &Transmit) -> io::Result<()> { if let Some((a, s)) = &*self.door.lock().unwrap() && plain(*a) == plain(t.destination) { let _ = s.try_send(t); return Ok(()) } self.inner.try_send(t) }
    fn poll_recv(&self, cx: &mut Context, bufs: &mut [IoSliceMut<'_>], meta: &mut [RecvMeta]) -> Poll<io::Result<usize>> {
        *self.waker.lock().unwrap() = Some(cx.waker().clone()); let mut r = self.inner.poll_recv(cx, bufs, meta); if r.is_pending() && let Some((_, s)) = &*self.door.lock().unwrap() { r = s.poll_recv(cx, bufs, meta) }
        if let Poll::Ready(Ok(n)) = &r {
            { let marks = self.marks.lock().unwrap(); for (b, m) in bufs.iter().zip(meta.iter_mut()).take(*n) { if knock(&marks, &b[..m.len], m.stride) { let _ = self.knocked.send(plain(m.addr)); m.len = 0 } } }
            let asked = self.asked.lock().unwrap();
            if !asked.is_empty() { for (b, m) in bufs.iter().zip(meta.iter_mut()).take(*n) { if b[..m.len].starts_with(b"d") && asked.contains(&plain(m.addr)) { if let Some(a) = how_they_see_us(&b[..m.len]) { let _ = self.heard.send(a); } m.len = 0; } } }
        }
        r
    }
    fn local_addr(&self) -> io::Result<SocketAddr> { self.inner.local_addr() }
    fn max_transmit_segments(&self) -> usize { self.inner.max_transmit_segments() }
    fn max_receive_segments(&self) -> usize { self.inner.max_receive_segments() }
    fn may_fragment(&self) -> bool { self.inner.may_fragment() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn hears_knocks_that_come_together() {
        let (a, b) = (mark(&[1; 32]), mark(&[2; 32])); let three = [a, a, a].concat(); assert!(knock(&[b, a], &a, 17)); assert!(knock(&[a], &three, 17)); assert!(!knock(&[b], &three, 17)); assert!(!knock(&[a], &three, 51)); assert!(!knock(&[a], &[], 17)); assert!(!knock(&[a], &a[..9], 17));
    }
    /// The same through a real socket: three small packets in one go, the way a network card hands them over.
    #[cfg(target_os = "linux")] #[tokio::test] async fn hears_knocks_through_the_socket() {
        let w = Wire::open(0).unwrap(); let m = mark(&[7; 32]); w.expect(vec![m]); let from = UdpSocket::bind("127.0.0.1:0").unwrap(); let to = SocketAddr::from(([127, 0, 0, 1], w.port())); let s = quinn::udp::UdpSocketState::new((&from).into()).unwrap(); let all = [m, m, m].concat();
        s.send((&from).into(), &Transmit { destination: to, ecn: None, contents: &all, segment_size: Some(17), src_ip: None }).unwrap();
        let w2 = w.clone(); let ear = tokio::spawn(async move { std::future::poll_fn(|cx| { let mut b = vec![0u8; 4096]; let mut v = [IoSliceMut::new(&mut b)]; let mut meta = [RecvMeta::default()]; let _ = w2.poll_recv(cx, &mut v, &mut meta); Poll::<()>::Pending }).await });
        let who = tokio::time::timeout(Duration::from_secs(3), async { w.knocks.lock().await.recv().await }).await; ear.abort(); assert_eq!(who.expect("heard"), Some(from.local_addr().unwrap()));
    }
    #[test] fn reads_our_address_from_an_answer() {
        let mut b = b"d2:ip6:".to_vec(); b.extend([198, 51, 100, 7, 0x1f, 0x90]); b.extend(b"1:rd2:id20:aaaaaaaaaaaaaaaaaaaae1:t2:al1:y1:re"); assert_eq!(how_they_see_us(&b), Some("198.51.100.7:8080".parse().unwrap()));
        assert_eq!(how_they_see_us(b"d1:rd2:id20:aaaaaaaaaaaaaaaaaaaae1:y1:re"), None); assert_eq!(how_they_see_us(b"d2:ip6:abc"), None); assert_eq!(how_they_see_us(b""), None);
    }
}
