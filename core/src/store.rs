//! What is kept on this computer, always encrypted. The key lives in the system's keyring, opened when you log in.
#[cfg(unix)] use crate::Error;
use crate::{Result, keys::{Code, Me, Public, Secret, random}, link::Friend, place::Side, talk::{Hash, Op, Talk}};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::{Aead, Payload}};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::{Path, PathBuf}};
#[cfg(unix)] use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Buddy { pub who: Public, pub name: String, pub secret: Secret, pub old: Option<Secret>, pub inviter: bool, pub compared: bool }
/// Somebody in the room with me. `from`: how much I had said when they came; what was before is not for them.
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Pal { pub b: Buddy, pub from: i64, /// The two of us have not agreed yet on how much they have heard.
    pub fresh: bool, /// The secret was given by the one who introduced us: it is changed for one of our own at once.
    pub given: bool, /// Which side I was on with the secret before.
    pub was: bool, /// I have removed them. Their name stays with what they said.
    pub gone: bool }
impl Pal {
    pub fn friend(&self) -> Friend { let mut s = vec![(self.b.secret, side(self.b.inviter))]; s.extend(self.b.old.map(|o| (o, side(self.was)))); Friend { secrets: s, who: Some(self.b.who) } }
    /// A new place to meet. The one before is still looked at, for a while.
    pub fn move_to(&mut self, s: Secret, first: bool) { self.b.old = Some(self.b.secret); self.was = self.b.inviter; self.b.secret = s; self.b.inviter = first }
}
fn side(a: bool) -> Side { if a { Side::A } else { Side::B } }
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Self_ { pub seed: Secret, pub name: String, /// How it was when there was only one friend.
    pub buddy: Option<Buddy>, pub color: u8, pub pals: Vec<Pal>, /// Who I still have to introduce to whom.
    pub intros: Vec<Intro> }
/// Tell `to` about `who`: they meet with this secret, and change it for one of their own at once.
#[derive(Clone, Serialize, Deserialize, Debug)] pub struct Intro { pub to: Public, pub who: Public, pub secret: Secret, pub first: bool }
#[derive(Deserialize)] struct Old { seed: Secret, name: String, buddy: Option<Buddy>, color: u8 }
impl Self_ { pub fn pal(&self, w: &Public) -> Option<&Pal> { self.pals.iter().find(|p| p.b.who == *w && !p.gone) } pub fn pal_mut(&mut self, w: &Public) -> Option<&mut Pal> { self.pals.iter_mut().find(|p| p.b.who == *w && !p.gone) } pub fn here(&self) -> impl Iterator<Item = &Pal> { self.pals.iter().filter(|p| !p.gone) } }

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

    pub fn me(&self) -> Result<Self_> { match fs::read(self.dir.join("me")) { Ok(b) => { let b = self.unseal("me", &b)?; if let Ok(m) = postcard::from_bytes(&b) { return Ok(m) } let o: Old = postcard::from_bytes(&b)?; Ok(Self_ { seed: o.seed, name: o.name, color: o.color, pals: o.buddy.into_iter().map(|b| (b.inviter, b)).map(|(b_inviter, b)| Pal { b, from: 0, fresh: false, given: false, was: b_inviter, gone: false }).collect(), ..Default::default() }) } Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()), Err(_) => { let m = Self_ { seed: *Me::new().seed(), ..Default::default() }; self.save(&m)?; Ok(m) } } }
    pub fn save(&self, m: &Self_) -> Result<()> { write(&self.dir.join("me"), &self.seal("me", &postcard::to_allocvec(m)?)) }

    /// Who has an Alcove that knows private messages.
    pub fn able(&self) -> Vec<Public> { fs::read(self.dir.join("able")).ok().and_then(|b| self.unseal("able", &b).ok()).and_then(|b| postcard::from_bytes(&b).ok()).unwrap_or_default() }
    pub fn keep_able(&self, v: &Vec<Public>) -> Result<()> { write(&self.dir.join("able"), &self.seal("able", &postcard::to_allocvec(v)?)) }
    /// The picture of somebody, or of me. Empty when there is none.
    fn look_at(&self, w: Option<&Public>) -> (PathBuf, String) { let n = format!("look-{}", w.map_or("me".into(), |w| crate::update::hex(w))); (self.dir.join(&n), n) }
    pub fn look(&self, w: Option<&Public>) -> Vec<u8> { let (p, n) = self.look_at(w); fs::read(p).ok().and_then(|b| self.unseal(&n, &b).ok()).unwrap_or_default() }
    pub fn keep_look(&self, w: Option<&Public>, b: &[u8]) -> Result<()> { let (p, n) = self.look_at(w); if b.is_empty() { let _ = fs::remove_file(p); return Ok(()) } write(&p, &self.seal(&n, b)) }

    /// A code that is waiting for its friend, so that it still works after a restart. The bool: did we make it?
    /// A test friend is about to come: the code that waits for a real one is put away. The file also says, after a crash, that there was one.
    pub fn aside(&self) -> Result<()> { let p = self.dir.join("code"); write(&self.dir.join("trying"), &fs::read(&p).unwrap_or_default())?; let _ = fs::remove_file(p); Ok(()) }
    /// ... and is back again. False: nothing was put away.
    pub fn back(&self) -> Result<bool> { let p = self.dir.join("trying"); let Ok(b) = fs::read(&p) else { return Ok(false) }; if !b.is_empty() { write(&self.dir.join("code"), &b)? } fs::remove_file(p)?; Ok(true) }
    pub fn tried(&self) -> bool { self.dir.join("trying").exists() }
    pub fn code(&self) -> Option<(Code, bool)> { let b = self.unseal("code", &fs::read(self.dir.join("code")).ok()?).ok()?; let (s, made): (String, bool) = postcard::from_bytes(&b).ok()?; Some((Code::read(&s)?, made)) }
    pub fn keep_code(&self, c: Option<&(Code, bool)>) -> Result<()> { let p = self.dir.join("code"); match c { Some((c, made)) => write(&p, &self.seal("code", &postcard::to_allocvec(&(c.to_string(), made))?)), None => { let _ = fs::remove_file(p); Ok(()) } } }

    fn log(&self) -> PathBuf { self.dir.join("talk2") }
    fn line(&self, i: u64, who: Option<Public>, o: &Op) -> Result<Vec<u8>> { let c = self.seal(&format!("talk2 {i}"), &postcard::to_allocvec(&(who, o))?); let mut v = (c.len() as u32).to_le_bytes().to_vec(); v.extend(c); Ok(v) }
    /// Reads everything. A last line that was cut off when the power went is left out, and the rest is fine.
    pub fn talk(&self) -> Result<Talk> {
        if !self.log().exists() && self.dir.join("talk").exists() { return self.old_talk() }
        let mut t = Talk::default(); let b = match fs::read(self.log()) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()), b => b.unwrap_or_default() }; let (mut r, mut i) = (&b[..], 0u64);
        while let Some((n, rest)) = r.split_at_checked(4) { let Some((c, rest)) = rest.split_at_checked(u32::from_le_bytes(n.try_into()?) as usize) else { break }; let Ok(x) = self.unseal(&format!("talk2 {i}"), c) else { if i == 0 { return Err("the history cannot be opened with this key".into()) } break }; let (who, op): (Option<Public>, Op) = postcard::from_bytes(&x)?; t.add(who, op); r = rest; i += 1 }
        if !r.is_empty() { fs::copy(self.log(), self.dir.join("talk2.damaged"))?; self.rewrite(&t)? } Ok(t)
    }
    /// From the time when there was only one friend. The old file goes away once the new one can be read.
    fn old_talk(&self) -> Result<Talk> {
        let who = self.me()?.pals.first().map(|p| p.b.who).unwrap_or_default(); let old = self.dir.join("talk"); let b = fs::read(&old)?; let (mut t, mut r, mut i) = (Talk::default(), &b[..], 0u64);
        while let Some((n, rest)) = r.split_at_checked(4) { let Some((c, rest)) = rest.split_at_checked(u32::from_le_bytes(n.try_into()?) as usize) else { break }; let Ok(x) = self.unseal(&format!("talk {i}"), c) else { if i == 0 { return Err("the history cannot be opened with this key".into()) } break }; let (mine, op): (bool, Op) = postcard::from_bytes(&x)?; t.add(if mine { None } else { Some(who) }, op); r = rest; i += 1 }
        self.rewrite(&t)?; if self.talk()?.msgs == t.msgs { fs::remove_file(old)? } Ok(t)
    }
    pub fn append(&self, i: u64, who: Option<Public>, o: &Op) -> Result<()> { let l = self.line(i, who, o)?; let mut f = private(fs::OpenOptions::new().append(true).create(true)).open(self.log())?; let was = f.metadata()?.len();
        #[cfg(test)] let l = if self.full.load(std::sync::atomic::Ordering::Relaxed) { let _ = f.write_all(&l[..l.len() / 2]); vec![] } else { l };
        // half a line would hide everything that is written after it
        let r = if l.is_empty() { Err(std::io::ErrorKind::StorageFull.into()) } else { f.write_all(&l).and_then(|_| f.sync_data()) }; if r.is_err() { drop(f); let _ = fs::OpenOptions::new().write(true).open(self.log()).and_then(|f| f.set_len(was)); } Ok(r?) }
    /// After something was taken back: a new file without it.
    pub fn rewrite(&self, t: &Talk) -> Result<()> { let mut v = vec![]; for (i, (w, o)) in t.all().enumerate() { v.extend(self.line(i as u64, w, o)?) } write(&self.log(), &v) }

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
        for i in 0..50 { let o = t.say(0, format!("Findable-text {i}"), None, None); s.append(i, None, &o).unwrap(); t.add(None, o); } let h = s.keep(b"Findable-picture").unwrap(); drop(s);
        let s = Store::open(d.clone(), false).await.unwrap(); assert_eq!(s.me().unwrap().name, "Findable-name"); let u = s.talk().unwrap(); assert_eq!(u.msgs, t.msgs); assert_eq!(s.file(&h).unwrap(), b"Findable-picture");
        for f in ["me".into(), "talk2".into(), format!("files/{}", s.path(&h).file_name().unwrap().to_str().unwrap())] { assert!(!String::from_utf8_lossy(&fs::read(d.join(f)).unwrap()).contains("Findable")) }
        // cut in the middle of the last line: everything before it survives
        let b = fs::read(d.join("talk2")).unwrap(); fs::write(d.join("talk2"), &b[..b.len() - 7]).unwrap(); assert_eq!(s.talk().unwrap().msgs.len(), 49); assert_eq!(s.talk().unwrap().msgs.len(), 49);
        // taken back: gone from the disk as well
        let mut t = s.talk().unwrap(); let id = t.msgs[3].id; t.add(None, Op::Delete { id }); s.rewrite(&t).unwrap(); assert_eq!(s.talk().unwrap().msgs.len(), 48); s.tidy(&t); assert!(!s.has(&h));
        // another key opens nothing, and destroys nothing
        fs::write(d.join("key"), [9; 32]).unwrap(); let w = Store::open(d.clone(), false).await.unwrap(); assert!(w.me().is_err() && w.talk().is_err()); fs::remove_file(d.join("key")).unwrap(); assert!(Store::open(d.clone(), false).await.is_err()); fs::remove_dir_all(d).unwrap();
    }
    #[tokio::test] async fn a_full_disk_does_not_hurt_what_comes_after() {
        // half a line got onto the disk before it was full
        let d = dir(); let s = Store::open(d.clone(), false).await.unwrap(); let mut t = Talk::default(); let say = |s: &Store, t: &mut Talk, x: &str| { let o = t.say(0, x.into(), None, None); let i = t.mine.len() as u64; let r = s.append(i, None, &o); t.add(None, o); r };
        say(&s, &mut t, "one").unwrap(); let good = fs::read(d.join("talk2")).unwrap().len(); s.full.store(true, std::sync::atomic::Ordering::Relaxed); assert!(say(&s, &mut t, "two").is_err()); assert_eq!(fs::read(d.join("talk2")).unwrap().len(), good, "a half line was left behind"); s.full.store(false, std::sync::atomic::Ordering::Relaxed); fs::remove_dir_all(d).unwrap();
    }
    #[cfg(unix)] /// A keyring or a disk that cannot be read for a moment must never cost somebody who they are.
    #[tokio::test] async fn who_you_are_is_never_replaced() {
        let d = dir(); let s = Store::open(d.clone(), false).await.unwrap(); let m = s.me().unwrap(); fs::set_permissions(d.join("me"), fs::Permissions::from_mode(0)).unwrap(); assert!(s.me().is_err()); fs::set_permissions(d.join("me"), fs::Permissions::from_mode(0o600)).unwrap(); assert_eq!(s.me().unwrap().seed, m.seed); fs::remove_dir_all(d).unwrap();
    }
    #[tokio::test] async fn the_time_with_one_friend_comes_along() {
        #[derive(Serialize)] struct Was { seed: Secret, name: String, buddy: Option<Buddy>, color: u8 }
        let d = dir(); let s = Store::open(d.clone(), false).await.unwrap(); let b = Buddy { who: [5; 32], name: "Bo".into(), secret: [6; 32], old: None, inviter: true, compared: true }; write(&d.join("me"), &s.seal("me", &postcard::to_allocvec(&Was { seed: [1; 32], name: "Anna".into(), buddy: Some(b), color: 3 }).unwrap())).unwrap();
        let say = |id, x: &str| Op::Say { id, room: 0, at: id as u64, text: x.into(), answers: None, file: None }; let mut v = vec![]; for (i, x) in [(true, say(1, "hey")), (false, say(2, "hi")), (true, Op::Like { id: 2, emoji: "👍".into(), on: true })].iter().enumerate() { let c = s.seal(&format!("talk {i}"), &postcard::to_allocvec(x).unwrap()); v.extend((c.len() as u32).to_le_bytes()); v.extend(c) } write(&d.join("talk"), &v).unwrap();
        for _ in 0..2 { let m = s.me().unwrap(); assert_eq!((m.name.as_str(), m.color, m.pals.len(), m.pals[0].b.name.as_str(), m.pals[0].b.compared), ("Anna", 3, 1, "Bo", true)); let t = s.talk().unwrap(); assert_eq!(t.msgs.iter().map(|m| (m.text.as_str(), m.who)).collect::<Vec<_>>(), [("hey", None), ("hi", Some([5; 32]))]); assert!(t.msgs[1].likes[0].1); s.save(&m).unwrap(); } assert!(!d.join("talk").exists()); fs::remove_dir_all(d).unwrap();
    }
}
