"""A game runs: it shows up, one press streams it, and it goes away again. Run like duo.py."""
import os, subprocess
from duo import *
icon = "/usr/share/icons/hicolor/256x256/apps/steam.png"
fake = OUT + "/running"; open(fake, "w").close(); os.environ["ALCOVE_GAME"] = f"{fake}|Forza Horizon 6|{icon}"
meet("en"); pat = subprocess.Popen(["dbus-run-session", "--", "sh", R + "/hidden.sh", "/usr/bin/python3", "-I", R + "/tests/pattern.py", "60"], env={**os.environ, "NAME": f"pattern-{os.getpid()}", "SCREEN": "2560x1440"}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True); node = pat.stdout.readline().strip()
for r in "ab": do(r, "join")
until("a", "games", lambda x: x.startswith("Forza Horizon 6 in"), "the game shows up", 9); time.sleep(.8); do("a", "shot g-card")
do("a", "playgame " + node); until("b", "live", lambda x: x == "true", "one press and the friend sees it is live", 8); print("OK  the card steps aside" if do("a", "games").endswith(" out") else "WRONG card still there"); time.sleep(.8); do("a", "shot g-live")
do("a", "stopshow"); time.sleep(.5); print("OK  and comes back" if do("a", "games").endswith(" in") else "WRONG no card"); os.remove(fake); until("a", "games", lambda x: x.startswith("none"), "gone when the game is closed", 9)
for r in "ab": do(r, "quit")
pat.terminate()
