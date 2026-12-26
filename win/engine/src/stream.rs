//! Streaming a screen or a window from Windows, and watching one. Nothing is made or sent until the friend watches.
use crate::{card::{Card, Sheet, Shrink, Small}, pack::{self, Packer, Unpacker}, tell};
use alcove_core::{film::{Behind, Film, Helm, Shot, rate}, keys::Public}; use serde_json::json;
use std::{ffi::c_void, sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, mpsc}, time::{Duration, Instant}};
use windows::{Foundation::TypedEventHandler, Graphics::{Capture::*, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}, SizeInt32}, Win32::{Foundation::POINT, Graphics::{Direct3D11::*, Dxgi::{Common::*, IDXGIDevice}, Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint}}, System::WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop}}, core::{Interface, Result, factory}};

struct Mine { item: GraphicsCaptureItem, height: u32, fps: u32, go: Option<mpsc::Sender<()>> }
static PEEK: Mutex<Option<mpsc::Sender<()>>> = Mutex::new(None);
static MINE: Mutex<Option<Mine>> = Mutex::new(None); static LAST: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None); static WHOLE: AtomicBool = AtomicBool::new(false); static ERA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); /* an old window that closes says nothing about the new one */
pub static FILM: Mutex<Option<Film>> = Mutex::new(None);
fn film() -> Option<Film> { FILM.lock().unwrap().clone() }

/// What was picked in Windows' own dialog, or the whole main screen when `item` is null (for tests).
/// # Safety
/// `item` is a GraphicsCaptureItem, or null.
pub unsafe fn show(item: *mut c_void, height: u32, fps: u32) -> bool {
    hide(); let item = if item.is_null() { let g = || -> Result<GraphicsCaptureItem> { unsafe { factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)) } }; g().ok() } else { unsafe { windows::core::IUnknown::from_raw_borrowed(&item) }.and_then(|u| u.cast().ok()) }; let Some(item) = item else { return false };
    let era = ERA.fetch_add(1, Relaxed) + 1; let _ = item.Closed(&TypedEventHandler::new(move |_, _| { if ERA.load(Relaxed) == era { tell(json!({ "is": "showclosed" }), &[]) } Ok(()) })); let (tx, rx) = mpsc::channel(); *PEEK.lock().unwrap() = Some(tx); let i2 = item.clone(); let _ = std::thread::Builder::new().name("peek".into()).spawn(move || { let _ = peek(i2, &rx); }); *MINE.lock().unwrap() = Some(Mine { item, height: height.clamp(240, 9999), fps: fps.clamp(5, 100), go: None }); true
}
/// The window of one program. 0 is the main screen (for tests).
pub fn window(at: isize, height: u32, fps: u32) -> bool {
    if at == 0 { return unsafe { show(std::ptr::null_mut(), height, fps) } }
    let item = || -> Result<GraphicsCaptureItem> { unsafe { factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(windows::Win32::Foundation::HWND(at as *mut c_void)) } };
    item().is_ok_and(|i| unsafe { show(i.as_raw(), height, fps) })
}
pub fn hide() { PEEK.lock().unwrap().take(); rest(); *MINE.lock().unwrap() = None }
/// The friend looks away.
pub fn rest() { if let Some(m) = &mut *MINE.lock().unwrap() { m.go = None } if let Some(f) = film() { f.clear() } }
pub fn whole() { WHOLE.store(true, Relaxed) }
/// The friend watches, and wants it no higher than this.
pub fn go(most: u32) {
    let Some(f) = film() else { return }; let mut g = MINE.lock().unwrap(); let Some(m) = &mut *g else { return }; let (tx, rx) = mpsc::channel(); m.go = Some(tx); let (item, height, fps) = (m.item.clone(), m.height.min(most.clamp(240, 9999)), m.fps); drop(g); whole();
    let mut last = LAST.lock().unwrap(); let old = last.take();      // the one before has to let go of the screen first
    *last = std::thread::Builder::new().name("stream".into()).spawn(move || { if let Some(o) = old { let _ = o.join(); } if gone(&rx) { return } pack::start(); f.clear(); if let Err(e) = cast(item, height, fps, f, &rx) && !gone(&rx) { tell(json!({ "is": "showwrong", "text": e.message() }), &[]) } }).ok();
}
fn gone(rx: &mpsc::Receiver<()>) -> bool { matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)) }
struct Eye { pool: Direct3D11CaptureFramePool, ses: GraphicsCaptureSession }
impl Drop for Eye { fn drop(&mut self) { let _ = self.ses.Close(); let _ = self.pool.Close(); } }

/// What I stream, small, for myself: ten pictures a second, by a way of its own. If it does not work out there is simply no picture.
fn peek(item: GraphicsCaptureItem, stop: &mpsc::Receiver<()>) -> Result<()> {
    pack::start(); let c = Card::new()?; let rt: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&c.dev.cast::<IDXGIDevice>()?)? }.cast()?; let mut size = item.Size()?; let f = DirectXPixelFormat::B8G8R8A8UIntNormalized; let mut small: Option<Small> = None; let mut pic: Option<(ID3D11Texture2D, ID3D11ShaderResourceView, u32, u32)> = None;
    let open = |size| -> Result<Eye> { let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&rt, f, 2, size)?; let ses = pool.CreateCaptureSession(&item)?; let _ = ses.SetIsBorderRequired(false); let eye = Eye { pool, ses }; eye.ses.StartCapture()?; Ok(eye) }; let mut eye = open(size)?; let mut opened = Instant::now();
    loop {
        match stop.recv_timeout(Duration::from_millis(100)) { Err(mpsc::RecvTimeoutError::Timeout) => {} _ => return Ok(()) }
        let mut new = None; while let Ok(x) = eye.pool.TryGetNextFrame() { new = Some(x) } let Some(x) = new else { if pic.is_none() && opened.elapsed() > Duration::from_millis(900) { eye = open(size)?; opened = Instant::now() } continue };
        let z = x.ContentSize()?; let t: ID3D11Texture2D = unsafe { x.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? }; let mut d = D3D11_TEXTURE2D_DESC::default(); unsafe { t.GetDesc(&mut d) }
        if pic.as_ref().is_none_or(|p| (p.2, p.3) != (d.Width, d.Height)) { let p = c.picture(d.Width, d.Height, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_SHADER_RESOURCE.0, false)?; let v = c.look(&p)?; pic = Some((p, v, d.Width, d.Height)) } let p = pic.as_ref().expect("made"); unsafe { c.ctx.CopyResource(&p.0, &t) } let _ = x.Close();
        let (zw, zh) = ((z.Width.max(2) as u32).min(d.Width), (z.Height.max(2) as u32).min(d.Height)); if (z.Width, z.Height) != (size.Width, size.Height) && z.Width > 1 && z.Height > 1 { size = SizeInt32 { Width: z.Width, Height: z.Height }; eye.pool.Recreate(&rt, f, 2, size)? }
        let k = (480.0 / zw as f64).min(270.0 / zh as f64); let e = |v: u32| ((v as f64 * k).round() as u32).max(8); let (w, h) = (e(zw), e(zh)); if small.as_ref().map(|s| s.size()) != Some((w, h)) { small = Some(Small::new(&c, w, h)?) }
        let b = small.as_ref().expect("made").run(&c, &p.1, (zw as f32 / d.Width as f32, zh as f32 / d.Height as f32))?; if !gone(stop) { tell(json!({ "is": "peek", "w": w, "h": h }), &b) }
    }
}

fn cast(item: GraphicsCaptureItem, most: u32, fps: u32, film: Film, stop: &mpsc::Receiver<()>) -> Result<()> {
    let c = Card::new()?; let rt: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&c.dev.cast::<IDXGIDevice>()?)? }.cast()?; let mut size = item.Size()?; let f = DirectXPixelFormat::B8G8R8A8UIntNormalized;
    let open = |size| -> Result<Eye> { let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&rt, f, 3, size)?; let ses = pool.CreateCaptureSession(&item)?; let _ = ses.SetMinUpdateInterval(windows::Foundation::TimeSpan { Duration: 10_000_000 / 100 }); /* or Windows stops at 60 */ let _ = ses.SetIsCursorCaptureEnabled(true); let _ = ses.SetIsBorderRequired(false); let eye = Eye { pool, ses }; eye.ses.StartCapture()?; Ok(eye) }; let mut eye = open(size)?; let mut opened = Instant::now();
    let ways = pack::ways(); let mut way = 0; let mut pic: Option<(ID3D11Texture2D, ID3D11ShaderResourceView, u32, u32)> = None; let (mut shrink, mut packer): (Option<Shrink>, Option<Packer>) = (None, None); let begun = Instant::now(); let mut next = Instant::now(); let mut last = Instant::now() - Duration::from_secs(9); let fast = fps; let mut fps = fps; let (mut now, mut look, mut asked) = (0u32, Instant::now(), Instant::now()); let (mut put, mut came, mut since) = (0u32, 0u32, Instant::now()); let mut some = false; let mut new: Option<Direct3D11CaptureFrame> = None; let (mut helm, mut limit, mut pace) = (Helm::new(rate(most, fps)), most, fps);
    loop {
        if gone(stop) { return Ok(()) }
        // as good as the line can carry, and if that is not enough a smaller picture, or fewer of them
        if look.elapsed() > Duration::from_millis(50) && let (Some(p), Some(s)) = (&pic, &shrink) {
            look = Instant::now(); let (full, tall, f) = (p.3.min(most), s.size().1, fast.min(fps)); let n = helm.look(&film.line(), look, rate(full, f), rate(tall, pace.min(f)), full, f, true);
            if (n.height, n.fps) != (limit.min(full), pace.min(f)) { if n.fps != pace.min(f) { packer = None } limit = n.height.min(most); pace = n.fps; some = true }
            if n.bits.abs_diff(now) > now / 40 { now = n.bits; if let Some(p) = &packer { p.bits(now, pace.min(f)) } }
        }
        if let Some(p) = &mut packer { for (k, d) in p.ready()? { came += 1; if !film.send(k, begun.elapsed().as_micros() as u64, d) { whole() } } }
        // the newest picture lies ready all the time: Windows stops making new ones when nobody takes them. It is used as soon as there is one, but no more of them than was asked for, and only when it can leave: better a fresh one in a moment than one that stands in line
        while let Ok(x) = eye.pool.TryGetNextFrame() { if let Some(o) = new.replace(x) { let _ = o.Close(); } }
        let gap = Duration::from_nanos(1_000_000_000 / pace.min(fps) as u64); let t = Instant::now(); if t < next || packer.is_some() && !film.room() { std::thread::sleep(next.saturating_duration_since(t).clamp(Duration::from_millis(1), Duration::from_millis(4))); continue }
        if new.is_none() && !some && (pic.is_none() || last.elapsed() < Duration::from_millis(400) && !WHOLE.load(Relaxed)) { if pic.is_none() && opened.elapsed() > Duration::from_millis(900) { /* Windows sometimes forgets the first picture of a screen that stands still */ eye = open(size)?; opened = Instant::now() } /* a screen that stands still need not be asked as often */ std::thread::sleep(Duration::from_millis(if last.elapsed() < Duration::from_millis(100) { 1 } else { 4 })); continue }
        // the screen's own clock is never quite even: a little too early is fine, as long as it is right in the long run
        next = if t < next + gap * 2 { next + gap } else { t + gap.mul_f64(0.8) };
        if let Some(x) = &new {
            let z = x.ContentSize()?; let t: ID3D11Texture2D = unsafe { x.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? }; let mut d = D3D11_TEXTURE2D_DESC::default(); unsafe { t.GetDesc(&mut d) } if pic.as_ref().is_none_or(|p| { let mut o = D3D11_TEXTURE2D_DESC::default(); unsafe { p.0.GetDesc(&mut o) } (o.Width, o.Height) != (d.Width, d.Height) }) { let p = c.picture(d.Width, d.Height, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_SHADER_RESOURCE.0, false)?; let v = c.look(&p)?; pic = Some((p, v, 0, 0)) }
            let p = pic.as_mut().expect("made"); unsafe { c.ctx.CopyResource(&p.0, &t) } p.2 = (z.Width.max(2) as u32).min(d.Width); p.3 = (z.Height.max(2) as u32).min(d.Height); if (z.Width, z.Height) != (size.Width, size.Height) && z.Width > 1 && z.Height > 1 { size = SizeInt32 { Width: z.Width, Height: z.Height }; eye.pool.Recreate(&rt, f, 3, size)? } some = true
        }
        drop(new.take().map(|x| x.Close())); let Some(p) = &pic else { continue }; some = false; last = Instant::now();
        let mut d = D3D11_TEXTURE2D_DESC::default(); unsafe { p.0.GetDesc(&mut d) } let k = (limit as f64 / p.3 as f64).min(4096.0 / p.2 as f64).min(1.0); let e = |v: u32| (((v as f64 * k / 2.0).round() as u32) * 2).max(64); let (mut w, mut h) = (e(p.2), e(p.3));
        if packer.as_ref().is_none() || shrink.as_ref().map(|s| s.size()) != Some((w, h)) && shrink.as_ref().is_none_or(|s| { let z = s.size(); z.0.abs_diff(w) > 1 || z.1.abs_diff(h) > 1 }) {
            drop(packer.take()); loop { let Some((a, card)) = ways.get(way) else { return Err(windows::core::Error::new(windows::Win32::Foundation::E_FAIL, "This computer cannot pack the stream")) }; if !card { fps = fps.min(30); let q = (1080.0 / h as f64).min(1.0); w = ((w as f64 * q / 2.0).round() as u32 * 2).max(64); h = ((h as f64 * q / 2.0).round() as u32 * 2).max(64) } let f = pace.min(fps); now = helm.bits().min(rate(h, f)); match Packer::new(a, w, h, f, now) { Ok(x) => { tell(json!({ "is": "showway", "name": x.name, "card": card, "height": h, "fps": f }), &[]); packer = Some(x); break } Err(_) => way += 1 } }
            shrink = Some(Shrink::new(&c, w, h)?); put = 0; came = 0; since = Instant::now(); whole()
        }
        let nv = shrink.as_ref().expect("made").run(&c, &p.1, (p.2 as f32 / d.Width as f32, p.3 as f32 / d.Height as f32))?; let key = WHOLE.load(Relaxed) && asked.elapsed() > Duration::from_millis(250) || put == 0; if key { WHOLE.store(false, Relaxed); asked = Instant::now() }
        let at = begun.elapsed(); put += 1; match packer.as_mut().expect("made").put(&nv, at.as_nanos() as i64 / 100, key) { Ok(v) => for (k, d) in v { came += 1; if !film.send(k, at.as_micros() as u64, d) { whole() } }, Err(_) if way + 1 < ways.len() => { way += 1; packer = None; continue } Err(e) => return Err(e) }
        if came == 0 && since.elapsed() > Duration::from_secs(3) && put > 20 { way += 1; packer = None; continue }      // it says yes, and gives nothing
    }
}

// ---------------- watching
enum See { Shot(Shot), Size(u32, u32, f32), End }
static SEE: Mutex<Option<mpsc::Sender<See>>> = Mutex::new(None); static CHAIN: Mutex<Option<usize>> = Mutex::new(None); static SIZE: Mutex<(u32, u32, f32)> = Mutex::new((640, 360, 1.0));
pub static SHOWN: AtomicU32 = AtomicU32::new(0); pub static TALL: AtomicU32 = AtomicU32::new(0); pub static BROAD: AtomicU32 = AtomicU32::new(0); /* pictures that wait to be unpacked */ static WAITING: AtomicU32 = AtomicU32::new(0); /* more than this computer can show */ pub static HEAVY: AtomicBool = AtomicBool::new(false);
pub fn look(who: Public) -> bool {
    away(); let Some(f) = film() else { return false }; let (tx, rx) = mpsc::channel(); *SEE.lock().unwrap() = Some(tx.clone()); SHOWN.store(0, Relaxed); TALL.store(0, Relaxed);
    std::thread::Builder::new().name("watch".into()).spawn(move || { pack::start(); if let Err(e) = view(&rx) { tell(json!({ "is": "lookwrong", "text": e.message() }), &[]) } }).ok(); WAITING.store(0, Relaxed); HEAVY.store(false, Relaxed); let (film, behind) = (f.clone(), Mutex::new(Behind::default()));
    f.watch(Some((who, Box::new(move |s| { let (show, ask) = { let mut b = behind.lock().unwrap(); if b.too_much() { HEAVY.store(true, Relaxed) } b.take(s.whole, WAITING.load(Relaxed) as usize) }; if ask { film.again() } if show { WAITING.fetch_add(1, Relaxed); let _ = tx.send(See::Shot(s)); } })))); true
}
pub fn away() { if let Some(f) = film() { f.watch(None) } if let Some(t) = SEE.lock().unwrap().take() { let _ = t.send(See::End); } }
pub fn size(w: u32, h: u32, scale: f32) { *SIZE.lock().unwrap() = (w, h, scale); if let Some(t) = &*SEE.lock().unwrap() { let _ = t.send(See::Size(w, h, scale)); } }
/// The sheet with the pictures. Whoever takes it has to let go of it.
pub fn chain() -> *mut c_void { CHAIN.lock().unwrap().take().unwrap_or(0) as *mut c_void }
fn view(rx: &mpsc::Receiver<See>) -> Result<()> {
    let c = Card::new()?; let (w, h, s) = *SIZE.lock().unwrap(); let mut sheet = Sheet::new(&c, w, h)?; sheet.resize(w, h, s); if let Some(old) = CHAIN.lock().unwrap().replace(sheet.chain.clone().into_raw() as usize) { drop(unsafe { windows::core::IUnknown::from_raw(old as *mut c_void) }) } tell(json!({ "is": "surface" }), &[]);
    let mut u: Option<Unpacker> = None; let mut bad = 0; let (mut asked, mut drawn) = (Instant::now(), Instant::now()); while let Ok(x) = rx.recv() { match x {
        See::End => return Ok(()), See::Size(w, h, s) => { sheet.resize(w, h, s); let _ = sheet.draw(&c); }
        See::Shot(s) => { let _ = WAITING.try_update(Relaxed, Relaxed, |n| n.checked_sub(1)); if u.is_none() { if !s.whole { if asked.elapsed() > Duration::from_millis(500) { asked = Instant::now(); if let Some(f) = film() { f.again() } } continue } u = Some(Unpacker::new()?) } match u.as_mut().expect("made").put(&s.data) { Ok(v) => { bad = 0; let n = v.len(); for (i, p) in v.into_iter().enumerate() { TALL.store(p.h, Relaxed); BROAD.store(p.w, Relaxed);
            // only the newest is drawn: when several came at once, the others are old already
            if i + 1 == n && (WAITING.load(Relaxed) == 0 || drawn.elapsed() > Duration::from_millis(60)) { drawn = Instant::now(); SHOWN.fetch_add(1, Relaxed); sheet.put(&c, &p.d, p.stride, p.rows, p.w, p.h, p.old)? } } } Err(e) => { bad += 1; u = None; asked = Instant::now(); if let Some(f) = film() { f.again() } if bad > 20 { return Err(e) } } } }
    } } Ok(())
}
