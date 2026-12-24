//! One socket for everything. Besides the connection itself it asks a few strangers in the BitTorrent network what our
//! address looks like from outside, because the router gives this very socket its own number there.
use crate::{Result, keys::random};
use mainline::async_dht::AsyncDht;
use quinn::{AsyncUdpSocket, Runtime, TokioRuntime, UdpPoller, udp::{RecvMeta, Transmit}};
use std::{collections::{HashMap, HashSet}, io::{self, IoSliceMut}, net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket}, pin::Pin, sync::{Arc, Mutex}, task::{Context, Poll}, time::Duration};
use tokio::sync::mpsc;

#[derive(Debug)]
pub struct Wire { inner: Arc<dyn AsyncUdpSocket>, raw: UdpSocket, asked: Mutex<HashSet<SocketAddr>>, heard: mpsc::UnboundedSender<SocketAddr>, ear: tokio::sync::Mutex<mpsc::UnboundedReceiver<SocketAddr>>, six: bool }

fn plain(a: SocketAddr) -> SocketAddr { SocketAddr::new(a.ip().to_canonical(), a.port()) }

impl Wire {
    pub fn open(port: u16) -> Result<Arc<Self>> {
        let raw = UdpSocket::bind(("::", port)).or_else(|_| UdpSocket::bind(("0.0.0.0", port)))?; raw.set_nonblocking(true)?; let six = raw.local_addr()?.is_ipv6();
        let (heard, ear) = mpsc::unbounded_channel(); Ok(Arc::new(Wire { inner: TokioRuntime.wrap_udp_socket(raw.try_clone()?)?, raw, asked: Default::default(), heard, ear: ear.into(), six }))
    }
    pub fn port(&self) -> u16 { self.raw.local_addr().map_or(0, |a| a.port()) }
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

/// `2:ip6:` and six bytes: "this is how I see you".
fn how_they_see_us(b: &[u8]) -> Option<SocketAddr> { let i = b.windows(6).position(|w| w == b"2:ip6:")? + 6; let v: [u8; 6] = b.get(i..i + 6)?.try_into().ok()?; let ip = Ipv4Addr::new(v[0], v[1], v[2], v[3]); let p = u16::from_be_bytes([v[4], v[5]]); (p != 0 && !ip.is_unspecified()).then(|| SocketAddr::new(ip.into(), p)) }

impl AsyncUdpSocket for Wire {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> { self.inner.clone().create_io_poller() }
    fn try_send(&self, t: &Transmit) -> io::Result<()> { self.inner.try_send(t) }
    fn poll_recv(&self, cx: &mut Context, bufs: &mut [IoSliceMut<'_>], meta: &mut [RecvMeta]) -> Poll<io::Result<usize>> {
        let r = self.inner.poll_recv(cx, bufs, meta);
        if let Poll::Ready(Ok(n)) = &r {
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
    #[test] fn reads_our_address_from_an_answer() {
        let mut b = b"d2:ip6:".to_vec(); b.extend([198, 51, 100, 7, 0x1f, 0x90]); b.extend(b"1:rd2:id20:aaaaaaaaaaaaaaaaaaaae1:t2:al1:y1:re"); assert_eq!(how_they_see_us(&b), Some("198.51.100.7:8080".parse().unwrap()));
        assert_eq!(how_they_see_us(b"d1:rd2:id20:aaaaaaaaaaaaaaaaaaaae1:y1:re"), None); assert_eq!(how_they_see_us(b"d2:ip6:abc"), None); assert_eq!(how_they_see_us(b""), None);
    }
}
