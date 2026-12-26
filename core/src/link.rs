//! The encrypted connection, and how to get it through two routers without help from a server.
//!
//! Only TLS 1.3, only the hybrid X25519 + ML-KEM-768 key exchange (both would have to be broken), and only with the one
//! key we expect. New keys for every connection, and nothing is kept that could open an old one.
use crate::{Error, Result, keys::{Me, Public, Secret}, place::{self, Note, Side}, wire::{Wire, mark}};
use mainline::{Dht, async_dht::AsyncDht};
use quinn::{Connection, Endpoint, EndpointConfig, TokioRuntime, TransportConfig, VarInt, crypto::rustls::{QuicClientConfig, QuicServerConfig}};
use rustls::{CertificateError, DigitallySignedStruct, DistinguishedName, SignatureScheme, client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier}, crypto::{CryptoProvider, aws_lc_rs as lc, verify_tls13_signature_with_raw_key}, pki_types::{CertificateDer, PrivatePkcs8KeyDer, ServerName, SubjectPublicKeyInfoDer, UnixTime}, server::danger::{ClientCertVerified, ClientCertVerifier}, sign::CertifiedKey};
use std::{net::SocketAddr, sync::{Arc, Mutex, RwLock}, time::{Duration, Instant}};
use tokio::{sync::mpsc, task::JoinSet, time::{sleep, timeout}};

/// What we speak, best first. `alcove/1` only had the chat, `alcove/2` also voice, `alcove/3` streams, `alcove/4` more than two, `alcove/5` can ring, `alcove/6` says what game is played and shows a small picture of a stream, and `alcove/7` has a picture of who you are.
const TALK: [&[u8]; 7] = [b"alcove/7", b"alcove/6", b"alcove/5", b"alcove/4", b"alcove/3", b"alcove/2", b"alcove/1"];
/// How much the friend's Alcove knows: 1 the chat, 2 voice, 3 streams, 4 more than two.
pub fn speaks(c: &Connection) -> u8 { c.handshake_data().and_then(|d| d.downcast::<quinn::crypto::rustls::HandshakeData>().ok()).and_then(|d| d.protocol).and_then(|p| TALK.iter().position(|t| *t == p)).map_or(1, |i| 7 - i as u8) }
const HEAD: [u8; 12] = [0x30, 0x2a, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 3, 0x21, 0];      // what comes before an Ed25519 key

/// Whose keys we accept. Everybody else is turned away before a single word is said.
#[derive(Debug, Clone)]
struct Only { friends: Arc<RwLock<Vec<Public>>>, how: Arc<CryptoProvider> }
impl Only {
    fn look(&self, c: &CertificateDer) -> std::result::Result<(), rustls::Error> { if c.strip_prefix(&HEAD).is_some_and(|k| self.friends.read().unwrap().iter().any(|f| f == k)) { Ok(()) } else { Err(CertificateError::ApplicationVerificationFailure.into()) } }
    fn sig(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> std::result::Result<HandshakeSignatureValid, rustls::Error> { verify_tls13_signature_with_raw_key(m, &SubjectPublicKeyInfoDer::from(c.as_ref()), d, &self.how.signature_verification_algorithms) }
}
impl ServerCertVerifier for Only {
    fn verify_server_cert(&self, c: &CertificateDer, _: &[CertificateDer], _: &ServerName, _: &[u8], _: UnixTime) -> std::result::Result<ServerCertVerified, rustls::Error> { self.look(c).map(|_| ServerCertVerified::assertion()) }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> std::result::Result<HandshakeSignatureValid, rustls::Error> { Err(rustls::Error::General("TLS 1.3 only".into())) }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> std::result::Result<HandshakeSignatureValid, rustls::Error> { self.sig(m, c, d) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { vec![SignatureScheme::ED25519] }
    fn requires_raw_public_keys(&self) -> bool { true }
}
impl ClientCertVerifier for Only {
    fn root_hint_subjects(&self) -> &[DistinguishedName] { &[] }
    fn verify_client_cert(&self, c: &CertificateDer, _: &[CertificateDer], _: UnixTime) -> std::result::Result<ClientCertVerified, rustls::Error> { self.look(c).map(|_| ClientCertVerified::assertion()) }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> std::result::Result<HandshakeSignatureValid, rustls::Error> { Err(rustls::Error::General("TLS 1.3 only".into())) }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> std::result::Result<HandshakeSignatureValid, rustls::Error> { self.sig(m, c, d) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { vec![SignatureScheme::ED25519] }
    fn requires_raw_public_keys(&self) -> bool { true }
}

fn configs(me: &Me, friends: Arc<RwLock<Vec<Public>>>) -> Result<(quinn::ServerConfig, quinn::ClientConfig)> { configs_with(me, friends, vec![lc::kx_group::X25519MLKEM768]) }
fn configs_with(me: &Me, friends: Arc<RwLock<Vec<Public>>>, kx_groups: Vec<&'static dyn rustls::crypto::SupportedKxGroup>) -> Result<(quinn::ServerConfig, quinn::ClientConfig)> {
    let how = Arc::new(CryptoProvider { kx_groups, ..lc::default_provider() });
    let key = lc::sign::any_eddsa_type(&PrivatePkcs8KeyDer::from(me.pkcs8()))?; let mut spki = HEAD.to_vec(); spki.extend(me.public()); let mine = Arc::new(CertifiedKey::new(vec![CertificateDer::from(spki)], key)); let only = Arc::new(Only { friends, how: how.clone() });
    let mut s = rustls::ServerConfig::builder_with_provider(how.clone()).with_protocol_versions(&[&rustls::version::TLS13])?.with_client_cert_verifier(only.clone()).with_cert_resolver(Arc::new(rustls::server::AlwaysResolvesServerRawPublicKeys::new(mine.clone())));
    s.alpn_protocols = TALK.map(|t| t.to_vec()).into(); s.send_tls13_tickets = 0; s.session_storage = Arc::new(rustls::server::NoServerSessionStorage {});
    let mut c = rustls::ClientConfig::builder_with_provider(how).with_protocol_versions(&[&rustls::version::TLS13])?.dangerous().with_custom_certificate_verifier(only).with_client_cert_resolver(Arc::new(rustls::client::AlwaysResolvesClientRawPublicKeys::new(mine)));
    c.alpn_protocols = TALK.map(|t| t.to_vec()).into(); c.resumption = rustls::client::Resumption::disabled(); c.enable_sni = false;
    let mut t = TransportConfig::default(); /* a friend who is silent this long is looked for again */ t.keep_alive_interval(Some(Duration::from_secs(2))).max_idle_timeout(Some(VarInt::from_u32(7_000).into())).max_concurrent_uni_streams(VarInt::from_u32(240)).stream_receive_window(VarInt::from_u32(6 << 20)).datagram_send_buffer_size(48 << 10).send_fairness(false)./* wifi and some routers let packets overtake each other; that is no loss */packet_threshold(8).congestion_controller_factory(Arc::new(crate::road::Free)); let t = Arc::new(t);
    let mut s = quinn::ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(s)?)); s.transport_config(t.clone()); let mut c = quinn::ClientConfig::new(Arc::new(QuicClientConfig::try_from(c)?)); c.transport_config(t); Ok((s, c))
}
fn whose(c: &Connection) -> Option<Public> { c.peer_identity()?.downcast::<Vec<CertificateDer>>().ok()?.first()?.strip_prefix(&HEAD)?.try_into().ok() }

/// A friend, or somebody who is about to become one (`who` is not known yet the first time). There can be two secrets for a
/// while: the new one, and the one before it in case the friend's computer went off before it got the new one.
#[derive(Clone, Debug)]
pub struct Friend { pub secrets: Vec<(Secret, Side)>, pub who: Option<Public> }
/// What is going on, for the little dot in the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step { Starting, Looking { seen_from_outside: bool, steady: bool }, Knocking, Connected }

pub const OFFLINE: &str = "no internet yet";
pub struct Link { near: Option<std::path::PathBuf>, pub end: Endpoint, wire: Arc<Wire>, dht: AsyncDht, map: Option<portmapper::Client>, me: Me, friends: Arc<RwLock<Vec<Public>>> }
/// `near`: both are on this computer, as the test friend is. The notes lie in that folder then, and nobody out there is asked anything.
pub struct Setup { pub port: u16, pub bootstrap: Option<Vec<String>>, pub ask_router: bool, pub near: Option<std::path::PathBuf> }
impl Default for Setup { fn default() -> Self { Setup { port: 0, bootstrap: None, ask_router: true, near: None } } }

impl Link {
    pub fn new(me: Me, set: Setup) -> Result<Self> { let d = Self::notes(&set)?; Self::with(me, set, d) }
    /// The network where the notes lie. All my friends share it; the line to each of them is its own.
    pub fn notes(set: &Setup) -> Result<AsyncDht> {
        let mut b = Dht::builder(); // a port of its own: on Windows a torrent program on the usual one would get our answers
        if let Ok(p) = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.local_addr()) { b.port(p.port()); } if set.near.is_some() { b.bootstrap::<&str>(&[]); } else if let Some(x) = &set.bootstrap { b.bootstrap(x); } Ok(b.build()?.as_async())
    }
    pub fn with(me: Me, set: Setup, dht: AsyncDht) -> Result<Self> {
        let wire = Wire::open(set.port)?; let friends = Arc::new(RwLock::new(vec![])); let (s, c) = configs(&me, friends.clone())?;
        let mut end = Endpoint::new_with_abstract_socket(EndpointConfig::default(), Some(s), wire.clone(), Arc::new(TokioRuntime))?; end.set_default_client_config(c);
        let map = (set.ask_router && set.near.is_none()).then(|| { let m = portmapper::Client::default(); if let Some(p) = std::num::NonZeroU16::new(wire.port()) { m.update_local_port(p) } m.procure_mapping(); m });
        Ok(Link { near: set.near, end, wire, dht, map, me, friends })
    }
    pub fn me(&self) -> &Me { &self.me }
    /// The first addresses are looked up only once, when a link is made. Without internet at that moment it stays blind for ever, so it has to be made again.
    pub async fn online(&self) -> Result<()> { if self.dht.bootstrapped().await { Ok(()) } else { Err(OFFLINE.into()) } }
    async fn addresses(&self) -> (Vec<SocketAddr>, Option<bool>) {
        if self.near.is_some() { return (vec![SocketAddr::from(([127, 0, 0, 1], self.wire.port()))], Some(true)) }
        let out = self.wire.outside(&self.dht).await; let mut v = vec![]; if let Some(m) = &self.map && let Some(a) = *m.watch_external_address().borrow() { v.push(SocketAddr::V4(a)) } if let Some((a, _)) = out { v.push(a) } v.extend(self.wire.inside()); let mut seen = vec![]; for a in v { if !seen.contains(&a) { seen.push(a) } } (seen, out.map(|o| o.1))
    }
    async fn leave(&self, s: &Secret, side: Side, n: &Note) -> bool { match &self.near { Some(d) => { let f = near(d, s, side); let new = f.with_extension("new"); std::fs::write(&new, n.seal(s, side, 0)).and_then(|_| std::fs::rename(new, f)).is_ok() } None => place::leave(&self.dht, s, side, n).await.is_ok() } }
    async fn look(&self, s: &Secret, side: Side) -> Option<Note> { match &self.near { Some(d) => Note::open(&std::fs::read(near(d, s, side)).ok()?, s, side, 0), None => place::look(&self.dht, s, side).await } }
    /// The address a friend sees.
    pub async fn seen_as(&self) -> Option<SocketAddr> { if self.near.is_some() { return None } self.wire.outside(&self.dht).await.map(|a| a.0) }

    /// Finds the friend and connects. Keeps trying for as long as it takes, and gently when it takes long.
    pub async fn meet(&self, f: &Friend, tell: impl Fn(Step)) -> Result<(Connection, Public)> {
        tell(Step::Starting); self.wire.expect(f.secrets.iter().map(|s| mark(&s.0)).collect()); if let Some(w) = f.who { self.allow(w) } if self.near.is_none() { self.dht.bootstrapped().await; }
        let (found, mut finds) = mpsc::channel::<Connection>(8); let begun = Instant::now(); let mut knocks: JoinSet<()> = JoinSet::new();
        // letting somebody in and knocking go on at the same time: both routers have to see their own side speak first
        let door = { let (end, found) = (self.end.clone(), found.clone()); tokio::spawn(async move { while let Some(i) = end.accept().await { let found = found.clone(); tokio::spawn(async move { if let Ok(Ok(c)) = timeout(Duration::from_secs(8), i).await { let _ = found.send(c).await; } }); } }) };
        let _shut = Abort(door);
        // leaving my note and looking for the friend's go on side by side: each takes some seconds, for the strangers out there are slow
        let pause = |soon| if self.near.is_some() { Duration::from_millis(100) } else { Duration::from_secs(match begun.elapsed().as_secs() { 0..60 => soon, 60..300 => 4, _ => 15 }) }; let first = self.addresses().await; let hard = |s: Option<bool>| s == Some(false); let mine = Mutex::new(first.clone());
        let leaving = async {
            let (mut now, mut left, mut said) = (first, None::<Instant>, Vec::<SocketAddr>::new());
            loop {
                let (a, steady) = now; let hard = hard(steady); let same = if hard { a.iter().map(|x| x.ip()).eq(said.iter().map(|x| x.ip())) } else { a == said };
                if !a.is_empty() && (!same || left.is_none_or(|t| t.elapsed() > Duration::from_secs(600))) { let n = Note { who: self.me.public(), at: place::now(), addrs: a.clone(), hard }; let mut ok = false; for (s, side) in &f.secrets { ok |= self.leave(s, *side, &n).await } if ok { left = Some(Instant::now()); said = a } }
                sleep(pause(4)).await; now = self.addresses().await; *mine.lock().unwrap() = now.clone()
            }
        };
        let looking = async {
            let mut theirs: Option<Note> = None; let mut trick: Option<Instant> = None; let mut knocked: Option<Instant> = None;
            loop {
                let (_, steady) = *mine.lock().unwrap(); if theirs.is_none() { tell(Step::Looking { seen_from_outside: steady.is_some(), steady: steady.unwrap_or(false) }) }
                for (s, side) in &f.secrets { if let Some(n) = self.look(s, side.other()).await && n.who != self.me.public() && f.who.is_none_or(|w| w == n.who) && theirs.as_ref().is_none_or(|t| t.at < n.at) { self.allow(n.who); theirs = Some(n); knocked = None } }
                let (mine, steady) = mine.lock().unwrap().clone(); let hard = hard(steady);
                if let Some(n) = &theirs && knocked.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) { knocked = Some(Instant::now()); tell(Step::Knocking); for a in n.addrs.iter().copied() { if mine.contains(&a) { continue } let (end, wire, found) = (self.end.clone(), self.wire.clone(), found.clone());
                    knocks.spawn(async move { for _ in 0..8 { wire.poke(a, &[0]); sleep(Duration::from_millis(120)).await } if let Ok(k) = end.connect(a, "alcove") && let Ok(Ok(c)) = timeout(Duration::from_secs(7), k).await { let _ = found.send(c).await; } }); } }
                // one of us sits behind a router that gives a new number to everybody: then it takes many doors
                if let Some(n) = &theirs && n.hard != hard && begun.elapsed() > Duration::from_secs(3) && trick.is_none_or(|t| t.elapsed() > Duration::from_secs(22)) {
                    trick = Some(Instant::now()); let out: Vec<SocketAddr> = n.addrs.iter().copied().filter(|a| match a.ip() { std::net::IpAddr::V4(i) => !i.is_private() && !i.is_loopback() && !i.is_link_local(), _ => false }).collect(); let m: Vec<_> = f.secrets.iter().map(|s| mark(&s.0)).collect(); let wire = self.wire.clone();
                    if hard { knocks.spawn(wire.many_doors(out, m)); } else { let mut ips: Vec<_> = out.iter().map(|a| a.ip()).collect(); ips.dedup(); knocks.spawn(wire.knock_around(ips, m)); }
                }
                while knocks.try_join_next().is_some() {}
                sleep(pause(1)).await
            }
        };
        let search = async { tokio::join!(leaving, looking) };
        let agree = async {
            let mut waiting: JoinSet<Option<(Connection, Public)>> = JoinSet::new();
            loop { tokio::select! {
                Some(c) = finds.recv() => { let Some(w) = whose(&c) else { continue }; if f.who.is_some_and(|x| x != w) { continue } let first = self.me.public() < w;
                    if first { if let Some(r) = shake(c, w, true).await { return r } } else { waiting.spawn(shake(c, w, false)); } }
                // one that came to nothing is only taken off the list: the others are still waited for
                r = waiting.join_next(), if !waiting.is_empty() => if let Some(Ok(Some(r))) = r { return r },
            } }
        };
        let answered = async { let mut k = self.wire.knocks.lock().await; while k.try_recv().is_ok() {} let mut tries: JoinSet<()> = JoinSet::new(); let mut known = vec![]; while let Some(a) = k.recv().await { if known.contains(&a) { continue } known.push(a); for (s, _) in &f.secrets { for _ in 0..3 { self.wire.poke(a, &mark(s)) } } let (end, found) = (self.end.clone(), found.clone()); tries.spawn(async move { if let Ok(k) = end.connect(a, "alcove") && let Ok(Ok(c)) = timeout(Duration::from_secs(7), k).await { let _ = found.send(c).await; } }); } std::future::pending::<()>().await };
        tokio::select! { _ = answered => Err(Error::from("stopped")), r = agree => { tell(Step::Connected); Ok(r) } _ = search => Err(Error::from("stopped")) }
    }
    fn allow(&self, w: Public) { let mut f = self.friends.write().unwrap(); if !f.contains(&w) { f.push(w) } }
}
fn near(d: &std::path::Path, s: &Secret, side: Side) -> std::path::PathBuf { d.join(format!("note-{}-{side:?}", mark(s)[1..].iter().map(|b| format!("{b:02x}")).collect::<String>())) }
struct Abort(tokio::task::JoinHandle<()>);
impl Drop for Abort { fn drop(&mut self) { self.0.abort() } }

/// Knocking from both sides can give two connections. The one with the lower key picks one, and the other follows.
async fn shake(c: Connection, w: Public, pick: bool) -> Option<(Connection, Public)> {
    let go = async { let mut b = [0u8; 2]; if pick { let (mut s, mut r) = c.open_bi().await.ok()?; s.write_all(b"hi").await.ok()?; s.finish().ok()?; r.read_exact(&mut b).await.ok()?; } else { let (mut s, mut r) = c.accept_bi().await.ok()?; r.read_exact(&mut b).await.ok()?; s.write_all(b"hi").await.ok()?; s.finish().ok()?; let _ = s.stopped().await; } (&b == b"hi").then_some(()) };
    let ok = timeout(Duration::from_secs(if pick { 4 } else { 30 }), go).await.ok().flatten().is_some(); if ok { Some((c, w)) } else { c.close(0u32.into(), b""); None }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*; use crate::keys::Code;
    pub fn pair() -> (Friend, Friend) { let s = Code::new().secret(); (Friend { secrets: vec![(s, Side::A)], who: None }, Friend { secrets: vec![(s, Side::B)], who: None }) }
    #[tokio::test(flavor = "multi_thread")] async fn two_on_one_computer_meet_at_once() {
        let d = std::env::temp_dir().join(format!("alcove-near-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let one = || Link::new(Me::new(), Setup { near: Some(d.clone()), ..Default::default() }).unwrap(); let (a, b) = (one(), one()); let (fa, fb) = pair(); let t = Instant::now();
        let (x, y) = timeout(Duration::from_secs(10), async { tokio::join!(a.meet(&fa, |_| {}), b.meet(&fb, |_| {})) }).await.unwrap(); assert_eq!((x.unwrap().1, y.unwrap().1), (b.me().public(), a.me().public())); assert!(t.elapsed() < Duration::from_secs(4), "{:?}", t.elapsed()); std::fs::remove_dir_all(d).unwrap();
    }
    fn set(net: &mainline::Testnet) -> Setup { Setup { port: 0, bootstrap: Some(net.bootstrap.clone()), ask_router: false, near: None } }
    #[tokio::test(flavor = "multi_thread")] async fn two_find_each_other_and_talk() {
        let net = mainline::Testnet::builder(20).build().unwrap(); let (a, b) = (Link::new(Me::new(), set(&net)).unwrap(), Link::new(Me::new(), set(&net)).unwrap()); let (fa, fb) = pair();
        let (x, y) = timeout(Duration::from_secs(60), async { tokio::join!(a.meet(&fa, |s| println!("a {s:?}")), b.meet(&fb, |s| println!("b {s:?}"))) }).await.expect("in time"); let ((x, wx), (y, wy)) = (x.unwrap(), y.unwrap());
        assert_eq!((wx, wy), (b.me().public(), a.me().public())); let mut s = x.open_uni().await.unwrap(); s.write_all(b"hello").await.unwrap(); s.finish().unwrap(); let mut r = y.accept_uni().await.unwrap(); assert_eq!(r.read_to_end(99).await.unwrap(), b"hello");
        x.send_datagram(b"voice"[..].into()).unwrap(); assert_eq!(&y.read_datagram().await.unwrap()[..], b"voice");
    }
    async fn direct(friends: Vec<Public>, guest: Me, host: &Me) -> std::result::Result<Connection, quinn::ConnectionError> {
        let (s, _) = configs(host, Arc::new(RwLock::new(friends))).unwrap(); let h = Endpoint::server(s, "127.0.0.1:0".parse().unwrap()).unwrap(); let at = h.local_addr().unwrap(); tokio::spawn(async move { if let Some(i) = h.accept().await && let Ok(c) = i.await { c.closed().await; } });
        let (_, c) = configs(&guest, Arc::new(RwLock::new(vec![host.public()]))).unwrap(); let mut g = Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap(); g.set_default_client_config(c); let c = g.connect(at, "alcove").unwrap().await?; tokio::select! { e = c.closed() => Err(e), _ = sleep(Duration::from_millis(400)) => Ok(c) }
    }
    #[tokio::test] async fn a_stranger_is_turned_away() { let (host, guest, other) = (Me::new(), Me::new(), Me::new()); assert!(direct(vec![guest.public()], guest.clone(), &host).await.is_ok()); assert!(direct(vec![other.public()], guest, &host).await.is_err()) }
    #[tokio::test] async fn an_impostor_is_not_believed() {
        let (host, guest, liar) = (Me::new(), Me::new(), Me::new()); let (s, _) = configs(&liar, Arc::new(RwLock::new(vec![guest.public()]))).unwrap(); let h = Endpoint::server(s, "127.0.0.1:0".parse().unwrap()).unwrap(); let at = h.local_addr().unwrap(); tokio::spawn(async move { while let Some(i) = h.accept().await { let _ = i.await; } });
        let (_, c) = configs(&guest, Arc::new(RwLock::new(vec![host.public()]))).unwrap(); let mut g = Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap(); g.set_default_client_config(c); assert!(g.connect(at, "alcove").unwrap().await.is_err());
    }
    #[tokio::test] async fn without_post_quantum_there_is_no_connection() {
        let (host, guest) = (Me::new(), Me::new()); let (s, _) = configs(&host, Arc::new(RwLock::new(vec![guest.public()]))).unwrap(); let h = Endpoint::server(s, "127.0.0.1:0".parse().unwrap()).unwrap(); let at = h.local_addr().unwrap(); tokio::spawn(async move { while let Some(i) = h.accept().await { let _ = i.await; } });
        for (kx, works) in [(lc::kx_group::X25519MLKEM768, true), (lc::kx_group::X25519, false)] {
            let (_, c) = configs_with(&guest, Arc::new(RwLock::new(vec![host.public()])), vec![kx]).unwrap(); let mut g = Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap(); g.set_default_client_config(c); assert_eq!(g.connect(at, "alcove").unwrap().await.is_ok(), works);
        }
    }
}
