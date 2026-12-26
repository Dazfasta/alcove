"""How late is the friend's picture, and how evenly does it come? A screen paints the time; a camera looks at that screen and at the friend's window.
LINE="delay 15ms rate 20mbit limit 60" bash tests/line.sh OUT      (LINE empty: both on this computer)"""
import duo, threading, gi; from duo import *
gi.require_version("Gst", "1.0"); from gi.repository import Gio, GLib, Gst; sys.path.insert(0, R + "/tests"); Gst.init(None)
P = "org.gnome.Mutter.ScreenCast"; S = float(os.environ.get("SECONDS_", "20"))
class Camera:
    def __init__(s, node):
        import clock; s.seen = []; s.bad = 0; s.p = Gst.parse_launch(f"pipewiresrc path={node} ! video/x-raw,format=BGRx ! appsink name=o sync=false max-buffers=2 drop=true emit-signals=true")
        def got(o):
            x = o.emit("pull-sample"); t = time.monotonic(); c = x.get_caps().get_structure(0); w, h = c.get_value("width"), c.get_value("height"); b = x.get_buffer(); ok, m = b.map(Gst.MapFlags.READ)
            if ok:
                n = clock.read(m.data, w, h, len(m.data) // h); b.unmap(m)
                if n is None: s.bad += 1
                else: s.seen.append((t, n))
            return Gst.FlowReturn.OK
        s.p.get_by_name("o").connect("new-sample", got); s.p.set_state(Gst.State.PLAYING)
    def off(s): s.p.set_state(Gst.State.NULL)
def screen():       # the node of the screen this runs on
    bus = Gio.bus_get_sync(Gio.BusType.SESSION); call = lambda path, face, m, a=None: bus.call_sync(P, path, face, m, a, None, 0, 5000, None).unpack(); s, = call("/org/gnome/Mutter/ScreenCast", P, "CreateSession", GLib.Variant("(a{sv})", ({},))); st, = call(s, P + ".Session", "RecordMonitor", GLib.Variant("(sa{sv})", ("", {"cursor-mode": GLib.Variant("u", 0)}))); got = []; l = GLib.MainLoop()
    bus.signal_subscribe(P, P + ".Stream", "PipeWireStreamAdded", st, None, 0, lambda *a: (got.append(a[5].unpack()[0]), l.quit())); call(s, P + ".Session", "Start"); GLib.timeout_add_seconds(5, l.quit); l.run(); return got[0]
def stats(seen):
    first = {}; [first.setdefault(n, t) for t, n in seen]; late = sorted(((t * 1000 - n) % 65536 + 32768) % 65536 - 32768 for n, t in first.items()); at = sorted(first.values()); gaps = sorted((b - a) * 1000 for a, b in zip(at, at[1:])); q = lambda v, k: v[min(len(v) - 1, int(len(v) * k))] if v else 0
    return {"p50": q(late, .5), "p95": q(late, .95), "p99": q(late, .99), "max": late[-1] if late else 0, "fps": len(first) / max(.1, at[-1] - at[0]) if len(at) > 1 else 0, "gap95": q(gaps, .95), "gap99": q(gaps, .99), "gapmax": gaps[-1] if gaps else 0}
def say(what, s): print(f"{what:34} middle {s['p50']:5.0f} ms   95% {s['p95']:5.0f}   99% {s['p99']:5.0f}   worst {s['max']:5.0f} | {s['fps']:5.1f} pictures/s, gaps 95% {s['gap95']:4.0f}  99% {s['gap99']:4.0f}  worst {s['gapmax']:4.0f} ms", flush=True)
if __name__ == "__main__":
    pat = subprocess.Popen(["dbus-run-session", "--", "sh", R + "/hidden.sh", "/usr/bin/python3", "-B", R + "/tests/clock.py", "600", "stay"], stdin=subprocess.PIPE, env={**os.environ, "NAME": f"clock-{os.getpid()}", "SCREEN": os.environ.get("GAME", "2560x1440@120")}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True); node = next(l.strip() for l in pat.stdout if l.strip().isdigit()); eyes = []
    try:
        meet("en"); fps = os.environ.get("FPS", "60"); do("a", "size 900 600"); do("a", f"show {node} {fps}"); until("b", "live", lambda x: x == "true", "Bo sees that Anna streams", 8); do("b", "watch"); until("b", "fps", lambda x: int(x.split()[0]) > 15, "the picture moves", 20); do("b", "wide on"); time.sleep(3)
        if os.environ.get("TRACE"): time.sleep(6); print("traced"); raise SystemExit
        here, there = Camera(node), Camera(screen()); eyes = [here, there]; time.sleep(2); here.seen.clear(); there.seen.clear(); there.bad = 0
        for step in os.environ.get("STEPS", "").split(";") or [""]:
            if step: subprocess.run(step, shell=True)
            time.sleep(1); here.seen.clear(); there.seen.clear(); there.bad = 0; time.sleep(S); a, b = stats(here.seen), stats(there.seen); say("the screen itself", a); say("the friend's window " + (f"({step[-24:]})" if step else ""), b); print(f"    Alcove adds {b['p50'] - a['p50']:.0f} ms (95%: {b['p95'] - a['p50']:.0f}) | sending {do('a', 'sending')} | unreadable {there.bad} | {'' if os.environ.get('OLD') else do('a', 'road')} | {do('a', 'way')} -> {do('b', 'way').split(']')[1].strip()}", flush=True)
    finally:
        for e in eyes: e.off()
        pat.stdin.close(); pat.wait(10)
    do("a", "quit"); do("b", "quit")
