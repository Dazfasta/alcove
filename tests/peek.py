"""What a friend plays and streams, at a glance. Run like duo.py."""
import os, subprocess
from duo import *
icon = "/usr/share/icons/hicolor/256x256/apps/steam.png"
fake = OUT + "/running"; open(fake, "w").close(); os.environ["ALCOVE_GAME"] = f"{fake}|Forza Horizon 6|{icon}"
meet("en"); pat = subprocess.Popen(["dbus-run-session", "--", "sh", R + "/hidden.sh", "/usr/bin/python3", "-I", R + "/tests/pattern.py", "60"], env={**os.environ, "NAME": f"pattern-{os.getpid()}", "SCREEN": "2560x1440"}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True); node = pat.stdout.readline().strip()
for r in "ab": do(r, "join")
until("b", "sub Anna", lambda x: x == "Forza Horizon 6 true", "Bo sees what Anna plays, with its picture", 12); time.sleep(1); do("b", "shot p-playing")
do("a", "show " + node); until("b", "live", lambda x: x == "true", "Anna is live", 8); time.sleep(1.5)
do("b", "hoverlive Anna"); until("b", "peeked Anna", lambda x: x.startswith("true ") and x != "true 0", "a small picture of the stream", 6); time.sleep(.5); do("b", "pop p-card")
do("b", "cardwatch Anna"); until("b", "watching", lambda x: x == "Anna", "watched from the little window", 6)
do("a", "leave"); until("b", "sub Anna", lambda x: x == "nothing", "gone when Anna leaves the lounge", 8)
for r in "ab": do(r, "quit")
pat.terminate()
