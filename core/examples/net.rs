//! A small pretend BitTorrent network for tests, one address for each: 203.0.113.100 and up
use mainline::Dht;
fn main() {
    let at = |i: u8| std::net::Ipv4Addr::new(203, 0, 113, 100 + i);
    let first = Dht::builder().server_mode().bind_address(at(0)).port(6881).no_bootstrap().build().unwrap(); let boot = vec![format!("{}:6881", at(0))];
    let all: Vec<_> = (1..40).map(|i| Dht::builder().server_mode().bind_address(at(i)).port(6881).bootstrap(&boot).build().unwrap()).collect(); for d in &all { d.bootstrapped(); }
    println!("igång"); std::thread::sleep(std::time::Duration::from_secs(900)); drop((first, all))
}
