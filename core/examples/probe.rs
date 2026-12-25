//! Tries the connection without the window:  probe make | probe join CODE  [--boot ip:port] [--no-router]
use alcove_core::{keys::{Code, Me, compare}, link::{Friend, Link, Setup}, place::Side};
use std::time::{Duration, Instant};
#[tokio::main]
async fn main() -> alcove_core::Result<()> {
    let a: Vec<String> = std::env::args().collect(); let opt = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    let (code, side) = if a.get(1).is_some_and(|x| x == "join") { (Code::read(a.get(2).ok_or("which code?")?).ok_or("that is not a code")?, Side::B) } else { (opt("--code").and_then(|c| Code::read(&c)).unwrap_or_default(), Side::A) };
    println!("{code}"); let me = Me::new(); let l = Link::new(me.clone(), Setup { port: opt("--port").and_then(|p| p.parse().ok()).unwrap_or(0), bootstrap: opt("--boot").map(|b| vec![b]), ask_router: !a.iter().any(|x| x == "--no-router"), ..Default::default() })?; let t = Instant::now(); let last = std::cell::Cell::new(None);
    let wait: u64 = opt("--wait").and_then(|w| w.parse().ok()).unwrap_or(120);
    let r = tokio::time::timeout(Duration::from_secs(wait), l.meet(&Friend { secrets: vec![(code.secret(), side)], who: None }, |s| if last.replace(Some(s)) != Some(s) { println!("{:6.1}s {s:?}", t.elapsed().as_secs_f64()) })).await;
    let Ok(r) = r else { println!("INGEN KONTAKT efter {wait} s"); std::process::exit(1) }; let (c, who) = r?; println!("{:6.1}s KONTAKT med {} | jämför: {} | {:?}", t.elapsed().as_secs_f64(), c.remote_address(), compare(&me.public(), &who), c.rtt());
    if side == Side::A { let mut s = c.open_uni().await?; s.write_all(b"hej fran A").await?; s.finish()?; let mut r = c.accept_uni().await?; println!("fick: {}", String::from_utf8(r.read_to_end(999).await?)?) } else { let mut r = c.accept_uni().await?; println!("fick: {}", String::from_utf8(r.read_to_end(999).await?)?); let mut s = c.open_uni().await?; s.write_all(b"hej fran B").await?; s.finish()?; }
    tokio::time::sleep(Duration::from_millis(800)).await; c.close(0u32.into(), b"klar"); l.end.wait_idle().await; Ok(())
}
