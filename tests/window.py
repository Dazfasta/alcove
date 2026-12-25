"""A plain window that stands in for a game: a clock that moves, in a window of its own."""
import gi, sys, time
gi.require_version("Gtk", "4.0"); from gi.repository import GLib, Gtk
Gtk.init(); w = Gtk.Window(title="Test Game"); w.set_default_size(1280, 720); l = Gtk.Label(); w.set_child(l); w.present()
GLib.timeout_add(16, lambda: (l.set_markup(f"<span size='80000' weight='bold'>{time.monotonic():.3f}</span>"), True)[1])
GLib.timeout_add_seconds(int(sys.argv[1]) if len(sys.argv) > 1 else 60, lambda: sys.exit(0)); GLib.MainLoop().run()
