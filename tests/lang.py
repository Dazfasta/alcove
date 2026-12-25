"""Every language chosen in the settings: the window goes away and comes back speaking it, with the friend and the history still there. And with a friend in Arabic, from the right.
GSETTINGS_BACKEND=memory SCREEN=1920x1080 LANG=en_US.UTF-8 dbus-run-session -- sh hidden.sh python3 -B tests/lang.py OUT"""
from duo import *
W = {1: "Language", 2: "Språk", 3: "Sprache", 4: "Idioma", 5: "Langue", 6: "اللغة"}
def speak(n):
    do("a", f"language {n}")          # answered on the way out; the next one looks in the same file, so it is emptied at once
    P["a"].wait(9)
    for x in ("do", "did"): os.remove(f"{OUT}/a.{x}")
    N["a"] = 0; open(f"{OUT}/a.do", "w").close()
os.environ["LANGUAGE"] = "de"; meet("en"); do("a", "quit"); start("a", ""); time.sleep(2); print("OK  the computer's own" if do("a", "title") == "Sprache" else "WRONG own")
do("b", "say hey, it works!"); until("a", "text", lambda x: "hey, it works" in x, "text")
for n in (2, 4, 5, 1, 6, 0, 6):
    speak(n); w = do("a", "title", 20); print("OK " if w == W.get(n, "Sprache") else "WRONG", n, w, flush=True)
until("a", "online", lambda x: x == "true", "the friend is still there"); do("a", "say مرحبا، كيف حالك؟"); time.sleep(1); do("a", "join"); do("b", "join"); time.sleep(1.5)
do("a", "language 3"); print("OK  not in a call" if do("a", "title") == W[6] else "WRONG in a call"); time.sleep(1); do("a", "shot ar"); do("b", "shot en"); do("b", "quit"); do("a", "quit"); time.sleep(1); print("err:", [l for l in open(f"{OUT}/a.err").read().splitlines() if "CRITICAL" in l or "panicked" in l][:3])
