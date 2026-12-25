//! Streaming a screen or a window, and watching one. The system's own dialog asks what may be seen, the graphics card packs
//! the pictures, and nothing at all is made or sent until the friend watches.
use crate::words::t;
use alcove_core::{film::Film, keys::Public};
use gst::{glib, prelude::*};
use gtk::{gdk, gio, gio::prelude::*};
use std::{cell::{Cell, RefCell}, collections::HashMap, os::fd::{AsRawFd, OwnedFd}, rc::Rc, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU32, Ordering}}, time::{Duration, Instant}};

const PORTAL: &str = "org.freedesktop.portal.Desktop"; const DESK: &str = "/org/freedesktop/portal/desktop"; const CAST: &str = "org.freedesktop.portal.ScreenCast";
type Dict = HashMap<String, glib::Variant>;
fn opts(v: &[(&str, glib::Variant)]) -> glib::Variant { let d = glib::VariantDict::new(None); for (k, x) in v { d.insert_value(k, x) } d.end() }

/// What was picked in the system's dialog. The picture comes through a door only the system can open, and closes with it.
pub struct Picked { bus: gio::DBusConnection, session: String, node: u32, /// Asked of GNOME itself, for a game whose window is known: no dialog.
    direct: bool, /// Lets the same window be picked again without asking, when it was asked for.
    pub token: Option<String> }
impl Picked { fn owner(&self) -> (&'static str, &'static str, &'static str) { if self.direct { (MUTTER, "org.gnome.Mutter.ScreenCast.Session", "Stop") } else { (PORTAL, "org.freedesktop.portal.Session", "Close") } } }
impl Drop for Picked { fn drop(&mut self) { let (who, face, end) = self.owner(); self.bus.call(Some(who), &self.session, face, end, None, None, gio::DBusCallFlags::NONE, 2000, gio::Cancellable::NONE, |_| ()); } }
/// Asks one thing of the portal and waits for the answer. None: the person said no.
async fn ask(bus: &gio::DBusConnection, method: &str, args: impl Fn(&str) -> glib::Variant) -> Result<Option<Dict>, String> {
    thread_local! { static NR: Cell<u32> = const { Cell::new(0) }; } let token = format!("alcove{}_{}", std::process::id(), NR.replace(NR.get() + 1)); let me = bus.unique_name().ok_or("no bus name")?.trim_start_matches(':').replace('.', "_"); let path = format!("{DESK}/request/{me}/{token}"); let (tx, rx) = async_channel::bounded(1);
    let sub = bus.subscribe_to_signal(Some(PORTAL), Some("org.freedesktop.portal.Request"), Some("Response"), Some(&path), None, gio::DBusSignalFlags::NONE, move |s| { let _ = tx.try_send(s.parameters.clone()); });
    bus.call_future(Some(PORTAL), DESK, CAST, method, Some(&args(&token)), None, gio::DBusCallFlags::NONE, -1).await.map_err(|e| e.to_string())?; let r = rx.recv().await.map_err(|e| e.to_string())?; drop(sub);
    let (code, d) = r.get::<(u32, Dict)>().ok_or("a strange answer")?; Ok((code == 0).then_some(d))
}
const MUTTER: &str = "org.gnome.Mutter.ScreenCast";
/// The window of a game, without any dialog. Alcove's little GNOME extension says which window it is, and GNOME gives its
/// picture. None: no GNOME, no extension, or no window; then the system's dialog is used instead.
pub async fn of_game(processes: Vec<u32>, kind: &str) -> Option<Picked> {
    let bus = gio::bus_get_future(gio::BusType::Session).await.ok()?; let call = async |who: &str, at: &str, face: &str, what: &str, args: Option<glib::Variant>| bus.call_future(Some(who), at, face, what, args.as_ref(), None, gio::DBusCallFlags::NONE, 4000).await.inspect_err(|e| eprintln!("alcove: {what}: {e}")).ok();
    let path = |v: glib::Variant| v.child_value(0).str().map(str::to_string);
    let window = call("org.gnome.Shell", "/io/github/dazfasta/Alcove/Windows", "io.github.dazfasta.Alcove.Windows", "Of", Some((processes, kind).to_variant())).await?.child_value(0).get::<u64>().filter(|w| *w > 0)?;
    let session = path(call(MUTTER, "/org/gnome/Mutter/ScreenCast", MUTTER, "CreateSession", Some(glib::Variant::tuple_from_iter([opts(&[])]))).await?)?; let mut p = Picked { bus: bus.clone(), session: session.clone(), node: 0, direct: true, token: None };
    let stream = path(call(MUTTER, &session, "org.gnome.Mutter.ScreenCast.Session", "RecordWindow", Some(glib::Variant::tuple_from_iter([opts(&[("window-id", window.to_variant()), ("cursor-mode", 1u32.to_variant())])]))).await?)?;
    let (tx, rx) = async_channel::bounded(1); let _sub = bus.subscribe_to_signal(Some(MUTTER), Some("org.gnome.Mutter.ScreenCast.Stream"), Some("PipeWireStreamAdded"), Some(&stream), None, gio::DBusSignalFlags::NONE, move |s| { let _ = tx.try_send(s.parameters.child_value(0).get::<u32>().unwrap_or(0)); });
    call(MUTTER, &session, "org.gnome.Mutter.ScreenCast.Session", "Start", None).await?;
    p.node = glib::future_with_timeout(Duration::from_secs(4), rx.recv()).await.ok()?.ok().filter(|n| *n > 0)?; Some(p)
}
/// The system's own dialog: which screen, or which window?
pub async fn pick(again: Option<Option<String>>) -> Result<Option<Picked>, String> {
    let bus = gio::bus_get_future(gio::BusType::Session).await.map_err(|e| e.to_string())?; let s = |x: &str| x.to_variant(); let path = |p: &str| glib::variant::ObjectPath::try_from(p.to_string()).expect("a path").to_variant();
    let Some(d) = ask(&bus, "CreateSession", |k| glib::Variant::tuple_from_iter([opts(&[("handle_token", s(k)), ("session_handle_token", s(k))])])).await? else { return Ok(None) }; let session = d.get("session_handle").and_then(|v| v.str().map(str::to_string)).ok_or("no session")?; let mut p = Picked { bus: bus.clone(), session: session.clone(), node: 0, direct: false, token: None };
    let Some(_) = ask(&bus, "SelectSources", |k| { let mut o = vec![("handle_token", s(k)), ("types", 3u32.to_variant()), ("cursor_mode", 2u32.to_variant()), ("multiple", false.to_variant())]; if let Some(a) = &again { o.push(("persist_mode", 2u32.to_variant())); if let Some(t) = a { o.push(("restore_token", s(t))) } } glib::Variant::tuple_from_iter([path(&session), opts(&o)]) }).await? else { return Ok(None) };
    #[cfg(feature = "film")] if std::env::var_os("ALCOVE_DRY").is_some() { return Err("everything up to the dialog is fine".into()) }
    let Some(d) = ask(&bus, "Start", |k| glib::Variant::tuple_from_iter([path(&session), s(""), opts(&[("handle_token", s(k))])])).await? else { return Ok(None) };
    p.node = d.get("streams").filter(|v| v.n_children() > 0).and_then(|v| v.child_value(0).child_value(0).get::<u32>()).ok_or("no picture")?; p.token = d.get("restore_token").and_then(|v| v.str().map(str::to_string)); Ok(Some(p))
}
impl Picked {
    /// For tests: a hidden screen, without the dialog.
    pub fn test(node: u32) -> Self { Picked { bus: gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).expect("a bus"), session: "/none".into(), node, direct: false, token: None } }
    async fn door(&self) -> Result<Option<OwnedFd>, String> {
        if self.direct || self.session == "/none" { return Ok(None) } let a = glib::Variant::tuple_from_iter([glib::variant::ObjectPath::try_from(self.session.clone()).expect("a path").to_variant(), opts(&[])]);
        let (_, l) = self.bus.call_with_unix_fd_list_future(Some(PORTAL), DESK, CAST, "OpenPipeWireRemote", Some(&a), None, gio::DBusCallFlags::NONE, 5000, None::<&gio::UnixFDList>).await.map_err(|e| e.to_string())?; let l = l.ok_or("no door")?; Ok(Some(l.get(0).map_err(|e| e.to_string())?))
    }
    /// Calls back when the system, or the person at the top of the screen, stops the sharing.
    pub fn when_closed(&self, f: impl Fn() + 'static) -> gio::SignalSubscription { let (who, face, _) = self.owner(); self.bus.subscribe_to_signal(Some(who), Some(face), Some("Closed"), Some(&self.session), None, gio::DBusSignalFlags::NONE, move |_| f()) }
}

/// One way to pack pictures: the element, what comes before it, how it is set, and how its bitrate is counted.
struct Way { name: &'static str, before: &'static str, set: &'static str, unit: u32 }
const WAYS: [Way; 7] = [
    // as it is, straight into the card. Not by way of OpenGL: with the window drawn by it too, the driver lets only every second picture through
    Way { name: "nvh264enc", before: "", set: "rc-mode=cbr zerolatency=true preset=p4 tune=ultra-low-latency gop-size=-1 bframes=0", unit: 1000 },
    Way { name: "vah264enc", before: "vapostproc ! capsfilter name=size ! ", set: "rate-control=cbr b-frames=0 ref-frames=1 key-int-max=1024 target-usage=6", unit: 1000 },
    Way { name: "vah264lpenc", before: "vapostproc ! capsfilter name=size ! ", set: "rate-control=cbr b-frames=0 ref-frames=1 key-int-max=1024 target-usage=6", unit: 1000 },
    // made smaller first, or by way of ordinary memory if the first way does not work out
    Way { name: "nvh264enc", before: "videoconvertscale n-threads=4 ! capsfilter name=size ! ", set: "rc-mode=cbr zerolatency=true preset=p4 tune=ultra-low-latency gop-size=-1 bframes=0", unit: 1000 },
    Way { name: "vah264enc", before: "videoconvertscale n-threads=4 ! capsfilter name=size ! ", set: "rate-control=cbr b-frames=0 ref-frames=1 key-int-max=1024", unit: 1000 },
    // and without a card
    Way { name: "x264enc", before: "videoconvertscale n-threads=4 ! capsfilter name=size ! ", set: "tune=zerolatency speed-preset=superfast key-int-max=1024", unit: 1000 },
    Way { name: "openh264enc", before: "videoconvertscale n-threads=4 ! capsfilter name=size ! ", set: "complexity=low rate-control=bitrate gop-size=1024", unit: 1 },
];
impl Way { /// Cannot make the picture smaller.
    fn plain(&self) -> bool { self.before.is_empty() }
    fn slow(&self) -> bool { matches!(self.name, "x264enc" | "openh264enc") }
    fn size(&self, w: i32, h: i32, most: i32) -> String { let k = (most as f64 / h as f64).min(4096.0 / w as f64).min(1.0); let e = |v: i32| ((v as f64 * k / 2.0).round() as i32 * 2).max(32); let kind = if self.before.starts_with("va") { "video/x-raw(memory:VAMemory),format=NV12" } else if self.name == "openh264enc" { "video/x-raw,format=I420" } else { "video/x-raw,format=NV12" }; format!("{kind},width={},height={},pixel-aspect-ratio=1/1", e(w), e(h)) } }
/// Bits per second for a good picture.
fn rate(h: u32, fps: u32) -> u32 { ((h as f64 * h as f64 * 16.0 / 9.0 * fps as f64 * 0.11) as u32).clamp(2_000_000, 50_000_000) }

/// `far`: PipeWire can take its time, so it starts and stops away from the thread of the window. The door closes when it has stopped.
struct Run { pipe: gst::Pipeline, _watch: gst::bus::BusWatchGuard, door: Option<OwnedFd>, far: bool }
impl Drop for Run { fn drop(&mut self) { if self.far { let d = self.door.take(); self.pipe.call_async(move |p| { let _ = p.set_state(gst::State::Null); drop(d) }) } else { let _ = self.pipe.set_state(gst::State::Null); } } }
fn whole_please(p: &gst::Pipeline) { if let Some(o) = p.by_name("out") { let s = gst::Structure::builder("GstForceKeyUnit").field("all-headers", true).field("count", 0u32).build(); o.send_event(gst::event::CustomUpstream::new(s)); } }

/// My stream. It rests until somebody watches.
pub struct Caster { film: Film, pub picked: Picked, pub height: u32, pub fps: u32, run: RefCell<Option<Run>>, nr: Cell<u32>, wrong: Box<dyn Fn(String)>, pub way: Cell<&'static str>, pub now: Cell<u32>, tall: Arc<AtomicU32>, big: Arc<AtomicBool>, pub seen: Arc<[AtomicU32; 2]> }
impl Caster {
    pub fn new(film: Film, picked: Picked, height: u32, fps: u32, wrong: impl Fn(String) + 'static) -> Rc<Self> { Rc::new(Caster { film, picked, height, fps, run: RefCell::default(), nr: Cell::new(0), wrong: Box::new(wrong), way: Cell::new(""), now: Cell::new(0), tall: Default::default(), big: Default::default(), seen: Default::default() }) }
    pub fn stop(&self) { self.nr.set(self.nr.get() + 1); self.run.take(); self.film.clear(); self.now.set(0) }
    pub fn whole(&self) { if let Some(r) = &*self.run.borrow() { whole_please(&r.pipe) } }
    /// Somebody watches, and wants it no higher than this.
    pub fn start(self: &Rc<Self>, most: u32) { self.stop(); self.attempt(0, most.clamp(240, 9999).min(self.height)) }
    fn attempt(self: &Rc<Self>, from: usize, most: u32) {
        let nr = self.nr.get(); let me = self.clone(); let _ = gst::init(); let only = std::env::var("ALCOVE_WAY").ok();
        glib::spawn_future_local(async move {
            let Some((i, way)) = WAYS.iter().enumerate().skip(from).find(|(i, w)| only.as_ref().is_none_or(|o| *o == i.to_string()) && gst::ElementFactory::find(w.name).is_some()) else { return (me.wrong)(t("This computer cannot pack the stream. Install the GStreamer plugins for your graphics card.").into()) };
            let door = match me.picked.door().await { Ok(d) => d, Err(e) => return (me.wrong)(e) }; if me.nr.get() != nr { return }
            match me.build(way, most, door) { Err(e) => { eprintln!("alcove: {}: {e}", way.name); me.attempt(i + 1, most) } Ok((r, made)) => {
                me.way.set(way.name); let bad = r.1; me.run.replace(Some(r.0)); let first = Instant::now(); let mut now = rate(me.tall.load(Ordering::Relaxed).max(240), me.fps); me.now.set(now); let mut calm = Instant::now();
                loop { glib::timeout_future(Duration::from_millis(200)).await; if me.nr.get() != nr { return } if me.big.load(Ordering::Relaxed) { me.run.take(); return me.attempt(i + 1, most) } let e = bad.lock().unwrap().take(); let none = made.load(Ordering::Relaxed) == 0;
                    if let Some(e) = &e && !none { me.stop(); return (me.wrong)(e.clone()) } if e.is_some() || none && first.elapsed() > Duration::from_secs(4) { eprintln!("alcove: {} gave nothing {}", way.name, e.unwrap_or_default()); me.run.take(); return me.attempt(i + 1, most) }
                    // as good as the line can carry: down at once when pictures pile up, up again little by little
                    let (age, rtt) = me.film.lag(); let old = now; let top = { let k = rate(me.tall.load(Ordering::Relaxed).max(240), me.fps); if way.slow() { k.min(6_000_000) } else { k } }; if age > rtt + Duration::from_millis(130) { if calm.elapsed() > Duration::from_millis(500) { now = (now as f64 * 0.7) as u32 } calm = Instant::now() } else if calm.elapsed() > Duration::from_secs(2) && now < top { now = (now as f64 * 1.12) as u32; calm = Instant::now() - Duration::from_millis(1000) } now = now.clamp(700_000.min(top), top);
                    if now != old { me.now.set(now); if let Some(r) = &*me.run.borrow() && let Some(e) = r.pipe.by_name("enc") { e.set_property("bitrate", now / way.unit) } } }
            } }
        });
    }
    #[allow(clippy::type_complexity)]
    fn build(&self, way: &'static Way, most: u32, door: Option<OwnedFd>) -> Result<((Run, Arc<Mutex<Option<String>>>), Arc<AtomicU32>), String> {
        let fd = door.as_ref().map_or(String::new(), |d| format!("fd={} ", d.as_raw_fd())); let fps = if way.slow() { self.fps.min(30) } else { self.fps };
        let s = format!("pipewiresrc name=src {fd}path={} do-timestamp=true keepalive-time=500 ! video/x-raw ! queue name=q max-size-buffers=2 max-size-bytes=0 max-size-time=0 leaky=downstream ! videocrop name=crop ! {}{} name=enc bitrate={} {} ! h264parse config-interval=-1 ! video/x-h264,stream-format=byte-stream,alignment=au ! appsink name=out sync=false max-buffers=4", self.picked.node, way.before, way.name, rate(most.min(1080), fps) / way.unit, way.set);
        let pipe = gst::parse::launch(&s).map_err(|e| e.to_string())?.downcast::<gst::Pipeline>().map_err(|_| "no pipeline")?; let get = |n: &str| pipe.by_name(n).ok_or("a part is missing"); let (size, crop, src) = (pipe.by_name("size"), get("crop")?, get("src")?); let shape = Arc::new(Mutex::new((0i32, 0i32, (0i32, 0i32, 0i32, 0i32))));
        // the size follows what is shown: a window can grow while it is streamed. Of a window only the window is sent, not the empty room around it
        let (gap, last) = (Duration::from_nanos(1_000_000_000 / fps as u64), Mutex::new(None::<Instant>)); let fit = { let (size, tall, big) = (size.map(|s| s.downgrade()), self.tall.clone(), self.big.clone()); tall.store(0, Ordering::Relaxed); big.store(false, Ordering::Relaxed); move |w: i32, h: i32| if way.plain() { tall.store(h as u32, Ordering::Relaxed); big.store(h > most as i32 || w > 4096 || w % 2 + h % 2 > 0, Ordering::Relaxed) } else if let Some(s) = size.as_ref().and_then(|s| s.upgrade()) && let Ok(c) = way.size(w, h, most as i32).parse::<gst::Caps>() { tall.store(c.structure(0).and_then(|s| s.get::<i32>("height").ok()).unwrap_or(0) as u32, Ordering::Relaxed); s.set_property("caps", c) } };
        let (crop, seen) = (crop.downgrade(), self.seen.clone()); src.static_pad("src").ok_or("no pad")?.add_probe(gst::PadProbeType::BUFFER | gst::PadProbeType::EVENT_DOWNSTREAM, move |_, i| { let mut st = shape.lock().unwrap(); match &i.data {
            Some(gst::PadProbeData::Event(e)) => if let gst::EventView::Caps(c) = e.view() && let Some(s) = c.caps().structure(0) && let (Ok(w), Ok(h)) = (s.get::<i32>("width"), s.get::<i32>("height")) { *st = (w, h, (0, 0, w, h)); if let Some(c) = crop.upgrade() { for k in ["left", "top", "right", "bottom"] { c.set_property(k, 0) } } fit(w, h) },
            Some(gst::PadProbeData::Buffer(b)) => {
                let now = Instant::now(); let mut l = last.lock().unwrap(); seen[0].fetch_add(1, Ordering::Relaxed); if let Some(t) = *l { if now - t < gap.mul_f64(0.8) { return gst::PadProbeReturn::Drop } *l = Some(if now - t < gap * 3 { t + gap } else { now }) } else { *l = Some(now) }
                if let Some(m) = b.iter_meta::<gst_video::VideoCropMeta>().next() { let r = m.rect(); let (w, h) = (st.0, st.1); let r = (r.0 as i32, r.1 as i32, r.2 as i32, r.3 as i32); if r != st.2 && r.2 >= 16 && r.3 >= 16 && r.0 + r.2 <= w && r.1 + r.3 <= h { st.2 = r; fit(r.2, r.3); if let Some(c) = crop.upgrade() { c.set_property("left", r.0); c.set_property("top", r.1); c.set_property("right", w - r.0 - r.2); c.set_property("bottom", h - r.1 - r.3) } } }
            } _ => {} } gst::PadProbeReturn::Ok });
        let (film, made, weak, asked) = (self.film.clone(), Arc::new(AtomicU32::new(0)), pipe.downgrade(), Mutex::new(Instant::now() - Duration::from_secs(9))); let (m, sn) = (made.clone(), self.seen.clone());
        get("out")?.downcast::<gst_app::AppSink>().map_err(|_| "no way out")?.set_callbacks(gst_app::AppSinkCallbacks::builder().new_sample(move |s| { let x = s.pull_sample().map_err(|_| gst::FlowError::Eos)?; let b = x.buffer().ok_or(gst::FlowError::Error)?; m.fetch_add(1, Ordering::Relaxed); sn[1].fetch_add(1, Ordering::Relaxed); let whole = !b.flags().contains(gst::BufferFlags::DELTA_UNIT); let data = b.map_readable().map_err(|_| gst::FlowError::Error)?.to_vec();
            if !film.send(whole, b.pts().map_or(0, |p| p.useconds()), data) { let mut a = asked.lock().unwrap(); if a.elapsed() > Duration::from_millis(300) { *a = Instant::now(); if let Some(p) = weak.upgrade() { p.call_async(whole_please) } } } Ok(gst::FlowSuccess::Ok) }).build());
        let bad = Arc::new(Mutex::new(None)); let b2 = bad.clone(); let watch = pipe.bus().ok_or("no bus")?.add_watch_local(move |_, m| { match m.view() { gst::MessageView::Error(e) => { b2.lock().unwrap().get_or_insert(e.error().to_string()); } gst::MessageView::Eos(_) => { b2.lock().unwrap().get_or_insert(t("The stream ended").into()); } _ => {} } glib::ControlFlow::Continue }).map_err(|e| e.to_string())?;
        pipe.call_async(|p| { let _ = p.set_state(gst::State::Playing); }); Ok(((Run { pipe, _watch: watch, door, far: true }, bad), made))
    }
}
/// What I stream, small, for myself: ten pictures a second beside the buttons of the call. It has a door of its own, so the stream does not notice it,
/// and if it does not work out there is simply no picture.
pub struct Peek { _run: Run }
impl Caster {
    pub async fn peek(self: &Rc<Self>, show: impl Fn(&gdk::Texture) + 'static) -> Option<Peek> {
        gst::init().ok()?; let door = self.picked.door().await.ok()?; let fd = door.as_ref().map_or(String::new(), |d| format!("fd={} ", d.as_raw_fd()));
        let s = format!("pipewiresrc name=src {fd}path={} do-timestamp=true keepalive-time=500 ! video/x-raw ! queue max-size-buffers=1 max-size-bytes=0 max-size-time=0 leaky=downstream ! videocrop name=crop ! videoconvertscale ! capsfilter name=size caps=video/x-raw,format=RGBx,width=480,height=270,pixel-aspect-ratio=1/1 ! appsink name=out sync=false max-buffers=1 drop=true", self.picked.node);
        let pipe = gst::parse::launch(&s).ok()?.downcast::<gst::Pipeline>().ok()?; let (src, crop, size) = (pipe.by_name("src")?, pipe.by_name("crop")?.downgrade(), pipe.by_name("size")?.downgrade()); let state = Mutex::new(((0i32, 0i32), (0i32, 0i32, 0i32, 0i32), None::<Instant>));
        let fit = move |w: i32, h: i32| if let Some(s) = size.upgrade() && w > 0 && h > 0 { let k = (480.0 / w as f64).min(270.0 / h as f64); let e = |v: i32| ((v as f64 * k / 2.0).round() as i32 * 2).max(16); s.set_property("caps", gst::Caps::builder("video/x-raw").field("format", "RGBx").field("width", e(w)).field("height", e(h)).field("pixel-aspect-ratio", gst::Fraction::new(1, 1)).build()) };
        src.static_pad("src")?.add_probe(gst::PadProbeType::BUFFER | gst::PadProbeType::EVENT_DOWNSTREAM, move |_, i| { let mut st = state.lock().unwrap(); match &i.data {
            Some(gst::PadProbeData::Event(e)) => if let gst::EventView::Caps(c) = e.view() && let Some(s) = c.caps().structure(0) && let (Ok(w), Ok(h)) = (s.get::<i32>("width"), s.get::<i32>("height")) { st.0 = (w, h); st.1 = (0, 0, w, h); if let Some(c) = crop.upgrade() { for k in ["left", "top", "right", "bottom"] { c.set_property(k, 0) } } fit(w, h) },
            Some(gst::PadProbeData::Buffer(b)) => {
                if st.2.is_some_and(|t| t.elapsed() < Duration::from_millis(95)) { return gst::PadProbeReturn::Drop } st.2 = Some(Instant::now());
                if let Some(m) = b.iter_meta::<gst_video::VideoCropMeta>().next() { let r = m.rect(); let r = (r.0 as i32, r.1 as i32, r.2 as i32, r.3 as i32); let (w, h) = st.0; if r != st.1 && r.2 >= 16 && r.3 >= 16 && r.0 + r.2 <= w && r.1 + r.3 <= h { st.1 = r; fit(r.2, r.3); if let Some(c) = crop.upgrade() { c.set_property("left", r.0); c.set_property("top", r.1); c.set_property("right", w - r.0 - r.2); c.set_property("bottom", h - r.1 - r.3) } } }
            } _ => {} } gst::PadProbeReturn::Ok });
        let (tx, rx) = async_channel::bounded::<gdk::Texture>(1); pipe.by_name("out")?.downcast::<gst_app::AppSink>().ok()?.set_callbacks(gst_app::AppSinkCallbacks::builder().new_sample(move |s| {
            let x = s.pull_sample().map_err(|_| gst::FlowError::Eos)?; let c = x.caps().and_then(|c| c.structure(0)).ok_or(gst::FlowError::Error)?; let (w, h) = (c.get::<i32>("width").unwrap_or(0), c.get::<i32>("height").unwrap_or(0)); let m = x.buffer().ok_or(gst::FlowError::Error)?.map_readable().map_err(|_| gst::FlowError::Error)?;
            if w > 0 && h > 0 && m.len() >= (w * h * 4) as usize { let _ = tx.try_send(gdk::MemoryTexture::new(w, h, gdk::MemoryFormat::R8g8b8x8, &glib::Bytes::from(m.as_slice()), w as usize * 4).upcast()); } Ok(gst::FlowSuccess::Ok) }).build());
        glib::spawn_future_local(async move { while let Ok(t) = rx.recv().await { show(&t) } });
        let watch = pipe.bus()?.add_watch_local(|_, m| { if let gst::MessageView::Error(e) = m.view() { eprintln!("alcove: my own picture: {}", e.error()) } glib::ControlFlow::Continue }).ok()?; pipe.call_async(|p| { let _ = p.set_state(gst::State::Playing); }); Some(Peek { _run: Run { pipe, _watch: watch, door, far: true } })
    }
}
impl Drop for Caster { fn drop(&mut self) { self.stop() } }

/// When the screen itself goes away (logging out), GTK ends the app from the main thread. The thread that draws streams does not wait for that:
/// it tries again without a pause and writes a line each time, for ever if the main thread is stuck. So it ends the app by itself.
/// Only when the connection is truly gone; a line that is full for a moment gives the same words.
fn end_with_the_screen() {
    unsafe extern "C" { fn gdk_wayland_display_get_wl_display(d: *mut std::ffi::c_void) -> *mut std::ffi::c_void; fn wl_display_get_error(d: *mut std::ffi::c_void) -> i32; fn _exit(code: i32) -> !; }
    let Some(d) = gdk::Display::default().filter(|d| d.type_().name() == "GdkWaylandDisplay") else { return }; let wl = unsafe { gdk_wayland_display_get_wl_display(glib::translate::ToGlibPtr::<*mut gdk::ffi::GdkDisplay>::to_glib_none(&d).0.cast()) } as usize; if wl == 0 { return }
    glib::log_set_handler(Some("GStreamer-GL"), glib::LogLevels::LEVEL_CRITICAL, false, false, move |domain, level, text| { if unsafe { wl_display_get_error(wl as *mut _) } != 0 { eprintln!("alcove: the screen is gone"); unsafe { _exit(1) } } glib::log_default_handler(domain, level, Some(text)) });
}

/// The friend's stream. Unpacked by the graphics card where there is one, and drawn without a detour.
pub struct Viewer { run: RefCell<Option<Run>>, film: Film, shown: Arc<AtomicU32>, ever: Arc<AtomicBool>, size: Arc<Mutex<(i32, i32)>>, pub way: Cell<&'static str> }
/// Ways to unpack, best first: straight from the card to the window, by way of memory, and without a card.
const READERS: [(&str, &str); 9] = [("nvh264dec max-display-delay=0", "glupload ! glcolorconvert ! "), ("vah264dec", ""), ("vah264dec", "vapostproc ! video/x-raw,format=BGRA ! "), ("nvh264dec max-display-delay=0", "video/x-raw ! videoconvert n-threads=2 ! "), ("vulkanh264dec", "vulkandownload ! videoconvert n-threads=2 ! "), ("avdec_h264", "videoconvert n-threads=2 ! "), ("v4l2h264dec", "videoconvert n-threads=2 ! "), ("openh264dec", "videoconvert n-threads=2 ! "), ("v4l2slh264dec", "videoconvert n-threads=2 ! ")];
impl Viewer {
    pub fn new(film: Film) -> Rc<Self> { Rc::new(Viewer { run: RefCell::default(), film, shown: Default::default(), ever: Default::default(), size: Default::default(), way: Cell::new("") }) }
    /// Opens the eye. `show` gets the picture to put in the window. A way that fails before anything was seen makes room for the next.
    pub fn start(self: &Rc<Self>, who: Public, show: Rc<dyn Fn(gdk::Paintable)>, wrong: Rc<dyn Fn(String)>) { self.stop(); if let Err(e) = gst::init() { return wrong(e.to_string()) } static ONE: std::sync::Once = std::sync::Once::new(); ONE.call_once(|| { let _ = gst_gtk::plugin_register_static(); end_with_the_screen() }); *self.size.lock().unwrap() = (0, 0); self.attempt(who, 0, show, wrong) }
    fn attempt(self: &Rc<Self>, who: Public, from: usize, show: Rc<dyn Fn(gdk::Paintable)>, wrong: Rc<dyn Fn(String)>) {
        self.stop(); self.shown.store(0, Ordering::Relaxed); let only = std::env::var("ALCOVE_READER").ok().and_then(|x| x.parse::<usize>().ok());
        for (i, (r, conv)) in READERS.iter().enumerate().skip(from).filter(|(i, r)| only.is_none_or(|o| o == *i) && gst::ElementFactory::find(r.0.split(' ').next().unwrap()).is_some()) {
            let (me, s2, w2, ever) = (Rc::downgrade(self), show.clone(), wrong.clone(), self.ever.clone()); ever.store(false, Ordering::Relaxed); let done = Cell::new(false);
            let hear = move |m: &gst::Message| if let gst::MessageView::Error(e) = m.view() && !done.replace(true) { let e = e.error().to_string(); if ever.load(Ordering::Relaxed) { return w2(e) } eprintln!("alcove: {r}: {e}"); let (me, s2, w2) = (me.clone(), s2.clone(), w2.clone()); glib::idle_add_local_once(move || if let Some(m) = me.upgrade() { m.attempt(who, i + 1, s2, w2) }); };
            match self.build(who, r, conv, hear) { Ok(p) => { self.way.set(r); return show(p) } Err(e) => eprintln!("alcove: {r}: {e}") }
        } wrong(t("This computer cannot unpack the stream. Install gst-libav or the GStreamer plugins for your graphics card.").into())
    }
    fn build(&self, who: Public, reader: &str, conv: &str, hear: impl Fn(&gst::Message) + 'static) -> Result<gdk::Paintable, String> {
        let s = format!("appsrc name=in is-live=true format=time do-timestamp=true max-buffers=60 leaky-type=downstream caps=video/x-h264,stream-format=byte-stream,alignment=au ! h264parse ! {reader} ! {conv}queue max-size-buffers=2 leaky=downstream ! gtk4paintablesink name=show sync=false");
        let pipe = gst::parse::launch(&s).map_err(|e| e.to_string())?.downcast::<gst::Pipeline>().map_err(|_| "no pipeline")?; let show = pipe.by_name("show").ok_or("no screen")?; let p = show.property::<gdk::Paintable>("paintable"); let (n, size, ever) = (self.shown.clone(), self.size.clone(), self.ever.clone());
        show.static_pad("sink").ok_or("no pad")?.add_probe(gst::PadProbeType::BUFFER | gst::PadProbeType::EVENT_DOWNSTREAM, move |_, i| { match &i.data { Some(gst::PadProbeData::Buffer(_)) => { ever.store(true, Ordering::Relaxed); n.fetch_add(1, Ordering::Relaxed); } Some(gst::PadProbeData::Event(e)) => if let gst::EventView::Caps(c) = e.view() && let Some(s) = c.caps().structure(0) { *size.lock().unwrap() = (s.get("width").unwrap_or(0), s.get("height").unwrap_or(0)) }, _ => {} } gst::PadProbeReturn::Ok });
        let src = pipe.by_name("in").and_downcast::<gst_app::AppSrc>().ok_or("no way in")?; let watch = pipe.bus().ok_or("no bus")?.add_watch_local(move |_, m| { hear(m); glib::ControlFlow::Continue }).map_err(|e| e.to_string())?; let run = Run { pipe, _watch: watch, door: None, far: false }; run.pipe.set_state(gst::State::Playing).map_err(|e| e.to_string())?;
        self.film.watch(Some((who, Box::new(move |s| { let mut b = gst::Buffer::from_slice(s.data); if !s.whole { b.get_mut().expect("ours").set_flags(gst::BufferFlags::DELTA_UNIT) } let _ = src.push_buffer(b); })))); self.run.replace(Some(run)); Ok(p)
    }
    /// How many pictures since last time, and how big they are.
    pub fn count(&self) -> (u32, i32, i32) { let s = *self.size.lock().unwrap(); (self.shown.swap(0, Ordering::Relaxed), s.0, s.1) }
    pub fn stop(&self) { self.film.watch(None); self.run.take(); }
}
