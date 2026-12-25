"""A made-up screen with a moving picture on it, for tests of streaming. Prints the PipeWire node of it, and stays until it is stopped.
NAME=pattern-wl GSETTINGS_BACKEND=memory SCREEN=2560x1440 dbus-run-session -- sh hidden.sh python3 -I tests/pattern.py"""
import subprocess, sys, time
from gi.repository import Gio, GLib
bus = Gio.bus_get_sync(Gio.BusType.SESSION); P = "org.gnome.Mutter.ScreenCast"; loop = GLib.MainLoop()
call = lambda path, iface, m, a=None: bus.call_sync(P, path, iface, m, a, None, 0, 5000, None).unpack()
import os; F = os.environ.get("FILMSRC")      # or a film of your own
win = subprocess.Popen(["gst-launch-1.0", "-q", "filesrc", "location=" + F, "!", "decodebin", "!", "videoconvert", "!", "waylandsink", "fullscreen=true"] if F else ["gst-launch-1.0", "-q", "videotestsrc", "is-live=true", "pattern=smpte", "!", "video/x-raw,width=640,height=360,framerate=%s/1" % os.environ.get("FILMFPS", "60"), "!", "timeoverlay", "font-desc=Sans 24", "!", "waylandsink", "fullscreen=true"], stderr=subprocess.DEVNULL); time.sleep(1.2)
s, = call("/org/gnome/Mutter/ScreenCast", P, "CreateSession", GLib.Variant("(a{sv})", ({},))); st, = call(s, P + ".Session", "RecordMonitor", GLib.Variant("(sa{sv})", ("", {"cursor-mode": GLib.Variant("u", 1)})))
bus.signal_subscribe(P, P + ".Stream", "PipeWireStreamAdded", st, None, 0, lambda *a: print(a[5].unpack()[0], flush=True)); call(s, P + ".Session", "Start")
try: GLib.timeout_add_seconds(int(sys.argv[1]) if len(sys.argv) > 1 else 70, loop.quit); loop.run()
finally: win.terminate()
