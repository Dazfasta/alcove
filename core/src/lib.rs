//! How two Alcoves find each other and talk, without a server.
//!
//! * `keys`  – who you are, the code you send once, the number you compare
//! * `place` – encrypted notes with "here I am now" in the public BitTorrent network
//! * `wire`  – one socket for everything, that also asks strangers what our address looks like from outside
//! * `link`  – the encrypted connection itself (QUIC, TLS 1.3, post-quantum key exchange), and how to get it through two routers
pub mod keys;
pub mod link;
pub mod place;
pub mod wire;
pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;
