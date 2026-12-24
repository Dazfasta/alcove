//! What is kept on this computer, always encrypted. The key lives in the system's keyring, opened when you log in.
#[cfg(unix)] use crate::Error;
use crate::{Result, keys::{Code, Me, Public, Secret, random}, link::Friend, place::Side, talk::{Hash, Op, Talk}};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::{Aead, Payload}};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::{Path, PathBuf}};
#[cfg(unix)] use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Buddy { pub who: Public, pub name: String, pub secret: Secret, pub old: Option<Secret>, pub inviter: bool, pub compared: bool }
impl Buddy { pub fn friend(&self) -> Friend { let mut s = vec![self.secret]; s.extend(self.old); Friend { secrets: s, side: if self.inviter { Side::A } else { Side::B }, who: Some(self.who) } } }
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Self_ { pub seed: Secret, pub name: String, pub buddy: Option<Buddy>, pub color: u8 }

pub struct Store { dir: PathBuf, key: XChaCha20Poly1305, pub in_keyring: bool, #[cfg(test)] pub full: std::sync::atomic::AtomicBool }
#[cfg(unix)] const LABEL: &str = "Alcove"; #[cfg(unix)] const WHAT: [(&str, &str); 1] = [("app", "io.github.dazfasta.Alcove")];

/// Files only you can read. On Windows the user's own folder already is.
fn private(o: &mut fs::OpenOptions) -> &mut fs::OpenOptions { #[cfg(unix)] o.mode(0o600); o }
fn write(p: &Path, b: &[u8]) -> Result<()> { let t = p.with_extension("new"); let mut f = private(fs::OpenOptions::new().write(true).create(true).truncate(true)).open(&t)?; f.write_all(b)?; f.sync_all()?; fs::rename(t, p)?; Ok(()) }

impl Store {
    /// The key comes from the keyring. Without one it is a file only you can read; the settings then say so.
    pub async fn open(dir: PathBuf, keyring: bool) -> Result<Self> {
        fs::create_dir_all(dir.join("files"))?; #[cfg(unix)] fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?; let (file, used) = (dir.join("key"), dir.join("me").exists());
        #[cfg(windows)] let (key, in_keyring) = { let locked = dir.join("key.locked"); if let Ok(k) = fs::read(&file) { (k.try_into().map_err(|_| "the key file is damaged")?, false) } else if let Ok(b) = fs::read(&locked) { (vault::open(&b).ok_or("the key to your history is not in the keyring")?.try_into().map_err(|_| "the key file is damaged")?, true) } else if used { return Err("the key to your history is not in the keyring".into()) } else { let k: Secret = random(); match keyring.then(|| vault::lock(&k)).flatten() { Some(b) => { write(&locked, &b)?; (k, true) } None => { write(&file, &k)?; (k, false) } } } };
        #[cfg(unix)] let (key, in_keyring) = if let Ok(k) = fs::read(&file) { (k.try_into().map_err(|_| "the key file is damaged")?, false) } else {
            let ring = async { if !keyring { return Err(Error::from("not wanted")) } let r = oo7::Keyring::new().await?; r.unlock().await?; if let Some(i) = r.search_items(&WHAT.as_slice()).await?.first() { let s: Secret = i.secret().await?.as_bytes().try_into()?; return Ok(s) } if used { return Err("gone".into()) } let k: Secret = random(); r.create_item(LABEL, &WHAT.as_slice(), &k[..], true).await?; Ok(k) };
            match tokio::time::timeout(std::time::Duration::from_secs(60), ring).await { Ok(Ok(k)) => (k, true), _ if used => return Err("the key to your history is not in the keyring".into()), _ => { let k: Secret = random(); write(&file, &k)?; (k, false) } }
        };
        Ok(Store { dir, key: XChaCha20Poly1305::new(&key.into()), in_keyring, #[cfg(test)] full: Default::default() })
    }
    fn seal(&self, what: &str, b: &[u8]) -> Vec<u8> { let n: [u8; 24] = random(); let mut v = n.to_vec(); v.extend(self.key.encrypt(&XNonce::from(n), Payload { msg: b, aad: what.as_bytes() }).expect("fits")); v }
    fn unseal(&self, what: &str, b: &[u8]) -> Result<Vec<u8>> { let (n, c) = b.split_at_checked(24).ok_or("too short")?; self.key.decrypt(&XNonce::from(<[u8; 24]>::try_from(n)?), Payload { msg: c, aad: what.as_bytes() }).map_err(|_| "cannot be opened with this key".into()) }

    pub fn me(&self) -> Result<Self_> { match fs::read(self.dir.join("me")) { Ok(b) => Ok(postcard::from_bytes(&self.unseal("me", &b)?)?), Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()), Err(_) => { let m = Self_ { seed: *Me::new().seed(), ..Default::default() }; self.save(&m)?; Ok(m) } } }
    pub fn save(&self, m: &Self_) -> Result<()> { write(&self.dir.join("me"), &self.seal("me", &postcard::to_allocvec(m)?)) }

    /// A code that is waiting for its friend, so that it still works after a restart. The bool: did we make it?
    pub fn code(&self) -> Option<(Code, bool)> { let b = self.unseal("code", &fs::read(self.dir.join("code")).ok()?).ok()?; let (s, made): (String, bool) = postcard::from_bytes(&b).ok()?; Some((Code::read(&s)?, made)) }
    pub fn keep_code(&self, c: Option<&(Code, bool)>) -> Result<()> { let p = self.dir.join("code"); match c { Some((c, made)) => write(&p, &self.seal("code", &postcard::to_allocvec(&(c.to_string(), made))?)), None => { let _ = fs::remove_file(p); Ok(()) } } }

    fn log(&self) -> PathBuf { self.dir.join("talk") }
    fn line(&self, i: u64, mine: bool, o: &Op) -> Result<Vec<u8>> { let c = self.seal(&format!("talk {i}"), &postcard::to_allocvec(&(mine, o))?); let mut v = (c.len() as u32).to_le_bytes().to_vec(); v.extend(c); Ok(v) }
    /// Reads everything. A last line that was cut off when the power went is left out, and the rest is fine.
    pub fn talk(&self) -> Result<Talk> {
        let mut t = Talk::default(); let b = match fs::read(self.log()) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()), b => b.unwrap_or_default() }; let (mut r, mut i) = (&b[..], 0u64);
        while let Some((n, rest)) = r.split_at_checked(4) { let Some((c, rest)) = rest.split_at_checked(u32::from_le_bytes(n.try_into()?) as usize) else { break }; let Ok(x) = self.unseal(&format!("talk {i}"), c) else { if i == 0 { return Err("the history cannot be opened with this key".into()) } break }; let (mine, op): (bool, Op) = postcard::from_bytes(&x)?; t.add(mine, op); r = rest; i += 1 }
        if !r.is_empty() { fs::copy(self.log(), self.dir.join("talk.damaged"))?; self.rewrite(&t)? } Ok(t)
    }
    pub fn append(&self, i: u64, mine: bool, o: &Op) -> Result<()> { let l = self.line(i, mine, o)?; let mut f = private(fs::OpenOptions::new().append(true).create(true)).open(self.log())?; let was = f.metadata()?.len();
        #[cfg(test)] let l = if self.full.load(std::sync::atomic::Ordering::Relaxed) { let _ = f.write_all(&l[..l.len() / 2]); vec![] } else { l };
        // half a line would hide everything that is written after it
        let r = if l.is_empty() { Err(std::io::ErrorKind::StorageFull.into()) } else { f.write_all(&l).and_then(|_| f.sync_data()) }; if r.is_err() { drop(f); let _ = fs::OpenOptions::new().write(true).open(self.log()).and_then(|f| f.set_len(was)); } Ok(r?) }
    /// After something was taken back: a new file without it.
    pub fn rewrite(&self, t: &Talk) -> Result<()> { let mut v = vec![]; for (i, (m, o)) in t.mine.iter().map(|o| (true, o)).chain(t.theirs.iter().map(|o| (false, o))).enumerate() { v.extend(self.line(i as u64, m, o)?) } write(&self.log(), &v) }

    fn path(&self, h: &Hash) -> PathBuf { self.dir.join("files").join(h[..16].iter().map(|b| format!("{b:02x}")).collect::<String>()) }
    pub fn has(&self, h: &Hash) -> bool { self.path(h).exists() }
    pub fn keep(&self, b: &[u8]) -> Result<Hash> { let h = *blake3::hash(b).as_bytes(); if !self.has(&h) { write(&self.path(&h), &self.seal("file", b))? } Ok(h) }
    pub fn file(&self, h: &Hash) -> Result<Vec<u8>> { let b = self.unseal("file", &fs::read(self.path(h))?)?; if blake3::hash(&b).as_bytes() != h { return Err("the file is damaged".into()) } Ok(b) }
    /// Files nobody talks about any more are removed.
    pub fn tidy(&self, t: &Talk) { let keep: Vec<PathBuf> = t.files().map(|f| self.path(&f.hash)).collect(); if let Ok(d) = fs::read_dir(self.dir.join("files")) { for e in d.flatten() { if !keep.contains(&e.path()) { let _ = fs::remove_file(e.path()); } } } }
}

/// Windows' own safe: what is locked here can only be opened by the same person, logged in on the same computer.
#[cfg(windows)]
mod vault {
    #[repr(C)] struct Blob { len: u32, data: *mut u8 }
    #[link(name = "crypt32")] unsafe extern "system" { fn CryptProtectData(i: *const Blob, name: *const u16, more: *const Blob, r: *const (), p: *const (), flags: u32, o: *mut Blob) -> i32; fn CryptUnprotectData(i: *const Blob, name: *mut *mut u16, more: *const Blob, r: *const (), p: *const (), flags: u32, o: *mut Blob) -> i32; }
    #[link(name = "kernel32")] unsafe extern "system" { fn LocalFree(p: *mut u8) -> *mut u8; }
    const QUIET: u32 = 1; const SALT: &[u8] = b"alcove 2026 the key to the history";
    fn go(b: &[u8], lock: bool) -> Option<Vec<u8>> {
        let (i, s, mut o) = (Blob { len: b.len() as u32, data: b.as_ptr() as *mut u8 }, Blob { len: SALT.len() as u32, data: SALT.as_ptr() as *mut u8 }, Blob { len: 0, data: std::ptr::null_mut() });
        unsafe { let ok = if lock { CryptProtectData(&i, std::ptr::null(), &s, std::ptr::null(), std::ptr::null(), QUIET, &mut o) } else { CryptUnprotectData(&i, std::ptr::null_mut(), &s, std::ptr::null(), std::ptr::null(), QUIET, &mut o) }; if ok == 0 || o.data.is_null() { return None } let v = std::slice::from_raw_parts(o.data, o.len as usize).to_vec(); std::ptr::write_bytes(o.data, 0, o.len as usize); LocalFree(o.data); Some(v) }
    }
    pub fn lock(b: &[u8]) -> Option<Vec<u8>> { go(b, true) }
    pub fn open(b: &[u8]) -> Option<Vec<u8>> { go(b, false) }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub fn dir() -> PathBuf { std::env::temp_dir().join(format!("alcove-test-{:x}", u64::from_le_bytes(random()))) }
    #[tokio::test] async fn everything_comes_back_and_nothing_is_readable() {
        let d = dir(); let s = Store::open(d.clone(), false).await.unwrap(); let mut m = s.me().unwrap(); m.name = "Findable-name".into(); s.save(&m).unwrap(); let mut t = Talk::default();
        for i in 0..50 { let o = t.say(0, format!("Findable-text {i}"), None, None); s.append(i, true, &o).unwrap(); t.add(true, o); } let h = s.keep(b"Findable-picture").unwrap(); drop(s);
        let s = Store::open(d.clone(), false).await.unwrap(); assert_eq!(s.me().unwrap().name, "Findable-name"); let u = s.talk().unwrap(); assert_eq!(u.msgs, t.msgs); assert_eq!(s.file(&h).unwrap(), b"Findable-picture");
        for f in ["me".into(), "talk".into(), format!("files/{}", s.path(&h).file_name().unwrap().to_str().unwrap())] { assert!(!String::from_utf8_lossy(&fs::read(d.join(f)).unwrap()).contains("Findable")) }
        // cut in the middle of the last line: everything before it survives
        let b = fs::read(d.join("talk")).unwrap(); fs::write(d.join("talk"), &b[..b.len() - 7]).unwrap(); assert_eq!(s.talk().unwrap().msgs.len(), 49); assert_eq!(s.talk().unwrap().msgs.len(), 49);
        // taken back: gone from the disk as well
        let mut t = s.talk().unwrap(); let id = t.msgs[3].id; t.add(true, Op::Delete { id }); s.rewrite(&t).unwrap(); assert_eq!(s.talk().unwrap().msgs.len(), 48); s.tidy(&t); assert!(!s.has(&h));
        // another key opens nothing, and destroys nothing
        fs::write(d.join("key"), [9; 32]).unwrap(); let w = Store::open(d.clone(), false).await.unwrap(); assert!(w.me().is_err() && w.talk().is_err()); fs::remove_file(d.join("key")).unwrap(); assert!(Store::open(d.clone(), false).await.is_err()); fs::remove_dir_all(d).unwrap();
    }
    #[tokio::test] async fn a_full_disk_does_not_hurt_what_comes_after() {
        // half a line got onto the disk before it was full
        let d = dir(); let s = Store::open(d.clone(), false).await.unwrap(); let mut t = Talk::default(); let say = |s: &Store, t: &mut Talk, x: &str| { let o = t.say(0, x.into(), None, None); let i = t.mine.len() as u64; let r = s.append(i, true, &o); t.add(true, o); r };
        say(&s, &mut t, "one").unwrap(); let good = fs::read(d.join("talk")).unwrap().len(); s.full.store(true, std::sync::atomic::Ordering::Relaxed); assert!(say(&s, &mut t, "two").is_err()); assert_eq!(fs::read(d.join("talk")).unwrap().len(), good, "a half line was left behind"); s.full.store(false, std::sync::atomic::Ordering::Relaxed); fs::remove_dir_all(d).unwrap();
    }
    #[cfg(unix)] /// A keyring or a disk that cannot be read for a moment must never cost somebody who they are.
    #[tokio::test] async fn who_you_are_is_never_replaced() {
        let d = dir(); let s = Store::open(d.clone(), false).await.unwrap(); let m = s.me().unwrap(); fs::set_permissions(d.join("me"), fs::Permissions::from_mode(0)).unwrap(); assert!(s.me().is_err()); fs::set_permissions(d.join("me"), fs::Permissions::from_mode(0o600)).unwrap(); assert_eq!(s.me().unwrap().seed, m.seed); fs::remove_dir_all(d).unwrap();
    }
}
