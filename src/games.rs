//! Is a game running? Then one button is enough to stream it. Looked at every few seconds, only while somebody can see it:
//! one short file per process (for Windows programs also the list of what they have loaded), and nothing of it leaves this
//! computer. Where a game came from does not matter: Steam, Lutris, a launcher or just a folder.
use std::{collections::HashMap, fs, os::unix::fs::FileExt, path::{Path, PathBuf}};

#[derive(Clone, PartialEq)]
pub struct Game { pub id: String, pub name: String, pub icon: Option<PathBuf>, pub pid: u32 }

fn home() -> PathBuf { PathBuf::from(std::env::var_os("HOME").unwrap_or_default()) }
fn steam() -> PathBuf { let h = home(); [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"].iter().map(|p| h.join(p)).find(|p| p.join("steamapps").is_dir()).unwrap_or_else(|| h.join(".local/share/Steam")) }
/// The value of `"key"  "value"` in Steam's own little files.
fn value(text: &str, key: &str) -> Option<String> { text.lines().find_map(|l| l.trim().strip_prefix(&format!("\"{key}\"")).map(|v| v.trim().trim_matches('"').to_string())) }
/// What Steam calls it. None: not installed as a game of Steam's, or one of its own tools.
fn steam_name(steam: &Path, id: &str) -> Option<String> {
    let folders = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default(); let libs = folders.lines().filter_map(|l| l.trim().strip_prefix("\"path\"").map(|p| PathBuf::from(p.trim().trim_matches('"'))));
    std::iter::once(steam.to_path_buf()).chain(libs).find_map(|l| value(&fs::read_to_string(l.join(format!("steamapps/appmanifest_{id}.acf"))).ok()?, "name")).filter(|n| !["Proton ", "Steam Linux Runtime", "Steamworks"].iter().any(|t| n.starts_with(t)))
}
/// The small square icon Steam keeps for its library.
fn steam_icon(steam: &Path, id: &str) -> Option<PathBuf> {
    let small = |p: &Path| p.file_stem().is_some_and(|s| s.len() == 40) && p.extension().is_some_and(|e| e == "jpg" || e == "png");
    fs::read_dir(steam.join("appcache/librarycache").join(id)).ok()?.flatten().map(|e| e.path()).find(|p| small(p)).or_else(|| hicolor(&format!("steam_icon_{id}")))
}
fn hicolor(name: &str) -> Option<PathBuf> { ["256x256", "128x128", "64x64", "48x48"].iter().map(|s| home().join(format!(".local/share/icons/hicolor/{s}/apps/{name}.png"))).find(|p| p.is_file()) }
fn slug(name: &str) -> String { name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-") }

/// The icon inside a Windows program, saved as a picture file of its own.
fn exe_icon(exe: &Path, name: &str) -> Option<PathBuf> {
    let to = home().join(".cache/alcove/icons").join(format!("{name}.ico")); if to.is_file() { return Some(to) }
    let ico = icon_inside(&fs::File::open(exe).ok()?)?; fs::create_dir_all(to.parent()?).ok()?; fs::write(&to, ico).ok()?; Some(to)
}
fn icon_inside(f: &fs::File) -> Option<Vec<u8>> {
    let read = |at: u64, n: usize| { let mut b = vec![0; n]; f.read_exact_at(&mut b, at).ok()?; Some(b) };
    let u16at = |b: &[u8], i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?)); let u32at = |b: &[u8], i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let pe = u32at(&read(0x3c, 4)?, 0)? as u64; let head = read(pe, 24)?; if !head.starts_with(b"PE\0\0") { return None }
    let (count, long) = (u16at(&head, 6)? as usize, u16at(&head, 20)? as usize); let opt = read(pe + 24, long)?; let dirs = if u16at(&opt, 0)? == 0x20b { 112 } else { 96 }; let want = u32at(&opt, dirs + 16)?;
    let table = read(pe + 24 + long as u64, count.min(96) * 40)?;
    let (start, size, at) = table.chunks_exact(40).find_map(|s| { let (virt, size, at) = (u32at(s, 12)?, u32at(s, 16)?, u32at(s, 20)?); (want >= virt && want - virt < size).then_some((virt, size, at)) })?;
    if size > 64 << 20 { return None } let r = read(at as u64, size as usize)?; let base = (want - start) as usize;
    // the resources are a tree: kind, then number, then language
    let entries = |dir: usize| -> Option<Vec<(u32, u32)>> { let d = base + dir; let n = u16at(&r, d + 12)? as usize + u16at(&r, d + 14)? as usize; (0..n.min(512)).map(|i| Some((u32at(&r, d + 16 + i * 8)?, u32at(&r, d + 20 + i * 8)?))).collect() };
    let sub = |e: u32| (e & 0x8000_0000 != 0).then_some((e & 0x7fff_ffff) as usize);
    let data = |kind: u32, id: Option<u32>| -> Option<&[u8]> {
        let names = entries(sub(entries(0)?.into_iter().find(|e| e.0 == kind)?.1)?)?; let name = match id { Some(id) => names.into_iter().find(|e| e.0 == id)?, None => *names.first()? };
        let leaf = base + entries(sub(name.1)?)?.first()?.1 as usize; let (rva, n) = (u32at(&r, leaf)?, u32at(&r, leaf + 4)? as usize); let from = rva.checked_sub(start)? as usize; r.get(from..from.checked_add(n)?)
    };
    let group = data(14, None)?; let n = u16at(group, 4)? as usize;
    let one = (0..n).filter_map(|i| group.get(6 + i * 14..20 + i * 14)).max_by_key(|e| (if e[0] == 0 { 256 } else { e[0] as u32 }, u16at(e, 6)))?;
    let pic = data(3, Some(u16at(one, 12)? as u32))?;
    let mut ico = vec![0, 0, 1, 0, 1, 0]; ico.extend_from_slice(&one[..8]); ico.extend((pic.len() as u32).to_le_bytes()); ico.extend(22u32.to_le_bytes()); ico.extend_from_slice(pic); Some(ico)
}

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
/// Programs that start games, or live beside them. They are never the game.
const BESIDE: [&str; 38] = ["launcher", "helper", "crashre", "crashpad", "crashhand", "crashdump", "crashsend", "setup", "unins", "install", "redist", "updat", "report", "service", "anticheat", "overlay", "battle.net", "battle net", "epicgames", "epic games", "eadesktop", "ea app", "ea-app", "ubisoft", "galaxyclient", "gog galaxy", "rockstar", "socialclub", "winedevice", "plugplay", "rpcss", "conhost", "wineboot", "tabtip", "xalia", "cefprocess", "webview", "unitycrash"];
/// The same, but only as the whole name: "Crash Bandicoot" and "SteamWorld Dig" are games.
const ITSELF: [&str; 11] = ["steam", "agent", "upc", "explorer", "crash", "galaxy", "cmd", "start", "reg", "svchost", "services"];
fn beside(name: &str) -> bool { let n = name.to_lowercase(); BESIDE.iter().any(|b| n.contains(b)) || ITSELF.contains(&n.strip_suffix(".exe").unwrap_or(&n)) }
/// A process that was looked at. What is no game yet is looked at again for a while: a script turns into the game it starts,
/// and Lutris and Wine give their processes the right name only a moment later.
pub struct Seen { since: std::time::Instant, sure: bool, game: Option<Game> }
/// The folder a game lies in says its name better than the file does: ".../Some Game/bin/x64/game.exe" is "Some Game".
fn folder_name(exe: &Path) -> Option<String> {
    let stem = exe.file_stem()?.to_string_lossy().into_owned(); let mut up: Vec<String> = exe.parent()?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    while let Some(d) = up.pop() {
        let l = d.to_lowercase();
        if l == "binaries" { up.pop(); continue } // Unreal: Game/Project/Binaries/Win64
        if ["bin", "bin64", "bin32", "win64", "win32", "x64", "x86", "retail", "_retail_", "game", "shipping", "release", "dx11", "dx12", "wingdk"].contains(&l.as_str()) { continue }
        if ["/", "drive_c", "games", "game files", "program files", "program files (x86)", "epic games", "gog games", "xboxgames", "common", "steamapps", "downloads", "desktop", "documents"].contains(&l.as_str()) { break }
        // "Some Game [FitGirl Repack]" is called "Some Game"
        let clean = d.split(['[', '(']).next().unwrap_or("").replace(['_', '.'], " ").trim().to_string(); if !clean.is_empty() { return Some(clean) }
    }
    Some(stem)
}
/// A Windows program (Wine, Proton) that draws with the graphics card and is not one of the helpers: a game.
fn windows_game(args: &[&str], maps: &str) -> Option<(String, PathBuf)> {
    let first = args.first()?; if !first.to_ascii_lowercase().ends_with(".exe") || first.to_lowercase().contains("\\windows\\") { return None }
    let file = first.rsplit(['\\', '/']).next()?; if beside(&file[..file.len() - 4]) { return None }
    let paths = || maps.lines().filter_map(|l| l.find('/').map(|i| &l[i..]));
    let draws = |p: &str| { let p = p.to_ascii_lowercase(); ["/d3d8.dll", "/d3d9.dll", "/d3d10core.dll", "/d3d11.dll", "/d3d12.dll", "/d3d12core.dll", "/ddraw.dll", "/opengl32.dll", "/vulkan-1.dll"].iter().any(|d| p.ends_with(d)) };
    if !paths().any(draws) { return None }
    let exe = PathBuf::from(paths().find(|p| p.rsplit('/').next().is_some_and(|n| n.eq_ignore_ascii_case(file)))?);
    let name = folder_name(&exe)?; (!beside(&name)).then_some((name, exe))
}
/// The file a process runs: a Windows program says it itself, also with its backslashes.
fn file_of(args: &[&str]) -> Option<String> { args.first()?.rsplit(['\\', '/']).next().filter(|f| !f.is_empty()).map(str::to_string) }
/// A game made for Linux that no store looks after: its engine or a store's own library lies beside it, or it lies in a
/// folder for games and draws with the graphics card.
fn native(pid: u32, at: &Path, args: &[&str]) -> Option<Game> {
    let file = file_of(args)?; let exe = fs::read_link(at.join("exe")).ok()?; if !exe.starts_with(home()) || beside(&file) { return None }
    let dir = exe.parent()?; let made = ["UnityPlayer.so", "libsteam_api.so"].iter().any(|f| dir.join(f).is_file());
    let in_games = || exe.components().any(|c| c.as_os_str().eq_ignore_ascii_case("games")) && fs::read_to_string(at.join("maps")).is_ok_and(|m| ["libvulkan", "libGL", "libEGL", "libSDL"].iter().any(|l| m.contains(l)));
    if !made && !in_games() { return None }
    let name = folder_name(&exe)?; (!beside(&name)).then(|| Game { id: format!("exe:{}", slug(&name)), icon: hicolor(&slug(&name)), name, pid })
}
/// The newest game that runs.
pub fn running(known: &mut HashMap<u32, Seen>) -> Option<Game> {
    #[cfg(feature = "film")] if let Ok(t) = std::env::var("ALCOVE_GAME") { let p: Vec<&str> = t.split('|').collect(); return Path::new(p[0]).exists().then(|| Game { id: "test:one".into(), name: p[1].into(), icon: p.get(2).map(PathBuf::from), pid: std::process::id() }) }
    let st = steam(); let mut now = HashMap::new(); let mut found: Vec<Game> = vec![];
    for e in fs::read_dir("/proc").ok()?.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
        let mut s = known.remove(&pid).unwrap_or_else(|| Seen { since: std::time::Instant::now(), sure: false, game: None });
        if !s.sure { let mut later = false; let c = fs::read(e.path().join("cmdline")).unwrap_or_default(); let a: Vec<&str> = c.split(|b| *b == 0).filter_map(|x| std::str::from_utf8(x).ok()).filter(|x| !x.is_empty()).collect();
            s.game = read(&st, pid, &a).or_else(|| {
                if !a.first().is_some_and(|x| x.to_ascii_lowercase().ends_with(".exe")) { return native(pid, &e.path(), &a) }
                let g = windows_game(&a, &fs::read_to_string(e.path().join("maps")).unwrap_or_default());
                // a game loads its graphics a while after it starts
                later = g.is_none(); g.map(|(name, exe)| Game { id: format!("exe:{}", slug(&name)), icon: exe_icon(&exe, &slug(&name)), name, pid })
            }); s.sure = s.game.is_some() || !later && s.since.elapsed().as_secs() > 30; }
        if let Some(g) = &s.game { found.push(g.clone()) } now.insert(pid, s);
    }
    *known = now; best(found)
}
/// Steam and Lutris know a game's proper name, so theirs counts. But what they started may be a launcher, and then the
/// game is what the launcher started.
fn best(mut all: Vec<Game>) -> Option<Game> {
    let exe = |g: &Game| g.id.starts_with("exe:");
    let proper: Vec<(u32, bool)> = all.iter().filter(|g| !exe(g)).map(|g| (g.pid, beside(&g.name))).collect();
    all.retain(|g| if exe(g) { !proper.iter().any(|(p, launcher)| !launcher && within(g.pid, *p)) } else { !beside(&g.name) });
    all.into_iter().max_by_key(|g| g.pid)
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
    #[test] fn any_windows_game() {
        let maps = |exe: &str| format!("1-2 r-xp 0 0:0 1 {exe}\n3-4 r-xp 0 0:0 2 /w/lib/wine/x86_64-windows/d3d11.dll\n");
        let name = |arg: &str, exe: &str| windows_game(&[arg], &maps(exe)).map(|g| g.0);
        assert_eq!(name("Z:\\g\\Cool Game [FitGirl Repack]\\bin\\x64\\cool.exe", "/g/Cool Game [FitGirl Repack]/bin/x64/cool.exe").as_deref(), Some("Cool Game"));
        assert_eq!(name("C:\\Games\\Hogwarts Legacy\\Phoenix\\Binaries\\Win64\\HL.exe", "/p/drive_c/Games/Hogwarts Legacy/Phoenix/Binaries/Win64/HL.exe").as_deref(), Some("Hogwarts Legacy"));
        assert_eq!(name("C:\\Program Files (x86)\\Overwatch\\_retail_\\Overwatch.exe", "/p/drive_c/Program Files (x86)/Overwatch/_retail_/Overwatch.exe").as_deref(), Some("Overwatch"));
        assert_eq!(name("Z:\\home\\x\\Games\\tiny.exe", "/home/x/Games/tiny.exe").as_deref(), Some("tiny"));
        assert_eq!(name("C:\\Program Files (x86)\\Battle.net\\Battle.net.exe", "/p/drive_c/Program Files (x86)/Battle.net/Battle.net.exe"), None);
        assert_eq!(name("C:\\windows\\system32\\explorer.exe", "/w/explorer.exe"), None);
        assert!(windows_game(&["/g/a/a.exe"], "1-2 r-xp 0 0:0 1 /g/a/a.exe\n").is_none());
        assert_eq!(name("Z:\\g\\Crash Bandicoot 4\\CrashBandicoot4.exe", "/g/Crash Bandicoot 4/CrashBandicoot4.exe").as_deref(), Some("Crash Bandicoot 4")); assert_eq!(name("Z:\\g\\SteamWorld Dig 2\\Dig2.exe", "/g/SteamWorld Dig 2/Dig2.exe").as_deref(), Some("SteamWorld Dig 2"));
        for f in ["UnityCrashHandler64.exe", "CrashReportClient.exe", "crashpad_handler.exe", "Steam.exe", "Agent.exe", "upc.exe"] { assert!(beside(f), "{f}") }
        let game = |id: &str, name: &str, pid| Game { id: id.into(), name: name.into(), icon: None, pid }; let me = std::process::id();
        assert_eq!(best(vec![game("lutris:battle-net", "Battle.net", 1), game("exe:x", "X", me)]).unwrap().name, "X");
        assert_eq!(best(vec![game("lutris:gow", "God of War", 1), game("exe:x", "GoWR", me)]).unwrap().name, "God of War");
        assert!(best(vec![game("lutris:battle-net", "Battle.net", 1)]).is_none());
    }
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
