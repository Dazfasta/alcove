"""A made-up screen that paints what time it is into every picture, over something that moves like a game. Prints its PipeWire node.
NAME=clock-wl GSETTINGS_BACKEND=memory SCREEN=2560x1440 dbus-run-session -- sh hidden.sh python3 -B tests/clock.py [SECONDS]"""
import gi, os, sys, time
gi.require_version("Gtk", "4.0"); import numpy as np; from gi.repository import Gdk, Gio, GLib, Graphene, Gsk, Gtk
BITS = 16; P = "org.gnome.Mutter.ScreenCast"
def gray(n): return n ^ n >> 1
def texture(w, h):      # soft hills with sharp edges and a little grain, wider than the screen
    r = np.random.default_rng(1); y, x = np.mgrid[0:h, 0:w].astype(np.float32); a = np.zeros((h, w, 4), np.uint8)
    for c, (fx, fy, p) in enumerate([(.006, .009, 0), (.011, .004, 2), (.004, .013, 4)]): v = np.sin(x * fx + p) + np.cos(y * fy + x * .002) + .5 * np.sign(np.sin(x * .03 + y * .017 * (c + 1))); a[..., c] = np.clip(118 + 48 * v + r.normal(0, 7, (h, w)), 0, 255)
    a[..., 3] = 255; return Gdk.MemoryTexture.new(w, h, Gdk.MemoryFormat.B8G8R8A8, GLib.Bytes.new(a.tobytes()), w * 4)
def grain(w, h):        # like sparks and leaves: no picture can be guessed from the one before
    r = np.random.default_rng(2); a = np.zeros((h, w, 4), np.uint8); a[..., :3] = r.integers(0, 256, (h, w, 1)); a[..., 3] = r.integers(0, int(os.environ.get("GRAIN", "90")), (h, w)); return Gdk.MemoryTexture.new(w, h, Gdk.MemoryFormat.B8G8R8A8, GLib.Bytes.new(a.tobytes()), w * 4)
class Clock(Gtk.Widget):
    def __init__(s): super().__init__(); s.n = 0; s.t = None; s.dice = np.random.default_rng(3); s.fast = float(os.environ.get("SPEED", "9")); s.add_tick_callback(lambda *a: (s.queue_draw(), True)[1])
    def do_snapshot(s, k):
        w, h = s.get_width(), s.get_height()
        if s.t is None: s.t = texture(w + 1024, h); s.g = grain(w + 512, h + 512)
        s.n += 1; x = (s.n * s.fast) % 2048; x = x if x < 1024 else 2048 - x; r = Graphene.Rect(); r.init(-x, 0, w + 1024, h); k.append_texture(s.t, r); r = Graphene.Rect(); r.init(-int(s.dice.integers(0, 512)), -int(s.dice.integers(0, 512)), w + 512, h + 512); k.append_texture(s.g, r)
        g = gray(int(time.monotonic() * 1000) & 0xffff); b = w / BITS; m = h / 9
        for i in range(BITS):
            for row in (0, 1): on = (g >> i & 1) ^ row; c = Gdk.RGBA(); c.red = c.green = c.blue = float(on); c.alpha = 1; q = Graphene.Rect(); q.init(i * b, row * m / 2, b + 1, m / 2 + 1); k.append_color(c, q)
def read(px, w, h, stride):     # the time in a picture, or None if it cannot be read
    g = 0; b = w / BITS; m = h / 9
    for i in range(BITS):
        v = [px[int((row + .5) * m / 2) * stride + int((i + .5) * b) * 4 + 1] > 128 for row in (0, 1)]
        if v[0] == v[1]: return None
        g |= v[0] << i
    n = 0
    while g: n ^= g; g >>= 1
    return n
if __name__ == "__main__":
    app = Gtk.Application(application_id=None, flags=Gio.ApplicationFlags.NON_UNIQUE)
    def go(a):
        w = Gtk.ApplicationWindow(application=a); w.set_child(Clock()); w.set_decorated(False); w.fullscreen(); w.present()
        bus = Gio.bus_get_sync(Gio.BusType.SESSION); call = lambda path, face, m, a=None: bus.call_sync(P, path, face, m, a, None, 0, 5000, None).unpack()
        def cast(): s, = call("/org/gnome/Mutter/ScreenCast", P, "CreateSession", GLib.Variant("(a{sv})", ({},))); st, = call(s, P + ".Session", "RecordMonitor", GLib.Variant("(sa{sv})", ("", {"cursor-mode": GLib.Variant("u", 1)}))); bus.signal_subscribe(P, P + ".Stream", "PipeWireStreamAdded", st, None, 0, lambda *a: print(a[5].unpack()[0], flush=True)); call(s, P + ".Session", "Start")
        GLib.timeout_add(1500, cast)
    GLib.io_add_watch(sys.stdin, GLib.IO_HUP, lambda *a: app.quit()) if not sys.stdin.isatty() and len(sys.argv) > 2 else None      # goes with the one who asked for it
    app.connect("activate", go); GLib.timeout_add_seconds(int(sys.argv[1]) if len(sys.argv) > 1 else 300, app.quit); app.run([])
