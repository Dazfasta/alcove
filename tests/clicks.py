"""Clicks on messages with a real pointer: left, right, double, and every tool, before and after a delete. The window has to live through all of it.
NAME=look-wl SCREEN=1920x1080 GSETTINGS_BACKEND=memory dbus-run-session -- sh hidden.sh python3 -B tests/clicks.py OUT"""
import os, sys, time
OUT = os.path.abspath(sys.argv[1]); os.makedirs(OUT, exist_ok=True); os.environ["ALCOVE_FILM"] = OUT; os.environ["ALCOVE_ROLE"] = "a"
os.environ["SIZE"] = "1900 1040 0"; sys.argv = ["x", OUT + "/look"]
src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "look.py")).read().split("\nfor i, a in enumerate")[0]
for x in ("do", "did"):
    if os.path.exists(f"{OUT}/a.{x}"): os.remove(f"{OUT}/a.{x}")
open(OUT + "/a.do", "w").close(); os.makedirs(OUT + "/look", exist_ok=True); exec(src); n = 0
def do(l):
    global n; n += 1; open(OUT + "/a.do", "a").write(l + "\n"); t = time.time()
    while time.time() - t < 8:
        wait(.05); L = open(OUT + "/a.did").read().splitlines() if os.path.exists(OUT + "/a.did") else []
        if len(L) >= n: return L[n - 1].split(" ", 1)[1]
        if p.poll() is not None: print("WRONG gone:", p.returncode, "at", l, flush=True); sys.exit(1)
    sys.exit("no answer to " + l)
def press(b, x, y, times=1):
    for k in (4, 2, 0): send("NotifyPointerMotionAbsolute", "(sdd)", (st, x + k, y + k)); wait(.1)
    for i in range(times):
        for d in (True, False): send("NotifyPointerButton", "(ib)", (b, d)); wait(.05)
    wait(.35)
def alive(what): print("OK " if p.poll() is None else "WRONG gone", what, flush=True); p.poll() is None or sys.exit(1)
do("alone"); wait(2); do("say one"); wait(2.5); do("say two"); do("say three"); do("say four"); wait(1.2); pic(50)
wait(4)          # all it has to say
def over(x, y): send("NotifyPointerMotionAbsolute", "(sdd)", (st, x, y)); wait(.4)
TOOLS = (1660, 1691, 1722, 1785, 1816, 1847, 1878); LINE = 899          # thumb, laugh, heart, answer, copy, edit, delete: beside "four"
press(0x110, 380, LINE); press(0x110, 380, LINE, 2); alive("a double click"); press(0x111, 380, LINE); alive("a right click"); press(0x110, 1200, 300)
for i, x in enumerate(TOOLS[:6]):
    over(1000, LINE); press(0x110, x, LINE - 8); over(1000, 700); press(0x110, 380, 713); press(0x110, 380, LINE); press(0x110, 380, LINE, 2); alive(f"tool {i}, and then the text"); pic(60 + i)
    press(0x110, 1000, 1050)
    for d in (True, False): send("NotifyKeyboardKeysym", "(ub)", (0xff1b, d)); wait(.4)          # no longer answering or editing
press(0x110, 392, 922); press(0x110, 380, LINE); alive("a reaction, and then the text")
over(1000, LINE); press(0x110, 1753, LINE - 8); wait(.5); pic(70); press(0x110, 1200, 300); press(0x110, 380, LINE); alive("the list of reactions, and then the text")
for y in (LINE, LINE - 27, LINE + 27):          # where "four" ends up depends on how much the friend has had time to say
    over(1000, y); press(0x110, TOOLS[6], y - 8); wait(.8)
    if "four" not in do("text"): break
pic(71); print("OK " if "four" not in do("text") else "WRONG", "deleted", flush=True)
for x, y in [(380, 899), (380, 850), (1000, 780), (1000, 1050), (380, 713), (380, 632)]: press(0x110, x, y); press(0x110, x, y, 2); alive(f"clicks at {x},{y} after it")
do("say five"); wait(1); print("OK " if "five" in do("text") else "WRONG", "and it still writes"); pic(72); p.terminate()
