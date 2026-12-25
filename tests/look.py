"""What the screen really shows, on a hidden one with a real pointer: clicks and takes a picture after each step. x,y clicks, wN waits, =text types a line.
APP=target/release/alcove NAME=look-wl SCREEN=2560x1440 GSETTINGS_BACKEND=memory dbus-run-session -- sh hidden.sh python3 tests/look.py OUT 1280,965 w2"""
import os, sys, time, subprocess, shutil
import gi; gi.require_version("Gst", "1.0"); from gi.repository import Gio, GLib, Gst
Gst.init(None); O = os.path.abspath(sys.argv[1]); shutil.rmtree(O, ignore_errors=True); os.makedirs(O + "/home"); open(O + "/home/window", "w").write(os.environ.get("SIZE", "1662 1153 0"))
bus = Gio.bus_get_sync(Gio.BusType.SESSION); loop = GLib.MainContext.default(); R = "org.gnome.Mutter.RemoteDesktop"; C = "org.gnome.Mutter.ScreenCast"
call = lambda n, p, i, m, a=None: bus.call_sync(n, p, i, m, a, None, 0, 5000, None).unpack()
rs, = call(R, "/org/gnome/Mutter/RemoteDesktop", R, "CreateSession"); sid, = call(R, rs, "org.freedesktop.DBus.Properties", "Get", GLib.Variant("(ss)", (R + ".Session", "SessionId")))
cs, = call(C, "/org/gnome/Mutter/ScreenCast", C, "CreateSession", GLib.Variant("(a{sv})", ({"remote-desktop-session-id": GLib.Variant("s", sid)},))); st, = call(C, cs, C + ".Session", "RecordMonitor", GLib.Variant("(sa{sv})", ("", {"cursor-mode": GLib.Variant("u", 1)})))
node = []; bus.signal_subscribe(C, C + ".Stream", "PipeWireStreamAdded", st, None, 0, lambda *a: node.append(a[5].unpack()[0])); call(R, rs, R + ".Session", "Start")
while not node: loop.iteration(True)
pipe = Gst.parse_launch(f"pipewiresrc path={node[0]} always-copy=true ! videoconvert ! video/x-raw,format=RGB ! appsink name=s max-buffers=1 drop=true sync=false"); sink = pipe.get_by_name("s"); pipe.set_state(Gst.State.PLAYING); last = None
def wait(s):
    t = time.time()
    while time.time() - t < s: loop.iteration(False); time.sleep(.005)
def pic(n):
    global last; wait(.3); s = last = sink.emit("try-pull-sample", Gst.SECOND // 2) or last; c = s.get_caps().get_structure(0); w, h = c.get_value("width"), c.get_value("height"); ok, m = s.get_buffer().map(Gst.MapFlags.READ); d = bytes(m.data); s.get_buffer().unmap(m); r = len(d) // h
    subprocess.run(["magick", "-size", f"{w}x{h}", "-depth", "8", "rgb:-", f"{O}/{n:02}.png"], input=b"".join(d[y * r:y * r + w * 3] for y in range(h)))
send = lambda m, *a: call(R, rs, R + ".Session", m, GLib.Variant(*a))
def click(x, y):
    for k in (4, 2, 0): send("NotifyPointerMotionAbsolute", "(sdd)", (st, x + k, y + k)); wait(.12)
    for b in (True, False): send("NotifyPointerButton", "(ib)", (0x110, b)); wait(.07)
def write(s):
    for k in [ord(c) for c in s] + [0xff0d]:
        for b in (True, False): send("NotifyKeyboardKeysym", "(ub)", (k, b)); wait(.012)
B = os.path.abspath(os.environ.get("APP", "target/release/alcove")); p = subprocess.Popen([B], env={"ALCOVE_LANG": "en", "ALCOVE_FAKE": "1", **os.environ, "ALCOVE_HOME": O + "/home", "XDG_CACHE_HOME": O + "/cache"}, stderr=open(O + "/err", "w")); wait(3); pic(0)
for i, a in enumerate(sys.argv[2:], 1): wait(float(a[1:])) if a[0] == "w" else write(a[1:]) if a[0] == "=" else click(*map(float, a.split(","))); pic(i)
p.terminate()
