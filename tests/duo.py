"""Two real windows on a hidden screen, driven like people would. Needs --features film builds.
GSETTINGS_BACKEND=memory SCREEN=1920x1080 dbus-run-session -- sh hidden.sh python3 -B tests/duo.py OUT [BINARY-A] [BINARY-B]"""
import os, subprocess, sys, time
R = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); OUT = os.path.abspath(sys.argv[1]); BIN = {"a": R + "/target/release/alcove", "b": R + "/target/release/alcove"}
if len(sys.argv) > 2: BIN["a"] = sys.argv[2]
if len(sys.argv) > 3: BIN["b"] = sys.argv[3]
os.makedirs(OUT, exist_ok=True); P = {}; N = {}
def start(r, lang="en", args=(), env={}):
    for x in ("do", "did"):
        if os.path.exists(f"{OUT}/{r}.{x}"): os.remove(f"{OUT}/{r}.{x}")
    N[r] = 0; open(f"{OUT}/{r}.do", "w").close(); P[r] = subprocess.Popen([BIN[r], *args], env={**os.environ, "ALCOVE_HOME": f"{OUT}/home-{r}", "ALCOVE_FILM": OUT, "ALCOVE_ROLE": r, "ALCOVE_LANG": lang, "ALCOVE_FAKE": "1", **env}, stderr=open(f"{OUT}/{r}.err", "a"))
def do(r, l, wait=12):
    N[r] += 1; open(f"{OUT}/{r}.do", "a").write(l + "\n"); t = time.time()
    if l == "quit": P[r].wait(9); return
    while time.time() - t < wait:
        L = open(f"{OUT}/{r}.did").read().splitlines() if os.path.exists(f"{OUT}/{r}.did") else []
        if len(L) >= N[r]:
            while l.startswith("shot ") and time.time() - t < 4 and not os.path.exists(f"{OUT}/{l[5:]}.png"): time.sleep(.05)
            return L[N[r] - 1].split(" ", 1)[1]
        time.sleep(.03)
    sys.exit(f"{r} did not answer {l!r}; code {P[r].poll()}\n" + open(f"{OUT}/{r}.err").read()[-1500:])
def until(r, l, ok, what, wait=90):
    t = time.time()
    while time.time() - t < wait:
        x = do(r, l)
        if ok(x): print(f"OK  {what} ({time.time() - t:.1f} s)", flush=True); return x
        time.sleep(.25)
    do(r, "shot wrong-" + r); sys.exit(f"WRONG {what}: {x!r}")
def meet(lang="sv"):
    start("a"); start("b", lang); time.sleep(2); do("a", "add"); do("a", "name Anna"); do("a", "make"); c = until("a", "code", lambda x: x.startswith("alcove-"), "a code"); do("b", "add"); do("b", "name Bo"); do("b", "have"); do("b", "paste " + c)
    until("a", "online", lambda x: x == "true", "Anna found Bo"); until("b", "online", lambda x: x == "true", "Bo found Anna"); a, b = do("a", "number"), do("b", "number"); print("OK  same number" if a == b else f"WRONG numbers {a} {b}"); do("a", "same"); do("b", "same"); time.sleep(.7)
def chat():
    do("a", "say hey, it works!"); until("b", "text", lambda x: "-hey, it works!" in x, "text"); do("b", "say ja! https://example.com/article"); until("a", "text", lambda x: "-ja! https" in x, "answer"); do("a", "like 👍"); until("b", "text", lambda x: "article👍" in x, "reaction"); do("a", "edit hey, it really works!"); until("b", "text", lambda x: "-hey, it really works!" in x, "edit")
    do("a", f"send {R}/data/io.github.dazfasta.Alcove.svg"); until("b", "text", lambda x: "[io.github" in x, "file")
def back():
    do("b", "quit"); until("a", "online", lambda x: x == "false", "Anna sees that Bo left"); do("a", "say are you there?"); time.sleep(.6); start("b", "sv"); until("b", "text", lambda x: "-are you there?" in x, "Bo is back and got what was missed")
if __name__ == "__main__": meet(); chat(); back(); do("a", "quit"); do("b", "quit"); print("exit codes", P["a"].returncode, P["b"].returncode)
