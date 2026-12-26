"""This version (a) beside an older one (b): OUT NEW OLD. Run like duo.py. What the old one does not know may never cut the line or get lost in the wrong place."""
import runpy, sys, os
g = runpy.run_path(os.path.join(os.path.dirname(os.path.abspath(__file__)), "duo.py"), run_name="kit"); globals().update({k: g[k] for k in ("do", "until", "meet", "chat", "back", "time", "start") if k in g})
T = lambda x: x == "true"
def check(what, ok): print("OK " if ok else "WRONG", what, flush=True); ok or sys.exit(1)
meet("sv"); chat(); do("a", "join"); do("b", "join"); time.sleep(1); do("a", "deafen"); do("a", "mute"); do("a", "wear " + os.path.abspath("tests/me.jpg")); time.sleep(1); do("b", "mute"); do("a", "say still connected?"); until("b", "text", lambda x: "still connected?" in x, "chat after new things", 8)
until("b", "incall", lambda x: "true" in x or "1" in x, "in the call", 5); check("private is not offered: " + do("a", "canwrite"), "true" not in do("a", "canwrite")); do("a", "write Bo"); do("a", "say lost?"); time.sleep(1); do("b", "say hear me?"); until("a", "text", lambda x: "hear me?" in x, "and the other way", 8); check("never shown to all", "lost?" not in do("b", "text")); do("a", "go 0"); do("a", "say last"); until("b", "text", lambda x: "-last" in x, "goes on after that", 8); do("a", "leave"); do("b", "leave"); back(); do("a", "quit"); do("b", "quit"); print("OK  all")
