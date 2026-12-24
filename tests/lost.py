"""The screen goes away under the app, as when you log out in the middle of a stream. Both must end at once, quietly.
GSETTINGS_BACKEND=memory SCREEN=2560x1440 dbus-run-session -- sh hidden.sh python3 -B tests/lost.py OUT [BINARY-A BINARY-B] [still | hang: the main thread is stuck too]"""
import signal, sys; STILL, HANG = "still" in sys.argv, "hang" in sys.argv; sys.argv = sys.argv[:2] + [a for a in sys.argv[2:] if "/" in a]
from duo import *
def mutter():
    up = os.getppid(); return next(int(p) for p in os.listdir("/proc") if p.isdigit() and open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split()[1] == str(up) and open(f"/proc/{p}/comm").read().startswith("mutter"))
if __name__ == "__main__":
    pat = subprocess.Popen(["dbus-run-session", "--", "sh", R + "/hidden.sh", "/usr/bin/python3", "-I", R + "/tests/pattern.py", "50"], env={**os.environ, "NAME": f"pattern-{os.getpid()}", "SCREEN": "2560x1440"}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True); node = pat.stdout.readline().strip()
    try:
        meet("en")
        if not STILL: do("b", "size 1400 900"); do("a", "show " + node); until("b", "live", lambda x: x == "true", "streaming", 6); do("b", "watch"); until("b", "fps", lambda x: int(x.split()[0]) > 50, "the picture moves", 15); print("   ", do("a", "way"), "|", do("b", "way"))
        if HANG: do("b", "hang"); time.sleep(.5)
        size = {r: os.path.getsize(f"{OUT}/{r}.err") for r in P}; os.kill(mutter(), signal.SIGKILL); t = time.time(); end = {}
        while time.time() - t < 6 and len(end) < 2:
            for r in P:
                if r not in end and P[r].poll() is not None: end[r] = time.time() - t
            time.sleep(.02)
        for r in P: more = os.path.getsize(f"{OUT}/{r}.err") - size[r]; print("OK " if r in end and more < 4000 else "WRONG", r, f"ended after {end[r]:.2f} s, code {P[r].returncode}" if r in end else "STILL RUNNING", f"wrote {more} bytes", flush=True)
        if len(end) < 2:
            for r in P:
                if r not in end: print(os.popen(f"timeout 25 gdb -p {P[r].pid} -batch -ex 'thread apply all bt 14' 2>/dev/null | grep -E '^(Thread|#)' | cut -c1-150").read()[:9000])
    finally:
        pat.terminate(); [p.kill() for p in P.values() if p.poll() is None]
        for r in P: f = f"{OUT}/{r}.err"; os.path.getsize(f) > 1e6 and os.truncate(f, 100000)
