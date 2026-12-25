//! Talking, the soundboard, and listening to something together. GStreamer does the work; what comes out is small Opus
//! packets that go the short way straight to the friend, inside the encrypted connection.
use crate::words::t;
use alcove_core::{keys::Public, node::Air};
use gst::{glib, prelude::*};
use std::{cell::{Cell, RefCell}, collections::{HashMap, hash_map::Entry}, path::PathBuf, rc::Rc, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}, time::Instant};

const VOICE: u8 = 1; const MUSIC: u8 = 2; const SHOW: u8 = 3;
/// Every new song starts a new sound with its own numbering. Here they are sewn together into one, so the friend's side never stumbles.
struct Sew { seq: u16, first: Option<u32>, base: u32, last: Instant }
impl Sew { fn on(&mut self, p: &mut [u8]) { if p.len() < 12 { return } let ts = u32::from_be_bytes([p[4], p[5], p[6], p[7]]); if self.first.is_none() { self.base = self.base.wrapping_add((self.last.elapsed().as_secs_f64() * 48000.0) as u32 + 960); self.last = Instant::now(); self.first = Some(ts); } self.seq = self.seq.wrapping_add(1); p[2..4].copy_from_slice(&self.seq.to_be_bytes()); let now = self.base.wrapping_add(ts.wrapping_sub(self.first.unwrap())); p[4..8].copy_from_slice(&now.to_be_bytes()); p[8..12].copy_from_slice(&0xA1C0u32.to_be_bytes()) } }

/// `far`: it takes its sound from another app by way of PipeWire. When that app has just gone, PipeWire can need half a minute to let go,
/// so the window does not wait for it.
struct Line { pipe: gst::Pipeline, _watch: gst::bus::BusWatchGuard, far: bool }
impl Drop for Line { fn drop(&mut self) { if self.far { over(&self.pipe) } else { let _ = self.pipe.set_state(gst::State::Null); } } }
/// An app that is quiet right now can keep PipeWire waiting for half a minute: never on the thread of the window. What goes wrong comes over the bus.
fn begin(e: &impl IsA<gst::Element>) { e.upcast_ref::<gst::Element>().call_async(|e| { let _ = if e.parent().is_some() { e.sync_state_with_parent().map_err(|_| ()) } else { e.set_state(gst::State::Playing).map(|_| ()).map_err(|_| ()) }; }) }
pub fn over(e: &impl IsA<gst::Element>) { e.call_async(|e| { let _ = e.set_state(gst::State::Null); }) }
type Heard = Rc<dyn Fn(Event)>;
#[derive(Debug, Clone)]
pub enum Event { Mine(f64), /// Something comes from the microphone, be it only its own hiss.
    Alive, /// Your own ringtone cannot be played.
    NoRing, Theirs(Public, f64), Music(f64), Show(f64), Ended, Unplayable, Wrong(String) }
/// How loud everything is, and each of the others.
struct Loud { voices: HashMap<Public, f64>, music: f64, show: f64, deaf: bool }
impl Loud { fn of(&self, who: &Public, kind: u8) -> f64 { if self.deaf { return 0.0 } match kind { VOICE => self.voices.get(who).copied().unwrap_or(1.0), MUSIC => self.music, _ => self.show } } }
/// Everybody has their own way into the mix, made when the first sound arrives.
type Ways = Arc<Mutex<HashMap<(Public, u8), gst_app::AppSrc>>>;
fn hex(w: &Public) -> String { w.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Option<Public> { let v: Option<Vec<u8>> = (0..32).map(|i| s.get(i * 2..i * 2 + 2).and_then(|x| u8::from_str_radix(x, 16).ok())).collect(); v?.try_into().ok() }
fn way_in(pipe: &gst::Pipeline, who: &Public, kind: u8, volume: f64) -> Option<gst_app::AppSrc> {
    let (level, wait, fec) = match kind { VOICE => (format!("v-{}", hex(who)), 60, " use-inband-fec=true"), MUSIC => ("musiclevel".into(), 160, ""), _ => ("showlevel".into(), 80, "") };
    let b = gst::parse::bin_from_description(&format!("appsrc name=in is-live=true format=time do-timestamp=true max-buffers=200 leaky-type=downstream caps=\"application/x-rtp,media=audio,clock-rate=48000,encoding-name=OPUS,payload={}\" ! rtpjitterbuffer latency={wait} do-lost=true ! rtpopusdepay ! opusdec plc=true{fec} ! audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2 ! level name={level} interval=80000000 ! volume name=vol volume={volume:.3} ! queue", 95 + kind), true).ok()?;
    let _ = b.set_property("name", format!("from-{kind}-{}", hex(who))); let src = b.by_name("in").and_downcast::<gst_app::AppSrc>()?; let mix = pipe.by_name("mix")?; pipe.add(&b).ok()?; b.link(&mix).ok()?; b.sync_state_with_parent().ok()?; Some(src)
}
/// Takes one part out of a mix that goes on without it.
fn gone(pipe: &gst::Pipeline, mix: &gst::Element, name: &str) { if let Some(b) = pipe.by_name(name) { if let Some(p) = b.static_pad("src") && let Some(q) = p.peer() { let _ = p.unlink(&q); mix.release_request_pad(&q); } let _ = pipe.remove(&b); over(&b) } }
pub struct Sound { air: Air, call: RefCell<Option<Line>>, song: RefCell<Option<Line>>, muted: Arc<AtomicBool>, sew: [Arc<Mutex<Sew>>; 2], show: RefCell<Option<Shared>>, tell: Heard, pub mic: RefCell<String>, pub out: RefCell<String>, trial: RefCell<Option<Line>>, loud: Arc<Mutex<Loud>>, ways: Ways, pub clean: Cell<bool>, folder: PathBuf, ringing: RefCell<Option<gst::Element>>, rings: RefCell<Option<(gst::Pipeline, Option<gst::bus::BusWatchGuard>)>> }
#[derive(Clone, Debug, PartialEq)]
pub struct App { pub name: String, pub what: String, serial: String, pid: u32 }
#[derive(Clone, Debug)]
pub enum Play { File(PathBuf), App(App) }

/// For tests: a made-up microphone, and nothing comes out of the speakers.
fn fake() -> bool { std::env::var_os("ALCOVE_FAKE").is_some() }
/// Your own choice, as long as it is plugged in. Otherwise what the system uses.
fn chosen(name: &str, kind: &str) -> String { if name.is_empty() || !devices().iter().any(|d| d.0 == kind && d.1 == name) { String::new() } else { format!("device=\"{}\" ", name.replace('"', "")) } }
fn speaker(name: &str, device: &str) -> String { if fake() { "fakesink sync=true".into() } else { format!("pulsesink {device}client-name=Alcove stream-properties=\"props,media.name=\\\"{name}\\\"\" buffer-time=60000 latency-time=10000") } }
fn loud(db: f64) -> f64 { ((db + 52.0) / 36.0).clamp(0.0, 1.0) }

impl Sound {
    pub fn new(air: Air, folder: PathBuf, tell: impl Fn(Event) + 'static) -> Rc<Self> { let _ = std::fs::create_dir_all(&folder); Rc::new(Sound { air, call: RefCell::default(), song: RefCell::default(), muted: Default::default(), sew: std::array::from_fn(|_| Arc::new(Mutex::new(Sew { seq: 0, first: None, base: 0, last: Instant::now() }))), show: RefCell::default(), tell: Rc::new(tell), mic: RefCell::default(), out: RefCell::default(), trial: RefCell::default(), loud: Arc::new(Mutex::new(Loud { voices: HashMap::new(), music: 0.7, show: 1.0, deaf: false })), ways: Default::default(), clean: Cell::new(true), folder, rings: RefCell::default(), ringing: RefCell::default() }) }
    fn line(&self, s: &str, music: bool) -> Result<Line, String> {
        gst::init().map_err(|e| e.to_string())?; let pipe = gst::parse::launch(s).map_err(|e| e.to_string())?.downcast::<gst::Pipeline>().map_err(|_| "no pipeline")?; let tell = self.tell.clone(); let file = music && s.starts_with("filesrc");
        let watch = pipe.bus().ok_or("no bus")?.add_watch_local(move |_, m| { match m.view() {
            gst::MessageView::Element(e) => if let Some(s) = e.structure().filter(|s| s.name() == "level") && let Ok(a) = s.get::<glib::ValueArray>("rms") { let db = a.iter().filter_map(|v| v.get::<f64>().ok()).fold(-200.0, f64::max); match e.src().map(|s| s.name().to_string()).as_deref() { Some("mylevel") => tell(Event::Mine(loud(db))), Some("inlevel") => if db > -84.0 { tell(Event::Alive) }, Some("musiclevel") => tell(Event::Music(loud(db))), Some("showlevel") => tell(Event::Show(loud(db))), Some(n) => if let Some(w) = n.strip_prefix("v-").and_then(unhex) { tell(Event::Theirs(w, loud(db))) }, _ => {} } },
            gst::MessageView::Eos(_) if music => tell(Event::Ended), gst::MessageView::Error(e) => tell(if file { Event::Unplayable } else if music { Event::Ended } else { Event::Wrong(e.error().to_string()) }), _ => {} } glib::ControlFlow::Continue }).map_err(|e| e.to_string())?;
        Ok(Line { pipe, _watch: watch, far: s.starts_with("pipewiresrc") })
    }
    fn outlet(&self, l: &Line, kind: u8) { let (air, muted, sew) = (self.air.clone(), self.muted.clone(), self.sew[(kind == SHOW) as usize].clone()); if let Some(o) = l.pipe.by_name("out").and_downcast::<gst_app::AppSink>() { o.set_callbacks(gst_app::AppSinkCallbacks::builder().new_sample(move |s| { let x = s.pull_sample().map_err(|_| gst::FlowError::Eos)?; if kind == VOICE && muted.load(Ordering::Relaxed) { return Ok(gst::FlowSuccess::Ok) } if let Some(m) = x.buffer().and_then(|b| b.map_readable().ok()) { let mut p = Vec::with_capacity(m.len() + 1); p.push(kind); p.extend_from_slice(&m); if kind != VOICE { sew.lock().unwrap().on(&mut p[1..]) } air.send(p) } Ok(gst::FlowSuccess::Ok) }).build()) } }

    pub fn join(&self) -> Result<(), String> {
        if self.call.borrow().is_some() { return Ok(()) } let mic = if fake() { "audiotestsrc name=pretend is-live=true wave=ticks tick-interval=300000000 volume=0.6".to_string() } else { format!("pulsesrc {}client-name=Alcove buffer-time=40000 latency-time=10000", chosen(&self.mic.borrow(), "Audio/Source")) }; let out = chosen(&self.out.borrow(), "Audio/Sink"); self.trial.take(); let caps = "application/x-rtp,media=audio,clock-rate=48000,encoding-name=OPUS,payload="; let n = self.clean.get(); gst::init().map_err(|e| e.to_string())?;
        // for measuring how it sounds: a recording is the microphone, and what comes out goes into a file
        #[cfg(feature = "film")] let mic = std::env::var("ALCOVE_MIC").map_or(mic, |f| format!("filesrc location={f} ! wavparse ! audioconvert ! audioresample ! identity sync=true"));
        let ears = speaker("Alcove", &out); #[cfg(feature = "film")] let ears = std::env::var("ALCOVE_EAR").map_or(ears, |f| format!("audioconvert ! audio/x-raw,format=S16LE,rate=48000,channels=2 ! filesink location={f} sync=true"));
        // some Linuxes leave the cleaning out; then the voice goes as it is
        let (wash, probe) = if gst::ElementFactory::find("webrtcdsp").is_some() { (format!("webrtcdsp name=dsp probe=probe echo-cancel={n} noise-suppression={n} noise-suppression-level=high gain-control=true high-pass-filter=true ! "), "webrtcechoprobe name=probe ! ") } else { (String::new(), "") };
        let s = format!("{mic} ! audioconvert ! audioresample ! audio/x-raw,format=S16LE,rate=48000,channels=1 ! level name=inlevel interval=500000000 ! valve name=gate ! {wash}level name=mylevel interval=80000000 ! audioconvert ! opusenc bitrate=64000 audio-type=voice inband-fec=true packet-loss-percentage=8 frame-size=20 ! rtpopuspay pt=96 ! appsink name=out sync=false max-buffers=25 drop=true \
            audiomixer name=mix force-live=true ignore-inactive-pads=true latency=20000000 ! audioconvert ! audio/x-raw,format=S16LE,rate=48000,channels=2,layout=interleaved ! {probe}{} \
            audiotestsrc is-live=true wave=silence ! audio/x-raw,rate=48000,channels=2 ! mix. \
            appsrc name=quiet is-live=true format=time do-timestamp=true caps=\"{caps}97\" ! rtpjitterbuffer latency=160 ! rtpopusdepay ! opusdec ! audioconvert ! audioresample ! mix.", ears);
        let l = self.line(&s, false)?; self.outlet(&l, VOICE); 
        // the silent one is there from the start, so that the mix leaves time enough for those who come later
        let (ways, loud, pipe) = (self.ways.clone(), self.loud.clone(), l.pipe.downgrade()); ways.lock().unwrap().clear();
        self.air.listen(Some(Box::new(move |who, b| if let Some((k, p)) = b.split_first() && (VOICE..=SHOW).contains(k) && p.len() > 12 && p.len() < 4000 { let mut w = ways.lock().unwrap(); let src = match w.entry((*who, *k)) { Entry::Occupied(e) => e.into_mut(), Entry::Vacant(e) => { let Some(s) = pipe.upgrade().and_then(|p| way_in(&p, who, *k, loud.lock().unwrap().of(who, *k))) else { return }; e.insert(s) } }; let _ = src.push_buffer(gst::Buffer::from_slice(p.to_vec())); })));
        l.pipe.set_state(gst::State::Playing).map_err(|_| t("The microphone or the speakers cannot be opened").to_string())?; self.call.replace(Some(l)); self.mute(self.muted.load(Ordering::Relaxed)); Ok(())
    }
    pub fn leave(&self) { self.air.listen(None); self.stop(); self.unshare(); self.call.take(); self.ways.lock().unwrap().clear() }
    /// Muted means nothing leaves this computer, and nothing is worked out for nothing either.
    /// For tests: the made-up microphone is pulled out.
    #[cfg(feature = "film")] pub fn pull(&self, y: bool) { if let Some(m) = self.call.borrow().as_ref().and_then(|l| l.pipe.by_name("pretend")) { m.set_property("volume", if y { 0.0 } else { 0.6 }) } }
    pub fn mute(&self, y: bool) { self.muted.store(y, Ordering::Relaxed); if let Some(g) = self.call.borrow().as_ref().and_then(|l| l.pipe.by_name("gate")) { g.set_property("drop", y) } }
    /// Somebody stood up: their way into the mix goes away.
    pub fn gone(&self, who: &Public) { let old: Vec<_> = { let mut w = self.ways.lock().unwrap(); let v: Vec<_> = w.keys().filter(|k| k.0 == *who).copied().collect(); for k in &v { w.remove(k); } v }; if let Some(l) = &*self.call.borrow() && let Some(mix) = l.pipe.by_name("mix") { for (w, k) in old { gone(&l.pipe, &mix, &format!("from-{k}-{}", hex(&w))) } } }
    pub fn deafen(&self, y: bool) { self.loud.lock().unwrap().deaf = y; self.volumes() }
    pub fn voice_volume(&self, who: Public, v: f64) { self.loud.lock().unwrap().voices.insert(who, v); self.volumes() }
    pub fn music_volume(&self, v: f64) { self.loud.lock().unwrap().music = v; self.volumes() }
    pub fn show_volume(&self, v: f64) { self.loud.lock().unwrap().show = v; self.volumes() }
    fn volumes(&self) { let ways: Vec<_> = self.ways.lock().unwrap().keys().copied().collect(); if let Some(l) = &*self.call.borrow() { for (w, k) in ways { if let Some(e) = l.pipe.by_name(&format!("from-{k}-{}", hex(&w))).and_downcast::<gst::Bin>().and_then(|b| b.by_name("vol")) { let v = self.loud.lock().unwrap().of(&w, k); e.set_property("volume", v) } } } }

    /// Another microphone or speaker in the middle of a call.
    pub fn renew(&self) -> Result<(), String> { if self.call.take().is_none() { return Ok(()) } self.join() }
    /// You hear yourself, a moment later, the way the friend would.
    pub fn trial(&self, on: bool) -> Result<(), String> {
        self.trial.take(); if !on || self.call.borrow().is_some() { return Ok(()) } gst::init().map_err(|e| e.to_string())?; let n = self.clean.get(); let wash = if gst::ElementFactory::find("webrtcdsp").is_some() { format!("webrtcdsp echo-cancel=false noise-suppression={n} noise-suppression-level=high gain-control=true high-pass-filter=true ! ") } else { String::new() };
        let mic = if fake() { "audiotestsrc is-live=true wave=ticks tick-interval=300000000 volume=0.6".to_string() } else { format!("pulsesrc {}client-name=Alcove", chosen(&self.mic.borrow(), "Audio/Source")) };
        let l = self.line(&format!("{mic} ! audioconvert ! audioresample ! audio/x-raw,format=S16LE,rate=48000,channels=1 ! {wash}level name=mylevel interval=60000000 ! audioconvert ! queue max-size-time=3000000000 max-size-bytes=0 max-size-buffers=0 min-threshold-time=900000000 ! {}", speaker("Alcove", &chosen(&self.out.borrow(), "Audio/Sink"))), false)?;
        l.pipe.set_state(gst::State::Playing).map_err(|_| t("The microphone or the speakers cannot be opened").to_string())?; self.trial.replace(Some(l)); Ok(())
    }
    /// A small soft sound: two short tones, up when somebody comes, down when they go, one for a message.
    /// One of Alcove's own sounds. They are made by tools/tones.py.
    pub fn tone(&self, name: &str) {
        let (b, long): (&'static [u8], u64) = match name { "join" => (include_bytes!("../data/tones/join.ogg"), 1700), "leave" => (include_bytes!("../data/tones/leave.ogg"), 1600), "came" => (include_bytes!("../data/tones/came.ogg"), 1300), "went" => (include_bytes!("../data/tones/went.ogg"), 1300), "live" => (include_bytes!("../data/tones/live.ogg"), 2100), "unlive" => (include_bytes!("../data/tones/unlive.ogg"), 1600), "send" => (include_bytes!("../data/tones/send.ogg"), 750), "channel" => (include_bytes!("../data/tones/channel.ogg"), 700), "seen" => (include_bytes!("../data/tones/seen.ogg"), 1050), "unseen" => (include_bytes!("../data/tones/unseen.ogg"), 1000), "calling" => (include_bytes!("../data/tones/calling.ogg"), 1700), "ring" => (include_bytes!("../data/tones/ring.ogg"), 3200), _ => (include_bytes!("../data/tones/message.ogg"), 950) };
        if gst::init().is_err() { return } let s = format!("appsrc name=in format=bytes ! oggdemux ! vorbisdec ! audioconvert ! audioresample ! {}", speaker("Alcove", &chosen(&self.out.borrow(), "Audio/Sink"))); let Ok(p) = gst::parse::launch(&s) else { return }; let Some(a) = p.downcast_ref::<gst::Pipeline>().and_then(|p| p.by_name("in")).and_downcast::<gst_app::AppSrc>() else { return };
        let _ = p.set_state(gst::State::Playing); let _ = a.push_buffer(gst::Buffer::from_slice(b)); let _ = a.end_of_stream(); 
        #[cfg(feature = "film")] { let (q, n) = (p.downgrade(), name.to_string()); glib::timeout_add_local_once(std::time::Duration::from_millis(500), move || if let Some(p) = q.upgrade() { eprintln!("tone {n} {}", p.query_position::<gst::ClockTime>().map_or(0, |x| x.mseconds())) }); }
        if name == "ring" { if let Some(o) = self.ringing.replace(Some(p.clone())) { let _ = o.set_state(gst::State::Null); } } glib::timeout_add_local_once(std::time::Duration::from_millis(long + 500), move || { let _ = p.set_state(gst::State::Null); });
    }
    /// Somebody rings: your own sound, over and over, or Alcove's. The place of the last one that was started.
    pub fn ring(&self, own: Option<&std::path::Path>) -> bool {
        self.ring_off(); let Some(f) = own.filter(|f| f.exists()) else { return false }; if gst::init().is_err() { return false }
        let Ok(p) = gst::parse::launch(&format!("filesrc name=f ! decodebin ! audioconvert ! audioresample ! volume volume=0.7 ! {}", speaker("Alcove", &chosen(&self.out.borrow(), "Audio/Sink")))) else { return false }; let Ok(p) = p.downcast::<gst::Pipeline>() else { return false }; if let Some(e) = p.by_name("f") { e.set_property("location", f.to_string_lossy().as_ref()) }
        let (tell, x) = (self.tell.clone(), p.downgrade()); let watch = p.bus().and_then(|b| b.add_watch_local(move |_, m| { match m.view() { gst::MessageView::Eos(_) => if let Some(p) = x.upgrade() { let _ = p.seek_simple(gst::SeekFlags::FLUSH, gst::ClockTime::ZERO); }, gst::MessageView::Error(_) => tell(Event::NoRing), _ => {} } glib::ControlFlow::Continue }).ok());
        let ok = p.set_state(gst::State::Playing).is_ok(); self.rings.replace(Some((p, watch))); ok
    }
    /// For tests.
    #[cfg(feature = "film")] pub fn ring_plays(&self) -> bool { self.rings.borrow().as_ref().is_some_and(|(p, _)| p.query_position::<gst::ClockTime>().is_some_and(|x| x.mseconds() > 0)) }
    pub fn ring_off(&self) { if let Some(p) = self.ringing.take() { let _ = p.set_state(gst::State::Null); } if let Some((p, _w)) = self.rings.take() { let _ = p.set_state(gst::State::Null); } }

    /// Plays something for both. A file is heard here too; an app is already heard here.
    pub fn play(&self, p: &Play) -> Result<(), String> {
        self.stop(); let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\""); let send = "opusenc bitrate=160000 audio-type=generic frame-size=20 ! rtpopuspay pt=97 ! appsink name=out sync=true max-buffers=50"; let raw = "audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2";
        let s = match p { Play::File(f) => format!("filesrc location=\"{}\" ! decodebin3 ! {raw} ! tee name=t t. ! queue ! {send} t. ! queue ! volume volume={:.2} ! {}", q(&f.to_string_lossy()), self.loud.lock().unwrap().music, speaker("Alcove", &chosen(&self.out.borrow(), "Audio/Sink"))),
            // never let PipeWire pick something else, such as the microphone, when the app goes away
            Play::App(a) => format!("pipewiresrc target-object=\"{}\" do-timestamp=true client-name=Alcove stream-properties=\"props,node.dont-reconnect=true,node.dont-fallback=true,node.dont-move=true,media.role=Music\" ! {raw} ! {}", q(&a.serial), send.replace("sync=true", "sync=false")) };
        let l = self.line(&s, true)?; self.sew[0].lock().unwrap().first = None; self.outlet(&l, MUSIC); begin(&l.pipe); self.song.replace(Some(l)); Ok(())
    }
    pub fn stop(&self) { self.song.take(); }

    /// The sound that goes with a stream: one app, or everything that is heard here except Alcove itself, so that nobody hears themselves.
    pub fn share(&self, only: Option<String>) -> Result<(), String> {
        self.unshare(); gst::init().map_err(|e| e.to_string())?; let pipe = gst::parse::launch("audiomixer name=mix force-live=true ignore-inactive-pads=true latency=20000000 ! audioconvert ! audio/x-raw,rate=48000,channels=2 ! opusenc bitrate=192000 audio-type=generic frame-size=20 ! rtpopuspay pt=98 ! appsink name=out sync=false max-buffers=50 audiotestsrc is-live=true wave=silence ! audio/x-raw,rate=48000,channels=2 ! mix.").map_err(|e| e.to_string())?.downcast::<gst::Pipeline>().map_err(|_| "no pipeline")?;
        // an app that stops only takes its own part with it
        let mix = pipe.by_name("mix").ok_or("no mixer")?; 
        let (pw, mw) = (pipe.downgrade(), mix.downgrade()); let watch = pipe.bus().ok_or("no bus")?.add_watch_local(move |_, m| { if let gst::MessageView::Error(e) = m.view() { let mut o = e.src().cloned(); while let Some(x) = o { if x.name().starts_with("app-") { if let (Some(p), Some(m)) = (pw.upgrade(), mw.upgrade()) { gone(&p, &m, &x.name()) } break } o = x.parent() } } glib::ControlFlow::Continue }).map_err(|e| e.to_string())?;
        let l = Line { pipe, _watch: watch, far: true };
        self.sew[1].lock().unwrap().first = None; self.outlet(&l, SHOW); l.pipe.set_state(gst::State::Playing).map_err(|_| "no sound".to_string())?; let (tx, rx) = async_channel::unbounded(); let child = listen_for_apps(tx)?; let (pw, mw) = (l.pipe.downgrade(), mix.downgrade());
        glib::spawn_future_local(async move { while let Ok((on, a)) = rx.recv().await { let (Some(pipe), Some(mix)) = (pw.upgrade(), mw.upgrade()) else { return }; let name = format!("app-{}", a.serial); if !on { gone(&pipe, &mix, &name); continue } if only.as_ref().is_some_and(|o| match o.strip_prefix("pid:").and_then(|g| g.parse().ok()) { Some(g) => !crate::games::within(a.pid, g), None => *o != a.name }) || pipe.by_name(&name).is_some() { continue }
            let s = format!("pipewiresrc target-object=\"{}\" do-timestamp=true client-name=Alcove stream-properties=\"props,node.dont-reconnect=true,node.dont-fallback=true,node.dont-move=true,media.role=Music\" ! queue ! audioconvert ! audioresample ! capsfilter caps=audio/x-raw,rate=48000,channels=2", a.serial);
            match gst::parse::bin_from_description(&s, true) { Err(e) => eprintln!("alcove: the sound of {}: {e}", a.name), Ok(b) => { b.set_property("name", &name); if pipe.add(&b).is_ok() && b.link(&mix).is_ok() { begin(&b) } } } } });
        self.show.replace(Some(Shared { _line: l, child })); Ok(())
    }
    pub fn unshare(&self) { self.show.take(); }
    #[cfg(feature = "film")] pub fn live(&self) -> bool { self.call.borrow().is_some() }
    #[cfg(feature = "film")] pub fn sharing(&self) -> usize { self.show.borrow().as_ref().map_or(0, |s| s._line.pipe.iterate_elements().into_iter().flatten().filter(|e| e.name().starts_with("app-")).count()) }

    /// The soundboard: a few of our own, and whatever you put in the folder.
    pub fn board(&self) -> Vec<(String, PathBuf)> {
        let own: [(&str, &[u8]); 4] = [("Pop", include_bytes!("../data/sounds/Pop.ogg")), ("Boing", include_bytes!("../data/sounds/Boing.ogg")), ("Ba dum tss", include_bytes!("../data/sounds/Ba dum tss.ogg")), ("Air horn", include_bytes!("../data/sounds/Air horn.ogg"))]; if !self.folder.join(".made").exists() { for (n, b) in own { let _ = std::fs::write(self.folder.join(format!("{n}.ogg")), b); } let _ = std::fs::write(self.folder.join(".made"), ""); }
        let mut v: Vec<_> = std::fs::read_dir(&self.folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).filter_map(|p| Some((p.file_stem()?.to_str()?.to_string(), p.clone()))).filter(|x| !x.0.starts_with('.')).collect(); v.sort_by_key(|x| x.0.to_lowercase()); v
    }
    pub fn add(&self, f: &std::path::Path) -> Result<(), String> { let n = f.file_name().ok_or("no name")?; if std::fs::metadata(f).map_err(|e| e.to_string())?.len() > 8 << 20 { return Err(t("That sound is too big. 8 MB is the most.").into()) } std::fs::copy(f, self.folder.join(n)).map(|_| ()).map_err(|e| e.to_string()) }
    pub fn remove(&self, f: &std::path::Path) { if f.parent() == Some(&self.folder) { let _ = std::fs::remove_file(f); } }
}

/// The sound of a stream, and the little program that tells which apps come and go.
struct Shared { _line: Line, child: std::process::Child }
impl Drop for Shared { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
fn listen_for_apps(tx: async_channel::Sender<(bool, App)>) -> Result<std::process::Child, String> {
    let mut c = std::process::Command::new("pw-dump").arg("--monitor").stdout(std::process::Stdio::piped()).spawn().map_err(|_| t("pw-dump is missing, so the sound cannot be shared").to_string())?; let out = c.stdout.take().ok_or("no answer")?;
    std::thread::spawn(move || { let mut known: std::collections::HashMap<u64, App> = Default::default(); for v in serde_json::Deserializer::from_reader(std::io::BufReader::new(out)).into_iter::<Vec<serde_json::Value>>() { let Ok(v) = v else { return }; for n in v { let id = n["id"].as_u64().unwrap_or(0); if n["info"].is_null() { if let Some(a) = known.remove(&id) && tx.send_blocking((false, a)).is_err() { return } } else if let Some(a) = app(&n) && !known.contains_key(&id) { known.insert(id, a.clone()); if tx.send_blocking((true, a)).is_err() { return } } } } }); Ok(c)
}
/// Microphones and speakers: (kind, what the system calls it, what people call it).
pub fn devices() -> Vec<(String, String, String)> { let Ok(o) = std::process::Command::new("pw-dump").output() else { return vec![] }; let Ok(serde_json::Value::Array(all)) = serde_json::from_slice(&o.stdout) else { return vec![] }; all.iter().filter_map(|n| { let p = &n["info"]["props"]; let g = |k: &str| p[k].as_str().unwrap_or("").to_string(); let c = g("media.class"); (c == "Audio/Source" || c == "Audio/Sink").then(|| { let d = g("node.description"); (c, g("node.name"), if d.is_empty() { g("node.name") } else { d }) }) }).collect() }
fn app(n: &serde_json::Value) -> Option<App> { let p = &n["info"]["props"]; let g = |k: &str| p[k].as_str().unwrap_or("").to_string(); if g("media.class") != "Stream/Output/Audio" { return None } let name = [g("application.name"), g("node.name")].into_iter().find(|s| !s.is_empty()).filter(|n| n != "Alcove")?; let pid = p["application.process.id"].as_u64().or_else(|| g("application.process.id").parse().ok()).unwrap_or(0) as u32; Some(App { name, pid, what: g("media.name"), serial: p["object.serial"].as_u64().map(|x| x.to_string()).unwrap_or_else(|| g("object.serial")) }) }

/// What is playing on this computer right now.
pub fn apps() -> Vec<App> {
    let Ok(o) = std::process::Command::new("pw-dump").output() else { return vec![] }; let Ok(serde_json::Value::Array(all)) = serde_json::from_slice(&o.stdout) else { return vec![] }; all.iter().filter_map(app).collect()
}
