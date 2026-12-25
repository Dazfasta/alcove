//! New versions of Alcove. A small signed note beside every release says what the newest one is called and what its files
//! must look like. The key that signs is not on GitHub, so whoever gets in there still cannot send anybody a false Alcove.
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use std::{fs, path::{Path, PathBuf}, process::Command, sync::Mutex, sync::atomic::{AtomicU32, Ordering}, time::Duration};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const FROM: &str = "https://github.com/Dazfasta/alcove/releases";
const KEY: &str = "ec97df1e0ebf6fb33f4ebf077bf6b0018a4edef9322acdc9bf14129409ad46ab";
const HEAD: &str = "alcove-update 1";
#[cfg(windows)] const MINE: &str = "windows"; #[cfg(not(windows))] const MINE: &str = "linux";
const MOST: u64 = 600 << 20;

#[derive(Clone, Debug, PartialEq)]
struct Fresh { version: String, file: String, size: u64, hash: String }
static FOUND: Mutex<Option<Fresh>> = Mutex::new(None); static DONE: AtomicU32 = AtomicU32::new(0);

pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Option<Vec<u8>> { if !s.len().is_multiple_of(2) || !s.is_ascii() { return None } (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()).collect() }
fn number(s: &str) -> Option<[u32; 3]> { let v: Option<Vec<u32>> = s.split('.').map(|x| x.parse().ok()).collect(); v?.try_into().ok() }

/// What the note is signed over, for the one who makes a release: (linux or windows, name, size, hash).
pub fn note(version: &str, files: &[(&str, &str, u64, String)]) -> String { let mut s = format!("{HEAD}\nversion {version}\n"); for (w, n, z, h) in files { s += &format!("{w} {n} {z} {h}\n") } s }
/// Reads the note. Nothing in it is believed before the signature is right.
fn read(all: &str, key: &str, mine: &str) -> Option<Fresh> {
    let (body, sign) = all.trim_end().rsplit_once("\nsign ")?; let body = format!("{body}\n"); UnparsedPublicKey::new(&ED25519, unhex(key)?).verify(body.as_bytes(), &unhex(sign)?).ok()?;
    let mut l = body.lines(); if l.next()? != HEAD { return None } let version = l.next()?.strip_prefix("version ")?.to_string(); number(&version)?;
    let f: Vec<&str> = l.map(|l| l.split(' ').collect::<Vec<_>>()).find(|f| f.len() == 4 && f[0] == mine)?.split_off(1); let size = f[1].parse().ok()?;
    if size > MOST || !f[0].bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) || f[0].starts_with('.') { return None } Some(Fresh { version, file: f[0].into(), size, hash: f[2].into() })
}
/// ALCOVE_UPDATE: another place to look, for tests. The signature has to be right there too.
fn place() -> (String, bool) { match std::env::var("ALCOVE_UPDATE") { Ok(s) => (s, false), _ => (FROM.into(), true) } }
/// Fetches with the curl that comes with Windows and nearly every Linux, or with wget.
fn get(url: &str, to: &Path, most: u64, secret: bool, watch: impl Fn(u64)) -> Result<(), String> {
    let mut wrong = String::from("curl"); for tool in ["curl", "wget"] {
        let _ = fs::remove_file(to); let mut c;
        if tool == "curl" { #[cfg(windows)] { c = Command::new(PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\curl.exe")); } #[cfg(not(windows))] { c = Command::new("curl"); }
            c.args(["-q", "-fsSL", "--connect-timeout", "20", "--speed-limit", "10", "--speed-time", "60", "--retry", "2", "--max-filesize", &most.to_string()]); if secret { c.args(["--proto", "=https", "--proto-redir", "=https"]); } c.arg("-o").arg(to).arg(url);
        } else { if cfg!(windows) { break } c = Command::new("wget"); c.args(["-q", "--timeout=30", "--tries=2"]); if secret { c.arg("--https-only"); } c.arg("-O").arg(to).arg(url); }
        #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
        let mut p = match c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() { Ok(p) => p, Err(e) => { wrong = format!("{tool}: {e}"); continue } };
        loop {
            let have = fs::metadata(to).map(|m| m.len()).unwrap_or(0); watch(have); if have > most { let _ = p.kill(); let _ = p.wait(); return Err("too big".into()) }
            match p.try_wait() { Ok(None) => std::thread::sleep(Duration::from_millis(80)), Ok(Some(s)) if s.success() => return Ok(()), Ok(Some(s)) => return Err(format!("{tool}: {s}")), Err(e) => return Err(e.to_string()) }
        }
    } Err(wrong)
}
/// Is there a newer one? Takes as long as the internet does, so not from the window's own thread. `dir` is for the note on its way.
pub fn look(dir: &Path) -> Result<Option<String>, String> {
    let (from, secret) = place(); fs::create_dir_all(dir).map_err(|e| e.to_string())?; let f = dir.join("update.txt"); get(&format!("{from}/latest/download/update.txt"), &f, 8192, secret, |_| ())?;
    let s = fs::read_to_string(&f).map_err(|e| e.to_string()); let _ = fs::remove_file(&f); let _ = fs::remove_dir(dir); let x = read(&s?, KEY, MINE).ok_or("the note is not signed by Alcove")?;
    let new = number(&x.version) > number(VERSION); let v = new.then(|| x.version.clone()); *FOUND.lock().unwrap() = new.then_some(x); Ok(v)
}
/// How much of it has arrived, in percent.
pub fn percent() -> u32 { DONE.load(Ordering::Relaxed) }
/// Fetches the one that `look` found. What comes back is exactly the file that was signed.
pub fn fetch(dir: &Path) -> Result<PathBuf, String> {
    let x = FOUND.lock().unwrap().clone().ok_or("nothing new")?; let (from, secret) = place(); fs::create_dir_all(dir).map_err(|e| e.to_string())?; let f = dir.join(&x.file); DONE.store(0, Ordering::Relaxed);
    get(&format!("{from}/download/v{}/{}", x.version, x.file), &f, x.size, secret, |n| DONE.store((n * 100 / x.size.max(1)).min(100) as u32, Ordering::Relaxed))?;
    let mut h = blake3::Hasher::new(); let ok = fs::File::open(&f).and_then(|mut r| std::io::copy(&mut r, &mut h)).is_ok_and(|n| n == x.size) && hex(h.finalize().as_bytes()) == x.hash; if ok { DONE.store(100, Ordering::Relaxed); Ok(f) } else { let _ = fs::remove_file(&f); Err("the file is not the one that was signed".into()) }
}

#[cfg(test)]
mod tests {
    use super::*; use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
    #[test] fn only_what_is_signed_is_believed() {
        let k = Ed25519KeyPair::generate().unwrap(); let key = hex(k.public_key().as_ref()); let n = note("1.2.3", &[("linux", "a.tar.gz", 7, "ab".into()), ("windows", "A.zip", 9, "cd".into())]); let s = format!("{n}sign {}\n", hex(k.sign(n.as_bytes()).as_ref()));
        assert_eq!(read(&s, &key, "windows"), Some(Fresh { version: "1.2.3".into(), file: "A.zip".into(), size: 9, hash: "cd".into() })); assert_eq!(read(&s, &key, "linux").unwrap().file, "a.tar.gz"); assert!(read(&s, &key, "mac").is_none());
        for bad in [s.replace("1.2.3", "9.9.9"), s.replace("cd", "ce"), n.clone(), String::new(), s.replace("sign ", "sign zz")] { assert!(read(&bad, &key, "windows").is_none()) }
        let other = Ed25519KeyPair::generate().unwrap(); assert!(read(&s, &hex(other.public_key().as_ref()), "windows").is_none()); let n = note("1.2.3", &[("linux", "../a", 7, "ab".into())]); assert!(read(&format!("{n}sign {}\n", hex(k.sign(n.as_bytes()).as_ref())), &key, "linux").is_none());
    }
    #[test] fn later_is_newer() { assert!(number("0.0.10") > number("0.0.9") && number("0.1.0") > number("0.0.99") && number("1.x").is_none() && number(VERSION).is_some()) }
    #[test] fn the_key_is_a_key() { assert_eq!(unhex(KEY).unwrap().len(), 32) }
}
