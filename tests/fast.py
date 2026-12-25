"""100 pictures a second all the way: a screen that moves at 144, streamed at 30, 60 and 100. Run like duo.py."""
from duo import *
meet("en"); pat = subprocess.Popen(["dbus-run-session", "--", "sh", R + "/hidden.sh", "/usr/bin/python3", "-I", R + "/tests/pattern.py", "120"], env={**os.environ, "NAME": f"pattern-{os.getpid()}", "SCREEN": "2560x1440@144", "FILMFPS": "144"}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True); node = pat.stdout.readline().strip()
for r in "ab": do(r, "join")
time.sleep(1.5)
for want in (30, 60, 100):
    do("a", f"show {node} {want}"); do("b", "watch"); time.sleep(5); do("b", "fps"); got = []
    for i in range(4): time.sleep(1.1); got.append(int(do("b", "fps").split()[0]))
    n = sorted(got)[2]; print("OK " if want * .85 <= n <= want * 1.12 else "WRONG", f"asked {want}, the friend sees {got}"); do("b", "watch off"); do("a", "stopshow"); time.sleep(1)
for r in "ab": do(r, "quit")
pat.terminate()
