"""LIVE beside my own name, and the line on top when nobody can hear me. Run like duo.py."""
from duo import *
def ok(what, x): print("OK " if x else "WRONG", what, flush=True)
if __name__ == "__main__":
    meet("sv"); do("a", "join"); do("b", "join"); time.sleep(1); ok("the microphone works: no line", do("a", "hush") == "")
    do("a", "mute"); time.sleep(.5); ok("off: a line", "off" in do("a", "hush")); ok("and none for the friend", do("b", "hush") == ""); do("a", "shot l-off"); do("a", "hushact"); time.sleep(.4); ok("turned on from the line", do("a", "hush") == "" and "true false" in do("b", "them"))
    do("a", "mute"); time.sleep(.3); do("a", "hushshut"); time.sleep(2.5); ok("closed by hand stays closed", do("a", "hush") == ""); do("a", "mute"); do("a", "mute"); time.sleep(.3); ok("... until next time", "off" in do("a", "hush")); do("a", "mute")
    do("b", "pull"); time.sleep(3); ok("not at once", do("b", "hush") == ""); until("b", "hush", lambda x: "Inget" in x, "pulled out: a line", 6); do("b", "shot l-dead"); do("b", "pull off"); until("b", "hush", lambda x: x == "", "back again: gone by itself", 3)
    ok("not live", do("a", "mylive") == "false"); do("a", "show 0"); until("a", "mylive", lambda x: x == "true", "live", 5); do("a", "mute"); time.sleep(.6); do("a", "shot l-live"); do("a", "stopshow"); time.sleep(.5); ok("and not any more", do("a", "mylive") == "false")
    do("a", "leave"); time.sleep(.4); ok("nothing after I left", do("a", "hush") == ""); do("a", "quit"); do("b", "quit"); print("exit codes", P["a"].returncode, P["b"].returncode)
