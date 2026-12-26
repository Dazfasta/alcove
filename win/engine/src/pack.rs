//! Packing and unpacking pictures with what Windows has: the graphics card's own packer where there is one, otherwise Windows'.
use windows::{Win32::{Media::MediaFoundation::*, System::{Com::*, Variant::VARIANT}}, core::{GUID, Interface, Result}};
use alcove_core::film::burst; use std::mem::ManuallyDrop;

fn two(a: u32, b: u32) -> u64 { (a as u64) << 32 | b as u64 }
fn sample(d: &[u8], at: i64, long: i64) -> Result<IMFSample> { unsafe { let b = MFCreateMemoryBuffer(d.len() as u32)?; let mut p = std::ptr::null_mut(); b.Lock(&mut p, None, None)?; std::ptr::copy_nonoverlapping(d.as_ptr(), p, d.len()); b.Unlock()?; b.SetCurrentLength(d.len() as u32)?; let s = MFCreateSample()?; s.AddBuffer(&b)?; s.SetSampleTime(at)?; s.SetSampleDuration(long)?; Ok(s) } }
fn bytes(s: &IMFSample) -> Result<Vec<u8>> { unsafe { let b = s.ConvertToContiguousBuffer()?; let (mut p, mut n) = (std::ptr::null_mut(), 0); b.Lock(&mut p, None, Some(&mut n))?; let v = std::slice::from_raw_parts(p, n as usize).to_vec(); b.Unlock()?; Ok(v) } }
enum Got { Sample(IMFSample), More, Changed }
fn output(t: &IMFTransform, id: u32) -> Result<Got> { unsafe {
    let i = t.GetOutputStreamInfo(id)?; let own = i.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32 != 0; let s = if own { None } else { let s = MFCreateSample()?; s.AddBuffer(&MFCreateAlignedMemoryBuffer(i.cbSize.max(1 << 20), i.cbAlignment.saturating_sub(1))?)?; Some(s) };
    let mut o = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: id, pSample: ManuallyDrop::new(s), dwStatus: 0, pEvents: ManuallyDrop::new(None) }]; let mut st = 0; let r = t.ProcessOutput(0, &mut o, &mut st); let s = ManuallyDrop::take(&mut o[0].pSample); drop(ManuallyDrop::take(&mut o[0].pEvents));
    match r { Ok(()) => Ok(s.map_or(Got::More, Got::Sample)), Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => Ok(Got::More), Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => Ok(Got::Changed), Err(e) => Err(e) }
} }

pub struct Packer { t: IMFTransform, api: Option<ICodecAPI>, ev: Option<IMFMediaEventGenerator>, room: usize, ids: (u32, u32), long: i64, head: Vec<u8>, pub name: String }
/// How many ways there are to pack here: the graphics card's first.
pub fn ways() -> Vec<(IMFActivate, bool)> { let mut v = vec![]; for (f, card) in [(MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER, true), (MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER, false)] { unsafe { let (mut p, mut n) = (std::ptr::null_mut(), 0); let (i, o) = (MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_NV12 }, MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 }); if MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, f, Some(&i), Some(&o), &mut p, &mut n).is_ok() && !p.is_null() { for k in 0..n as usize { if let Some(a) = std::ptr::read(p.add(k)) { v.push((a, card)) } } CoTaskMemFree(Some(p as _)) } } } v }
impl Packer {
    pub fn new(a: &IMFActivate, w: u32, h: u32, fps: u32, bits: u32) -> Result<Self> { unsafe {
        let mut n = [0u16; 128]; let mut l = 0; let _ = a.GetString(&MFT_FRIENDLY_NAME_Attribute, &mut n, Some(&mut l)); let t: IMFTransform = a.ActivateObject()?; let at = t.GetAttributes().ok(); let later = at.as_ref().is_some_and(|x| x.GetUINT32(&MF_TRANSFORM_ASYNC).unwrap_or(0) == 1); if let Some(x) = &at { if later { x.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)? } let _ = x.SetUINT32(&MF_LOW_LATENCY, 1); }
        let (mut i, mut o) = ([0], [0]); if t.GetStreamIDs(&mut i, &mut o).is_err() { i = [0]; o = [0] } let api = t.cast::<ICodecAPI>().ok(); let set = |g: &GUID, v: VARIANT| if let Some(a) = &api { let _ = a.SetValue(g, &v); };
        set(&CODECAPI_AVEncCommonRateControlMode, (eAVEncCommonRateControlMode_CBR.0 as u32).into()); set(&CODECAPI_AVEncCommonMeanBitRate, bits.into()); set(&CODECAPI_AVEncCommonBufferSize, (burst(bits, fps) / 8).into()); set(&CODECAPI_AVLowLatencyMode, true.into()); set(&CODECAPI_AVEncMPVDefaultBPictureCount, 0u32.into()); set(&CODECAPI_AVEncMPVGOPSize, (fps * 20).into()); set(&CODECAPI_AVEncCommonQualityVsSpeed, 33u32.into());
        let m = MFCreateMediaType()?; m.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; m.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?; m.SetUINT32(&MF_MT_AVG_BITRATE, bits)?; let common = |m: &IMFMediaType| -> Result<()> { m.SetUINT64(&MF_MT_FRAME_RATE, two(fps, 1))?; m.SetUINT64(&MF_MT_FRAME_SIZE, two(w, h))?; m.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, two(1, 1))?; m.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?; m.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?; m.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?; m.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?; m.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32) };
        common(&m)?; m.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Main.0 as u32)?; t.SetOutputType(o[0], &m, 0)?; let k = MFCreateMediaType()?; k.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; k.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?; common(&k)?; t.SetInputType(i[0], &k, 0)?;
        t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?; t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?; let ev = if later { Some(t.cast()?) } else { None };
        Ok(Packer { t, api, ev, room: 0, ids: (i[0], o[0]), long: 10_000_000 / fps as i64, head: vec![], name: String::from_utf16_lossy(&n[..l as usize]) })
    } }
    /// How many bits a second, and how far one picture may go beyond its share.
    pub fn bits(&self, b: u32, fps: u32) { if let Some(a) = &self.api { let _ = unsafe { a.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &b.into()) }; let _ = unsafe { a.SetValue(&CODECAPI_AVEncCommonBufferSize, &(burst(b, fps) / 8).into()) }; } }
    fn sort(&mut self, s: IMFSample) -> Result<(bool, Vec<u8>)> { let mut d = bytes(&s)?; let key = unsafe { s.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) == 1 } || kinds(&d).contains(&5); if key { if kinds(&d).contains(&7) { self.head = heads(&d) } else { if self.head.is_empty() && let Ok(t) = unsafe { self.t.GetOutputCurrentType(self.ids.1) } { let mut b = vec![0; 512]; let mut n = 0; if unsafe { t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut b, Some(&mut n)) }.is_ok() { b.truncate(n as usize); self.head = b } } let mut x = self.head.clone(); x.append(&mut d); d = x } } Ok((key, d)) }
    /// One picture in, and whatever is ready out. `whole`: one that can be shown without the ones before it.
    pub fn put(&mut self, nv12: &[u8], at: i64, whole: bool) -> Result<Vec<(bool, Vec<u8>)>> {
        if whole && let Some(a) = &self.api { let _ = unsafe { a.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &1u32.into()) }; } let s = sample(nv12, at, self.long)?; let mut v = vec![];
        if self.ev.is_none() { unsafe { self.t.ProcessInput(self.ids.0, &s, 0)? } loop { match output(&self.t, self.ids.1)? { Got::Sample(s) => v.push(self.sort(s)?), Got::More => break, Got::Changed => self.changed()? } } return Ok(v) }
        let mut s = Some(s); let begun = std::time::Instant::now(); loop { self.events(&mut v)?; if self.room > 0 && let Some(x) = s.take() { unsafe { self.t.ProcessInput(self.ids.0, &x, 0)? } self.room -= 1 } if s.is_none() || begun.elapsed().as_millis() > 30 { break } std::thread::sleep(std::time::Duration::from_millis(1)) } self.events(&mut v)?; Ok(v)
    }
    /// What a packer on the card has finished since last time.
    pub fn ready(&mut self) -> Result<Vec<(bool, Vec<u8>)>> { let mut v = vec![]; if self.ev.is_some() { self.events(&mut v)? } Ok(v) }
    fn events(&mut self, v: &mut Vec<(bool, Vec<u8>)>) -> Result<()> { let Some(e) = self.ev.clone() else { return Ok(()) }; while let Ok(x) = unsafe { e.GetEvent(MF_EVENT_FLAG_NO_WAIT) } { let k = unsafe { x.GetType()? }; if k == METransformNeedInput.0 as u32 { self.room += 1 } else if k == METransformHaveOutput.0 as u32 { match output(&self.t, self.ids.1)? { Got::Sample(s) => v.push(self.sort(s)?), Got::Changed => self.changed()?, Got::More => {} } } else if k == MEError.0 as u32 { return Err(unsafe { x.GetStatus()? }.into()) } } Ok(()) }
    fn changed(&self) -> Result<()> { unsafe { let t = self.t.GetOutputAvailableType(self.ids.1, 0)?; self.t.SetOutputType(self.ids.1, &t, 0) } }
}
impl Drop for Packer { fn drop(&mut self) { unsafe { let _ = self.t.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0); let _ = self.t.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0); if let Ok(s) = self.t.cast::<IMFShutdown>() { let _ = s.Shutdown(); } } } }

/// The parts of a packed picture: (where, kind). 7 and 8 say how to read it, 5 is a whole picture.
fn parts(d: &[u8]) -> Vec<(usize, u8)> { let mut v = vec![]; let mut i = 0; while i + 3 < d.len() { if d[i] == 0 && d[i + 1] == 0 && d[i + 2] == 1 { v.push((if i > 0 && d[i - 1] == 0 { i - 1 } else { i }, d[i + 3] & 31)); i += 4 } else { i += 1 } } v }
fn kinds(d: &[u8]) -> Vec<u8> { parts(d).iter().map(|p| p.1).collect() }
fn heads(d: &[u8]) -> Vec<u8> { let p = parts(d); let mut o = vec![]; for (i, (a, k)) in p.iter().enumerate() { if *k == 7 || *k == 8 { o.extend_from_slice(&d[*a..p.get(i + 1).map_or(d.len(), |x| x.0)]) } } o }

/// One unpacked picture: NV12 with this many bytes a row and rows, of which `w` x `h` can be seen.
pub struct Pic { pub d: Vec<u8>, pub stride: u32, pub rows: u32, pub w: u32, pub h: u32, pub old: bool }
pub struct Unpacker { t: IMFTransform, stride: u32, rows: u32, w: u32, h: u32, old: bool, n: i64 }
impl Unpacker {
    pub fn new() -> Result<Self> { unsafe {
        let t: IMFTransform = CoCreateInstance(&CMSH264DecoderMFT, None, CLSCTX_INPROC_SERVER)?; if let Ok(a) = t.GetAttributes() { let _ = a.SetUINT32(&CODECAPI_AVLowLatencyMode, 1); } let m = MFCreateMediaType()?; m.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; m.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?; m.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_MixedInterlaceOrProgressive.0 as u32)?; t.SetInputType(0, &m, 0)?;
        let mut u = Unpacker { t, stride: 0, rows: 0, w: 0, h: 0, old: false, n: 0 }; let _ = u.choose(); u.t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?; u.t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?; Ok(u)
    } }
    fn choose(&mut self) -> Result<()> { unsafe {
        let mut i = 0; loop { let m = self.t.GetOutputAvailableType(0, i)?; if m.GetGUID(&MF_MT_SUBTYPE)? == MFVideoFormat_NV12 { self.t.SetOutputType(0, &m, 0)?; let z = m.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0); let (w, h) = ((z >> 32) as u32, z as u32); self.stride = m.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(w, |s| if (s as i32) > 0 { s } else { w }); self.rows = h; (self.w, self.h) = (w, h);
            let mut b = [0u8; 16]; if m.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut b, None).is_ok() { let n = |k: usize| u32::from_le_bytes(b[k..k + 4].try_into().unwrap()); if n(8) > 0 && n(8) <= w && n(12) > 0 && n(12) <= h { (self.w, self.h) = (n(8), n(12)) } } self.old = m.GetUINT32(&MF_MT_YUV_MATRIX).is_ok_and(|x| x == MFVideoTransferMatrix_BT601.0 as u32); return Ok(()) } i += 1 }
    } }
    pub fn put(&mut self, d: &[u8]) -> Result<Vec<Pic>> { self.n += 1; let s = sample(d, self.n * 166_667, 166_667)?; let mut v = vec![]; loop { match unsafe { self.t.ProcessInput(0, &s, 0) } { Ok(()) => break, Err(e) if e.code() == MF_E_NOTACCEPTING => { let was = v.len(); self.pull(&mut v)?; if v.len() == was { return Err(e) } } Err(e) => return Err(e) } } self.pull(&mut v)?; Ok(v) }
    fn pull(&mut self, v: &mut Vec<Pic>) -> Result<()> { loop { match output(&self.t, 0)? { Got::Sample(s) => v.push(Pic { d: bytes(&s)?, stride: self.stride, rows: self.rows, w: self.w, h: self.h, old: self.old }), Got::Changed => self.choose()?, Got::More => return Ok(()) } } }
}
pub fn start() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL); } }

#[cfg(test)]
mod tests {
    /// How long it takes to unpack a film. usage: FILM=pictures.h264 (and pictures.txt with their sizes) ... how_fast --nocapture --ignored
    #[test] #[ignore] fn how_fast() {
        super::start(); let f = std::env::var("FILM").expect("a film"); let d = std::fs::read(&f).unwrap(); let long: Vec<usize> = std::fs::read_to_string(f.replace(".h264", ".txt")).unwrap().lines().map(|l| l.split(' ').nth(2).unwrap().parse().unwrap()).collect();
        let mut u = super::Unpacker::new().unwrap(); let (mut at, mut out, mut took) = (0, 0, vec![]); for n in long { let t = std::time::Instant::now(); out += u.put(&d[at..at + n]).unwrap().len(); took.push(t.elapsed().as_secs_f64() * 1000.0); at += n }
        let all: f64 = took.iter().sum(); let n = took.len(); took.sort_by(f64::total_cmp); println!("{f}: {out} of {n} pictures, {:.1} ms each, 95%: {:.1}, so {:.0} a second", all / n as f64, took[n * 95 / 100], n as f64 / all * 1000.0);
    }
}
