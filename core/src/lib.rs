//! How two Alcoves find each other and talk, without a server.
//!
//! * `keys`  – who you are, the code you send once, the number you compare
//! * `place` – encrypted notes with "here I am now" in the public BitTorrent network
//! * `wire`  – one socket for everything, that also asks strangers what our address looks like from outside
//! * `talk`  – what is said
//! * `store` – what is kept here, encrypted
//! * `node`  – all of it together, running beside the window
//! * `film`  – moving pictures, one encrypted stream for each
//! * `road`  – how much may be on its way at once, so that nothing stands in line
//! * `update` – new versions, and proof that they are real
//! * `link`  – the encrypted connection itself (QUIC, TLS 1.3, post-quantum key exchange), and how to get it through two routers
pub mod keys;
pub mod link;
pub mod node;
pub mod film;
pub mod road;
#[cfg(test)] mod sim;
pub mod place;
pub mod store;
pub mod talk;
pub mod update;
pub mod wire;
pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;
