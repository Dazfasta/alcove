//! Is a game running? Then one button is enough to stream it. Looked at every few seconds, only while somebody can see it:
//! one short file per process, nothing more, and nothing of it leaves this computer.
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

#[derive(Clone, PartialEq)]
pub struct Game { pub id: String, pub name: String, pub icon: Option<PathBuf>, pub pid: u32 }

fn home() -> PathBuf { PathBuf::from(std::env::var_os("HOME").unwrap_or_default()) }
fn steam() -> PathBuf { let h = home(); [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"].iter().map(|p| h.join(p)).find(|p| p.join("steamapps").is_dir()).unwrap_or_else(|| h.join(".local/share/Steam")) }
/// The value of `"key"  "value"` in Steam's own little files.
fn value(text: &str, key: &str) -> Option<String> { text.lines().find_map(|l| l.trim().strip_prefix(&format!("\"{key}\"")).map(|v| v.trim().trim_matches('"').to_string())) }
/// What Steam calls it. None: not installed as a game of Steam's, or one of its own tools.
fn steam_name(steam: &Path, id: &str) -> Option<String> {
    let folders = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default(); let libs = folders.lines().filter_map(|l| l.trim().strip_prefix("\"path\"").map(|p| PathBuf::from(p.trim().trim_matches('"'))));
    std::iter::once(steam.to_path_buf()).chain(libs).find_map(|l| value(&fs::read_to_string(l.join(format!("steamapps/appmanifest_{id}.acf"))).ok()?, "name")).filter(|n| !n.starts_with("Proton") && !n.starts_with("Steam"))
}
/// The small square icon Steam keeps for its library.
fn steam_icon(steam: &Path, id: &str) -> Option<PathBuf> {
    let small = |p: &Path| p.file_stem().is_some_and(|s| s.len() == 40) && p.extension().is_some_and(|e| e == "jpg" || e == "png");
    fs::read_dir(steam.join("appcache/librarycache").join(id)).ok()?.flatten().map(|e| e.path()).find(|p| small(p)).or_else(|| hicolor(&format!("steam_icon_{id}")))
}
fn hicolor(name: &str) -> Option<PathBuf> { ["256x256", "128x128", "64x64", "48x48"].iter().map(|s| home().join(format!(".local/share/icons/hicolor/{s}/apps/{name}.png"))).find(|p| p.is_file()) }
fn slug(name: &str) -> String { name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-") }

/// What one process says it is, if it is the one that looks after a game.
fn read(steam: &Path, pid: u32, args: &[&str]) -> Option<Game> {
    let first = *args.first()?;
    if let Some(name) = first.strip_prefix("lutris-wrapper: ") { let name = name.trim().to_string(); return Some(Game { id: format!("lutris:{}", slug(&name)), icon: hicolor(&format!("lutris_{}", slug(&name))), name, pid }) }
    if !args.contains(&"SteamLaunch") { return None }
    let id = args.iter().find_map(|a| a.strip_prefix("AppId="))?;
    // a game that was added by hand has no manifest: the file that is started gives it its name
    let name = steam_name(steam, id).or_else(|| (id.len() > 8 || id == "0").then(|| args.iter().rev().find(|a| a.to_lowercase().ends_with(".exe")).and_then(|a| Path::new(a).file_stem()).map(|s| s.to_string_lossy().into_owned())).flatten())?;
    Some(Game { id: format!("steam:{id}"), icon: steam_icon(steam, id), name, pid })
}
/// The newest game that runs.
pub fn running(known: &mut HashMap<u32, Option<Game>>) -> Option<Game> {
    #[cfg(feature = "film")] if let Ok(t) = std::env::var("ALCOVE_GAME") { let p: Vec<&str> = t.split('|').collect(); return Path::new(p[0]).exists().then(|| Game { id: "test:one".into(), name: p[1].into(), icon: p.get(2).map(PathBuf::from), pid: std::process::id() }) }
    let st = steam(); let mut now = HashMap::new(); let mut found: Option<Game> = None;
    for e in fs::read_dir("/proc").ok()?.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
        let mut later = false; let g = known.remove(&pid).unwrap_or_else(|| { let c = fs::read(e.path().join("cmdline")).unwrap_or_default(); let a: Vec<&str> = c.split(|b| *b == 0).filter_map(|x| std::str::from_utf8(x).ok()).filter(|x| !x.is_empty()).collect();
            // Lutris names its process a moment after it starts: look again next time
            later = a.iter().any(|x| x.ends_with("lutris-wrapper")); read(&st, pid, &a) });
        if let Some(g) = &g && found.as_ref().is_none_or(|f| g.pid > f.pid) { found = Some(g.clone()) }
        if !later { now.insert(pid, g); }
    }
    *known = now; found
}
/// The game and everything it has started.
pub fn family(game: u32) -> Vec<u32> { fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str().and_then(|s| s.parse::<u32>().ok())).filter(|p| within(*p, game)).collect() }
/// Is `pid` the game, or something the game started?
pub fn within(mut pid: u32, game: u32) -> bool {
    for _ in 0..32 { if pid == game { return true } if pid <= 1 { return false } let s = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default(); pid = s.rsplit_once(") ").and_then(|x| x.1.split(' ').nth(1)).and_then(|p| p.parse().ok()).unwrap_or(0) }
    false
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_games_are_games() {
        let s = Path::new("/nowhere"); let g = read(s, 7, &["lutris-wrapper: God of War", "x"]).unwrap(); assert_eq!((g.id.as_str(), g.name.as_str()), ("lutris:god-of-war", "God of War"));
        let g = read(s, 8, &["reaper", "SteamLaunch", "AppId=3141592653", "--", "proton", "run", "/x/Forza Horizon.exe"]).unwrap(); assert_eq!(g.name, "Forza Horizon");
        assert!(read(s, 9, &["reaper", "SteamLaunch", "AppId=1070560"]).is_none() && read(s, 10, &["bash"]).is_none() && read(s, 11, &[]).is_none());
        assert!(within(std::process::id(), std::process::id()) && within(std::process::id(), 1));
    }
}
#[cfg(test)]
mod cost {
    #[test] #[ignore] fn how_dear() {
        let mut k = Default::default(); let t = std::time::Instant::now(); super::running(&mut k); let first = t.elapsed(); let t = std::time::Instant::now(); for _ in 0..20 { super::running(&mut k); }
        println!("first {first:?}, then {:?}, {} processes, found {:?}", t.elapsed() / 20, k.len(), super::running(&mut k).map(|g| g.name));
    }
}
