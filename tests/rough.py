"""Rough handling: both write, like, change and delete at once while the programs are killed in the middle. In the end both must have the same, also after a restart.
GSETTINGS_BACKEND=memory dbus-run-session -- sh hidden.sh python3 -B tests/rough.py OUT [BINARY-A] [BINARY-B]"""
import random; from duo import *
def turned(s): return "|".join(("-" if m[0] == "+" else "+") + m[1:] if m else m for m in s.split("|"))
if __name__ == "__main__":
    random.seed(7); meet("en"); n = 0
    for lap in range(7):
        for r in ("a", "b"): do(r, f"many {random.randint(20, 60)}")
        for i in range(14):
            r = random.choice("ab"); n += 1; do(r, f"say word {n}"); time.sleep(random.random() * .08)
            if i % 3 == 0: do(random.choice("ab"), "like 👍")
            if i % 5 == 0: do(r, f"edit changed {n}")
        r = "ab"[lap % 2]; P[r].kill(); P[r].wait(); other = "ba"[lap % 2]
        for i in range(4): n += 1; do(other, f"say alone {n}")
        start(r, "en"); time.sleep(1.2)
        if lap % 3 == 2: P[other].kill(); P[other].wait(); start(other, "en"); time.sleep(1)
    until("a", "online", lambda x: x == "true", "together again"); t = time.time()
    while time.time() - t < 25:
        a, b = do("a", "text"), do("b", "text")
        if a == turned(b): break
        time.sleep(.5)
    print("OK " if a == turned(b) else "WRONG", "both have the same", len(a.split("|")), len(b.split("|")), f"{a.count('👍')} likes, {a.count('changed')} changed", flush=True)
    do("a", "quit"); do("b", "quit"); start("a", "en"); start("b", "en"); time.sleep(3); a2, b2 = do("a", "text"), do("b", "text"); print("OK " if (a2, b2) == (a, b) else "WRONG", "the same after a restart", flush=True)
    print("damaged:", [r for r in "ab" if os.path.exists(f"{OUT}/home-{r}/talk.damaged")]); do("a", "quit"); do("b", "quit"); print("exit codes", P["a"].returncode, P["b"].returncode)
