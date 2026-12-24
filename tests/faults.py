"""Faults that were there once, and must not come back. Works with an older program too, which then shows what was wrong.
GSETTINGS_BACKEND=memory SCREEN=1920x1080 dbus-run-session -- sh hidden.sh python3 -B tests/faults.py OUT [BINARY-A] [BINARY-B]"""
from duo import *
BAD = []
def check(what, got, ok): print("OK " if ok else "WRONG", what, "" if ok else f"-> {got!r}", flush=True); ok or BAD.append(what)
def poll(r, l, ok, wait=6):
    t = time.time(); x = do(r, l)
    while not ok(x) and time.time() - t < wait: time.sleep(.15); x = do(r, l)
    return x
if __name__ == "__main__":
    meet("en"); do("a", "size 1100 760")
    # the name above a message
    for i in range(3): do("a", f"say line {i}"); time.sleep(.25)
    poll("b", "text", lambda x: "line 2" in x); time.sleep(.6); h = do("a", "heads"); do("a", "drop"); time.sleep(1.2); g = do("a", "heads"); check(f"the next message gets the name when the first is deleted ({h} to {g})", g, g == "H.")
    # changing channel while editing
    do("a", "edit1"); do("a", "go 1"); time.sleep(.5); x = do("a", "box"); check("an old message is not left in the box in another channel", x, x == ""); do("a", "type "); do("a", "go 0"); time.sleep(.5)
    # someone who stopped writing
    do("a", "type half a thou"); x = poll("b", "writes", lambda x: x == "true"); check("writing is seen", x, x == "true"); x = poll("b", "writes", lambda x: x == "false", 11); check("and goes away when they stop", x, x == "false"); do("a", "type ")
    # a file that is no music, and a banner with odd signs
    do("a", "join"); do("b", "join"); time.sleep(1); do("a", f"playfile {R}/Cargo.toml"); x = poll("a", "wrong", lambda x: x != ""); check("a file that cannot be played says so", x, "played" in x or "spela" in x); x = do("a", "music ?"); check("and is not shown as playing", x, x == "")
    # big files are not kept in memory
    p = OUT + "/big.bin"; open(p, "wb").write(os.urandom(30 << 20)); do("a", "send " + p); poll("b", "text", lambda x: "big.bin" in x, 12); time.sleep(1); x = do("a", "kept"); check("a big file does not stay in memory", x, int(x) < 7 << 20); os.remove(p)
    # noise cleaning in the middle of a stream or call
    do("a", "clean off"); time.sleep(.6); x = do("a", "incall"); check("the call goes on when the cleaning is changed", x, x == "true true"); x = poll("b", "heard", lambda x: float(x) > .2); check("and is heard", x, float(x) > .2)
    # reading old things when the friend comes back
    do("a", "many 60"); poll("b", "text", lambda x: "nr 59" in x, 15); time.sleep(1.5); do("a", "scroll 300"); time.sleep(.4); do("b", "quit"); poll("a", "online", lambda x: x == "false", 25); start("b", "en"); poll("a", "online", lambda x: x == "true", 60); time.sleep(1); x = do("a", "scroll"); check("the page stays where you read when the friend comes back", x, abs(int(x) - 300) < 40)
    # the friend is removed in the middle of a call
    do("b", "join"); time.sleep(1); do("a", "forget"); time.sleep(1); x = do("a", "incall"); check("removing the friend ends the call, and the microphone", x, x == "false false"); x = poll("b", "online", lambda x: x == "false", 25); check("the removed friend sees that nobody is there", x, x == "false")
    do("a", "quit"); do("b", "quit"); print("exit codes", P["a"].returncode, P["b"].returncode, "|", len(BAD), "wrong")
