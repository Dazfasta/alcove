//! Which programs can be heard in a stream, also the ones that are quiet right now. The sound system only knows a program
//! while it has a sound open, and a browser closes its sound twenty seconds after you press pause. So the list is made of
//! what plays, and of what runs and usually plays. Looked at only while the sheet is open, and nothing of it is kept or sent.
use crate::sound::App;
use std::{collections::{BTreeMap, HashMap}, fs, os::unix::fs::MetadataExt, path::{Path, PathBuf}};

/// One line in the list, and how its sound is recognised when it comes.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Program { pub name: String, names: Vec<String>, files: Vec<String> }
impl Program { pub fn is(&self, a: &App) -> bool { self.names.contains(&a.name) || !a.file.is_empty() && self.files.contains(&a.file) } }

/// Files that many different programs run on say nothing about which program it is.
fn shared(file: &str) -> bool { let f = file.to_lowercase(); ["wine", "electron", "python", "java", "node", "sh", "bash", "env", "bwrap", "flatpak"].iter().any(|s| f.strip_prefix(s).is_some_and(|r| r.is_empty() || r.starts_with(|c: char| !c.is_alphabetic()) || *s == "wine")) }
/// Never worth a line of their own.
fn never(name: &str) -> bool { let n = name.to_lowercase(); shared(&n) || ["alcove", "gnome-shell", "speech-dispatcher", "org.gnome.volumecontrol", "sdl application", "xdg-"].iter().any(|s| n.starts_with(s)) }
/// "FarCry5.exe" and "Far Cry 5" are the same program.
fn plain(s: &str) -> String { let l = s.to_lowercase(); l.strip_suffix(".exe").unwrap_or(&l).chars().filter(|c| c.is_alphanumeric()).collect() }
fn base(p: &str) -> String { p.rsplit(['/', '\\']).next().unwrap_or("").to_string() }

/// Everything that has played on this computer, by the name the sound system knows it by. WirePlumber keeps it to remember how loud it was.
fn heard(kept: &str) -> Vec<String> {
    let mut v: Vec<String> = kept.lines().filter_map(|l| l.strip_prefix("Output/Audio:application.name:")?.split_once('=')).map(|(n, _)| { let mut o = String::new(); let mut c = n.chars(); while let Some(x) = c.next() { if x != '\\' { o.push(x); continue } o.push(match c.next() { Some('s') => ' ', Some('e') => '=', Some('o') => '[', Some('c') => ']', Some(y) => y, None => '\\' }) } o }).filter(|n| !never(n)).collect(); v.sort(); v.dedup(); v
}
/// What a process is called: the file it runs, the .exe of a Windows program, or the folder of an app that runs on a shared Electron.
fn file_of(args: &[&str], exe: Option<&Path>) -> Option<(String, bool)> {
    let first = *args.first()?; if first.to_ascii_lowercase().ends_with(".exe") { return (!first.to_lowercase().contains("\\windows\\")).then(|| (base(first), true)) }
    let f = exe.and_then(|e| e.file_name()).map(|f| f.to_string_lossy().trim_end_matches(" (deleted)").to_string()).unwrap_or_else(|| base(first));
    if f.starts_with("electron") { let a = args.get(1)?; let n = a.split('/').filter(|x| !x.is_empty() && !["app", "app.asar", "resources", "dist"].contains(x)).next_back()?; return Some((n.trim_end_matches(".asar").to_string(), false)) } Some((f, false))
}
fn running() -> BTreeMap<String, (String, bool)> {
    let me = unsafe { getuid() }; let mut v = BTreeMap::new();
    for e in fs::read_dir("/proc").into_iter().flatten().flatten() {
        if !e.file_name().to_string_lossy().starts_with(|c: char| c.is_ascii_digit()) || e.metadata().map_or(true, |m| m.uid() != me) { continue }
        let c = fs::read(e.path().join("cmdline")).unwrap_or_default(); let a: Vec<&str> = c.split(|b| *b == 0).filter_map(|x| std::str::from_utf8(x).ok()).filter(|x| !x.is_empty()).collect();
        if let Some((f, exe)) = file_of(&a, fs::read_link(e.path().join("exe")).ok().as_deref()) && !never(&f) { v.insert(plain(&f), (f, exe)); }
    } v
}
unsafe extern "C" { fn getuid() -> u32; }
/// What an entry of the app menu is called and which file it starts, if it is of the kind that makes a sound.
fn entry(text: &str) -> Option<(String, String)> {
    let t = text.split("\n[Desktop Action").next()?; let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(str::trim).unwrap_or("");
    if get("NoDisplay") == "true" || !get("Categories").split(';').any(|c| ["Audio", "Video", "AudioVideo", "Player", "Music", "TV", "Game", "WebBrowser", "InstantMessaging", "Emulator"].contains(&c)) { return None }
    let file = base(get("Exec").split(' ').find(|w| *w != "env" && !w.contains('='))?.trim_matches('"')); (!get("Name").is_empty() && !never(&file)).then(|| (get("Name").to_string(), file))
}
fn menu() -> Vec<(String, String)> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()); let mine = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share")); let all = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut v = HashMap::new(); for d in std::iter::once(mine).chain(all.split(':').map(PathBuf::from)) { for e in fs::read_dir(d.join("applications")).into_iter().flatten().flatten() { let n = e.file_name(); if Path::new(&n).extension().is_some_and(|x| x == "desktop") && !v.contains_key(&n) { let t = fs::read_to_string(e.path()).unwrap_or_default(); v.insert(n, entry(&t)); } } } v.into_values().flatten().collect()
}
/// What plays comes with the names it plays under; what is quiet with every name it is likely to use.
fn list(live: &[App], heard: Vec<String>, runs: &BTreeMap<String, (String, bool)>, menu: Vec<(String, String)>) -> Vec<Program> {
    let mut out: Vec<Program> = vec![]; let mut whose: Vec<u32> = vec![];
    for a in live {
        // one program may play under two names, "FarCry5.exe" and "Far Cry 5"
        if let Some(i) = out.iter().zip(&whose).position(|(p, w)| p.names.contains(&a.name) || a.pid > 0 && *w == a.pid) { let p = &mut out[i]; if !p.names.contains(&a.name) { if p.name.to_lowercase().ends_with(".exe") { p.name = a.name.clone() } p.names.push(a.name.clone()) } continue }
        out.push(Program { name: a.name.clone(), names: vec![a.name.clone()], files: if shared(&a.file) { vec![] } else { vec![a.file.clone()].into_iter().filter(|f| !f.is_empty()).collect() } }); whose.push(a.pid);
    }
    let of = |n: &str| { let k = plain(n); if runs.contains_key(&k) { Some(k) } else if k.len() > 3 { runs.range(k.clone()..).next().filter(|(r, _)| r.starts_with(&k)).map(|(r, _)| r.clone()) } else { None } };
    let mut quiet: BTreeMap<String, Vec<String>> = BTreeMap::new(); for n in heard { if let Some(k) = of(&n) { quiet.entry(k).or_default().push(n) } } for (n, f) in menu { let k = plain(&f); if runs.contains_key(&k) && !quiet.contains_key(&k) { quiet.insert(k, vec![n]); } }
    for (k, mut names) in quiet {
        let (file, exe) = &runs[&k]; if out.iter().any(|p| p.files.contains(file) || p.names.iter().any(|n| plain(n) == k || names.contains(n))) { continue }
        let name = names.iter().find(|n| !n.to_lowercase().ends_with(".exe")).unwrap_or(&names[0]).clone(); if !names.contains(file) { names.push(file.clone()) } out.push(Program { name, names, files: if *exe { vec![] } else { vec![file.clone()] } });
    }
    out.retain(|p| !never(&p.name)); out.sort_by_key(|p| p.name.to_lowercase()); out.dedup_by(|a, b| a.name == b.name); out
}
/// Takes a moment: not for the thread of the window.
pub fn all() -> Vec<Program> {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    list(&crate::sound::apps(), heard(&fs::read_to_string(state.join("wireplumber/stream-properties")).unwrap_or_default()), &running(), menu())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn runs(v: &[(&str, bool)]) -> BTreeMap<String, (String, bool)> { v.iter().map(|(f, e)| (plain(f), (f.to_string(), *e))).collect() }
    fn names(v: &[Program]) -> Vec<&str> { v.iter().map(|p| p.name.as_str()).collect() }
    #[test] fn quiet_programs_are_in_the_list() {
        let h = heard("[stream-properties]\nOutput/Audio:application.name:Far\\sCry\\s5={\"volume\":1}\nOutput/Audio:application.name:FarCry5.exe={}\nInput/Audio:application.name:Mic\\sApp={}\nOutput/Audio:application.name:Element={}\nOutput/Audio:application.name:Gone={}\nOutput/Audio:application.name:speech-dispatcher-dummy={}\n"); assert_eq!(h, ["Element", "Far Cry 5", "FarCry5.exe", "Gone"]);
        let r = runs(&[("FarCry5.exe", true), ("element-desktop", false), ("chromium", false), ("bash", false)]); let m = vec![("Chromium".to_string(), "chromium".to_string()), ("Not Running".into(), "nr".into())];
        let v = list(&[], h.clone(), &r, m.clone()); assert_eq!(names(&v), ["Chromium", "Element", "Far Cry 5"]);
        let a = |name: &str, file: &str, pid| App::test(name, file, pid); assert!(v[2].is(&a("FarCry5.exe", "wine64-preloader", 7)) && v[2].is(&a("Far Cry 5", "", 0)) && !v[2].is(&a("Other.exe", "wine64-preloader", 8))); assert!(v[0].is(&a("Whatever it says", "chromium", 9)));
        // what plays is there once, under one name, and what is quiet stays
        let v = list(&[a("FarCry5.exe", "wine64-preloader", 7), a("Far Cry 5", "wine64-preloader", 7), a("Chromium", "chromium", 9), a("Radio", "radio", 3)], h, &r, m); assert_eq!(names(&v), ["Chromium", "Element", "Far Cry 5", "Radio"]);
    }
    #[test] fn what_a_process_is_called() {
        let f = |a: &[&str], e: Option<&str>| file_of(a, e.map(Path::new)).map(|x| x.0); assert_eq!(f(&["Z:\\g\\Cool\\cool.exe"], Some("/usr/bin/wine64-preloader")).as_deref(), Some("cool.exe")); assert_eq!(f(&["C:\\windows\\system32\\services.exe"], None), None); assert_eq!(f(&["/usr/lib/electron43/electron", "/usr/lib/element/app.asar"], Some("/usr/lib/electron43/electron")).as_deref(), Some("element")); assert_eq!(f(&["spotify"], Some("/x/spotify (deleted)")).as_deref(), Some("spotify"));
        assert!(shared("wine64-preloader") && shared("python3.14") && shared("electron43") && !shared("shotcut") && !shared("javelin") && !shared("nodeplayer"));
        let e = |c: &str| entry(&format!("[Desktop Entry]\nName=Tune\nExec=env A=1 /usr/bin/tune %U\nCategories={c}\n[Desktop Action x]\nExec=other\n")); assert_eq!(e("AudioVideo;Player;"), Some(("Tune".into(), "tune".into()))); assert_eq!(e("System;"), None);
    }
    #[test] #[ignore] fn how_dear() { let t = std::time::Instant::now(); let v = all(); println!("{:?} {:?}", t.elapsed(), names(&v)); }
}
