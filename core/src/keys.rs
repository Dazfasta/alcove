//! Who you are, the code you send once, and the number you compare.
use crate::Result;
use aws_lc_rs::{rand, signature::{Ed25519KeyPair, KeyPair}};

pub type Public = [u8; 32];
pub type Secret = [u8; 32];

pub fn random<const N: usize>() -> [u8; N] { let mut b = [0; N]; rand::fill(&mut b).expect("the system's random numbers"); b }

/// Your own key. It is made on this computer and never leaves it.
#[derive(Clone)]
pub struct Me { seed: Secret, public: Public }
impl Me {
    pub fn new() -> Self { Self::from_seed(random()).expect("a fresh key") }
    pub fn from_seed(seed: Secret) -> Result<Self> { let p = Ed25519KeyPair::from_seed_unchecked(&seed).map_err(|_| "not a key")?; Ok(Me { seed, public: p.public_key().as_ref().try_into()? }) }
    pub fn seed(&self) -> &Secret { &self.seed }
    pub fn public(&self) -> Public { self.public }
    pub fn pkcs8(&self) -> Vec<u8> { let mut v = vec![0x30, 0x2e, 2, 1, 0, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 4, 0x22, 4, 0x20]; v.extend(self.seed); v }
}
impl Default for Me { fn default() -> Self { Self::new() } }
impl std::fmt::Debug for Me { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Me({:02x?}…)", &self.public[..4]) } }      // never the secret

/// The code: 160 random bits. It only leads the two of you to the same place the first time; after that it is worthless.
#[derive(Clone, PartialEq, Debug)]
pub struct Code([u8; 20]);
const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";     // no l, o, 0 or 1
impl Code {
    pub fn new() -> Self { Code(random()) }
    pub fn secret(&self) -> Secret { blake3::derive_key("alcove 2026 the first meeting", &self.0) }
    fn check(b: &[u8; 20]) -> u16 { let h = blake3::derive_key("alcove 2026 typing mistakes", b); u16::from_be_bytes([h[0], h[1]]) & 0x3ff }
    pub fn read(s: &str) -> Option<Self> {
        let s = s.trim().to_lowercase(); let s = s.strip_prefix("alcove").unwrap_or(&s);
        let v: Vec<u8> = s.bytes().filter(|c| !matches!(c, b'-' | b' ' | b'\n')).map(|c| LETTERS.iter().position(|l| *l == c).map(|p| p as u8)).collect::<Option<_>>()?;
        if v.len() != 34 { return None }
        let (mut b, mut n, mut acc, mut k) = ([0u8; 20], 0, 0u32, 0); for x in &v[..32] { acc = acc << 5 | *x as u32; n += 5; if n >= 8 { n -= 8; b[k] = (acc >> n) as u8; k += 1 } }
        (Self::check(&b) == (v[32] as u16) << 5 | v[33] as u16).then_some(Code(b))
    }
}
impl Default for Code { fn default() -> Self { Self::new() } }
impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (mut acc, mut n, mut out) = (0u32, 0, vec![]); for b in self.0 { acc = acc << 8 | b as u32; n += 8; while n >= 5 { n -= 5; out.push(LETTERS[(acc >> n & 31) as usize]) } }
        let c = Self::check(&self.0); out.push(LETTERS[(c >> 5) as usize]); out.push(LETTERS[(c & 31) as usize]);
        write!(f, "alcove")?; for g in out.chunks(5) { write!(f, "-{}", std::str::from_utf8(g).unwrap())? } Ok(())
    }
}

/// The number both of you see. The same on both sides only if nobody sits in between.
pub fn compare(a: &Public, b: &Public) -> String {
    let mut h = blake3::Hasher::new_derive_key("alcove 2026 compare this number"); let (x, y) = if a < b { (a, b) } else { (b, a) }; h.update(x); h.update(y); let mut o = [0; 32]; h.finalize_xof().fill(&mut o);
    o.chunks(8).take(4).map(|c| format!("{:04}", u64::from_le_bytes(c.try_into().unwrap()) % 10000)).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_code_survives_being_sent() {
        for _ in 0..500 { let c = Code::new(); let s = c.to_string(); assert_eq!(Code::read(&s), Some(c.clone())); assert_eq!(Code::read(&format!("  {} \n", s.to_uppercase())), Some(c.clone())); assert_eq!(Code::read(&s.replace('-', " ")), Some(c)); }
    }
    #[test] fn a_typing_mistake_is_noticed() {
        let mut missed = 0; for _ in 0..200 { let s = Code::new().to_string(); let mut b = s.into_bytes(); let i = b.len() - 9; b[i] = if b[i] == b'a' { b'b' } else if b[i] == b'-' { continue } else { b'a' }; if Code::read(std::str::from_utf8(&b).unwrap()).is_some() { missed += 1 } } assert!(missed <= 2, "{missed}");
        for s in ["", "alcove", "alcove-abc", "hello there", "ålcove-åäö"] { assert_eq!(Code::read(s), None) }
    }
    #[test] fn both_see_the_same_number() { let (a, b, c) = (Me::new().public(), Me::new().public(), Me::new().public()); assert_eq!(compare(&a, &b), compare(&b, &a)); assert_ne!(compare(&a, &b), compare(&a, &c)); assert_eq!(compare(&a, &b).len(), 19) }
    #[test] fn a_key_comes_back_from_its_seed() { let m = Me::new(); assert_eq!(Me::from_seed(*m.seed()).unwrap().public(), m.public()) }
}
