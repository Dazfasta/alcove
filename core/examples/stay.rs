//! Stays connected and writes to the friend every half second; says when something arrives, for trying network changes
//! (core/tests/move.sh). usage: stay DIR [join CODE]   the pretend internet is taken from ALCOVE_BOOT
use alcove_core::{keys::Code, link::Setup, node::{Do, News, Node, Options}, talk::Change};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = Node::start(Options { dir: a[1].clone().into(), keyring: false, setup: || Setup { bootstrap: std::env::var("ALCOVE_BOOT").ok().map(|b| vec![b]), ask_router: false, ..Default::default() } });
    let _ = n.tell.send(if a.get(2).is_some_and(|x| x == "join") { Do::Join(Code::read(&a[3]).expect("a code")) } else { Do::Invite });
    let now = || SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
    let tell = n.tell.clone(); std::thread::spawn(move || loop { std::thread::sleep(Duration::from_millis(500)); let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis(); let _ = tell.send(Do::Say { room: 0, text: t.to_string(), answers: None }); });
    while let Ok(x) = n.hear.recv_blocking() { match x { News::Code(c) => println!("code {c}"), News::Changed(Change::New(_), Some(m)) if !m.mine => println!("got {} {}", now(), m.text), News::Away(_) => println!("away {}", now()), News::Dot(_, s) => println!("dot {} {s:?}", now()), News::Seen(x) => println!("seen {} {x:?}", now()), _ => {} } }
}
