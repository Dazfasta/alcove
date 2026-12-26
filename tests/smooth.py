"""Does the window ever stand still? Everything somebody would do is done, and after each thing it is asked how long the
window was busy at the most, in milliseconds. usage like duo.py (needs a --features film build). SLOW=50: more than this is wrong."""
import os, sys, time, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import duo; from duo import *
for r in "ab": shutil.rmtree(f"{OUT}/home-{r}", ignore_errors=True)
SLOW = float(os.environ.get("SLOW", 50)); A = {}; T = lambda x: x == "true"
def did(what, *lines, rest=.9, who="a"):
    """The longest stop while these were done, and what they led to."""
    do(who, "stall")
    for l in lines: do(who, l)
    time.sleep(rest); n = float(do(who, "stall")); A[what] = max(n, A.get(what, 0)); return n
def wait(r, l, ok, s=30):
    t = time.time()
    while not ok(do(r, l)):
        if time.time() - t > s: sys.exit(f"WRONG {l} never came")
        time.sleep(.2)
duo.meet("en"); time.sleep(1.5); did("nothing at all", rest=2)
# ---- the chat
did("300 messages of my own", "many 300", rest=4); did("300 messages from the friend", rest=.1); do("b", "many 300"); did("300 messages from the friend", rest=4)
wait("a", "text", lambda x: "message nr 299" in x); did("another channel", "go 1"); did("back to the full channel", "go 0"); did("earlier messages", "earlier"); did("even earlier", "earlier"); did("up in the list", "scroll 200"); did("say something", "say hello there"); do("b", "say a word"); did("a word from the friend"); did("a like", "like 👍"); did("find", "find about"); did("open what was found", "findopen", "findtype nr 12", "openfound")
did("a picture", f"send {R}/data/screens/lounge.png" if os.path.exists(R + "/data/screens/lounge.png") else f"send {R}/data/io.github.dazfasta.Alcove.svg", rest=2)
# ---- the pages
did("open the settings", "settings")
for p in ("sound", "privacy", "you"): did("a page of the settings", "page " + p, rest=.5)
did("close the settings", "close"); did("add a friend", "add"); did("close it", "close")
# ---- the lounge
did("join the lounge", "join"); do("b", "join"); did("the friend joins", rest=1.5); did("the soundboard", "board"); did("music", "music"); did("mute", "mute", "mute")
# ---- streams
did("what to share", "sharesheet"); do("a", "close"); pat, node = screen(120)
did("start a stream", "show " + node, rest=3); wait("b", "live Anna", T); did("the friend looks (me)", rest=.1); do("b", "watch"); did("the friend looks (me)", rest=3); do("b", "stall"); time.sleep(3); A["watch a stream"] = float(do("b", "stall"))
for l in ("wide", "wide off", "popout", "popout", "best 2", "best 0", "watch off", "watch"): did("watching: " + l, l, rest=1.6, who="b")
do("b", "watch off"); did("stop the stream", "stopshow", rest=1.5); pat.terminate(); do("b", "leave"); did("the friend leaves"); did("leave the lounge", "leave"); do("b", "quit"); did("the friend goes away", rest=2)
do("a", "quit"); print(); bad = 0
for k, v in sorted(A.items(), key=lambda x: -x[1]): bad += v > SLOW; print(f"{'SLOW' if v > SLOW else '    '} {v:5.0f} ms  {k}")
print("OK  never stood still" if not bad else f"WRONG {bad} things took more than {SLOW:.0f} ms")
