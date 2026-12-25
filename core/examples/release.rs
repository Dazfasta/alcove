//! For the one who makes a release. `key FILE` makes the signing key and says its public half;
//! `sign FILE VERSION LINUX WINDOWS` prints the signed note, update.txt, that belongs beside the two files.
use alcove_core::update::{hex, note}; use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair}; use std::fs;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a[..] {
        ["key", f] => { assert!(!fs::exists(f).unwrap(), "there is a key already"); let d = Ed25519KeyPair::generate_pkcs8(&aws_lc_rs::rand::SystemRandom::new()).unwrap(); fs::write(f, d.as_ref()).unwrap(); println!("{}", hex(Ed25519KeyPair::from_pkcs8(d.as_ref()).unwrap().public_key().as_ref())) }
        ["sign", f, v, l, w] => { let k = Ed25519KeyPair::from_pkcs8(&fs::read(f).unwrap()).unwrap(); let one = |s: &'static str, p: &str| { let b = fs::read(p).unwrap(); (s, p.rsplit('/').next().unwrap().to_string(), b.len() as u64, hex(blake3::hash(&b).as_bytes())) }; let (l, w) = (one("linux", l), one("windows", w)); let n = note(v, &[(l.0, &l.1, l.2, l.3.clone()), (w.0, &w.1, w.2, w.3.clone())]); print!("{n}sign {}\n", hex(k.sign(n.as_bytes()).as_ref())) }
        _ => eprintln!("key FILE | sign FILE VERSION LINUX WINDOWS"),
    }
}
