//! What the computer plays: everything except Alcove itself for a stream, or one program to listen to together.
use crate::{pack, tell, voice}; use serde_json::{Value, json};
use std::{mem::ManuallyDrop, sync::{Mutex, atomic::{AtomicBool, Ordering::Relaxed}, Arc, mpsc}, time::Duration};
use windows::{Win32::{Foundation::*, Media::Audio::*, System::{Com::{*, StructuredStorage::*}, Threading::*, Variant::VT_BLOB}}, core::*};

#[implement(IActivateAudioInterfaceCompletionHandler)] struct Done(mpsc::Sender<()>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl { fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> { let _ = self.0.send(()); Ok(()) } }
static ON: Mutex<[Option<Arc<AtomicBool>>; 3]> = Mutex::new([None, None, None]);
pub fn stop(kind: usize) { if let Some(b) = ON.lock().unwrap()[kind].take() { b.store(false, Relaxed) } }
/// `pid` 0: everything but us.
pub fn start(kind: usize, pid: u32) { stop(kind); let on = Arc::new(AtomicBool::new(true)); ON.lock().unwrap()[kind] = Some(on.clone()); std::thread::Builder::new().name("listen".into()).spawn(move || { pack::start(); if let Err(e) = listen(kind, pid, &on) && on.load(Relaxed) { tell(json!({ "is": "hearwrong", "kind": kind, "text": e.message() }), &[]) } }).ok(); }
fn listen(kind: usize, pid: u32, on: &AtomicBool) -> Result<()> { unsafe {
    let mut p = AUDIOCLIENT_ACTIVATION_PARAMS { ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: if pid == 0 { GetCurrentProcessId() } else { pid }, ProcessLoopbackMode: if pid == 0 { PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE } else { PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } } } };
    let v = ManuallyDrop::new(PROPVARIANT { Anonymous: PROPVARIANT_0 { Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 { vt: VT_BLOB, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: PROPVARIANT_0_0_0 { blob: BLOB { cbSize: size_of_val(&p) as u32, pBlobData: &mut p as *mut _ as *mut u8 } } }) } });
    let (tx, rx) = mpsc::channel(); let h: IActivateAudioInterfaceCompletionHandler = Done(tx).into(); let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*v), &h)?; let _ = rx.recv_timeout(Duration::from_secs(5)); let (mut r, mut u) = (HRESULT(0), None); op.GetActivateResult(&mut r, &mut u)?; r.ok()?; let c: IAudioClient = u.ok_or(Error::from_hresult(E_FAIL))?.cast()?;
    let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: 48_000, nAvgBytesPerSec: 384_000, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 }; c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK, 2_000_000, 0, &f, None)?; let e = CreateEventW(None, false, false, None)?; c.SetEventHandle(e)?; let k: IAudioCaptureClient = c.GetService()?; c.Start()?;
    let r = (|| -> Result<()> { while on.load(Relaxed) { WaitForSingleObject(e, 100); loop { let n = k.GetNextPacketSize()?; if n == 0 { break } let (mut d, mut n, mut fl) = (std::ptr::null_mut(), 0, 0); k.GetBuffer(&mut d, &mut n, &mut fl, None, None)?; if fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || d.is_null() { voice::give(kind, &vec![0.0; n as usize * 2]) } else { let p = std::slice::from_raw_parts(d as *const f32, n as usize * 2); #[cfg(test)] { COUNT.fetch_add(1, Relaxed); let m = p.iter().fold(f32::from_bits(LOUD.load(Relaxed)), |a, b| a.max(b.abs())); LOUD.store(m.to_bits(), Relaxed) } voice::give(kind, p) } k.ReleaseBuffer(n)? } } Ok(()) })(); let _ = c.Stop(); let _ = CloseHandle(e); r
} }
fn name(pid: u32) -> Option<String> { unsafe { let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?; let mut b = [0u16; 1024]; let mut n = 1024; let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n); let _ = CloseHandle(h); r.ok()?; let s = String::from_utf16_lossy(&b[..n as usize]); let f = s.rsplit('\\').next()?.trim_end_matches(".exe").to_string(); let mut c = f.chars(); c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()) } }
/// The programs that make sound right now: (number, name).
pub fn apps() -> Value { let go = || -> Result<Vec<(u32, String)>> { unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; let m: IAudioSessionManager2 = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?; let l = m.GetSessionEnumerator()?; let mut v: Vec<(u32, String)> = vec![];
    for i in 0..l.GetCount()? { let Ok(s) = l.GetSession(i)?.cast::<IAudioSessionControl2>() else { continue }; if s.GetState()? != AudioSessionStateActive { continue } let p = s.GetProcessId().unwrap_or(0); if p == 0 || p == GetCurrentProcessId() || v.iter().any(|x| x.0 == p) { continue } if let Some(n) = name(p) { v.push((p, n)) } } Ok(v)
} }; std::thread::spawn(move || json!(go().unwrap_or_default())).join().unwrap_or(Value::Null) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Run it while something plays. usage: ... hears_the_computer --nocapture --ignored
    #[test] #[ignore] fn hears_the_computer() { pack::start(); let on = Arc::new(AtomicBool::new(true)); let o = on.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(4)); o.store(false, Relaxed) }); println!("apps {}", apps()); let pid = std::env::var("HEAR").ok().and_then(|p| p.parse().ok()).unwrap_or(0); println!("{:?}, packets {}, loudest {:.3}", listen(2, pid, &on), COUNT.load(Relaxed), f32::from_bits(LOUD.load(Relaxed))); }
}
#[cfg(test)] static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); #[cfg(test)] static LOUD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
