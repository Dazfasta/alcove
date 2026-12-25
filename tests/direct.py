"""On GNOME a game streams with one press and no dialog. Run inside hidden-shell.sh:
SCREEN=2560x1440 dbus-run-session -- sh hidden-shell.sh python3 -B tests/direct.py OUT"""
import subprocess
from duo import *
meet("en"); game = subprocess.Popen(["/usr/bin/python3", "-I", R + "/tests/window.py", "90"], stderr=subprocess.DEVNULL); time.sleep(2.5)
for r in "ab": do(r, "join")
do("a", f"direct {game.pid}"); until("b", "live", lambda x: x == "true", "live without any dialog", 10)
do("b", "hoverlive Anna"); until("b", "peeked Anna", lambda x: x.startswith("true ") and x != "true 0", "a picture of the game", 8)
do("b", "cardwatch Anna"); until("b", "fps", lambda x: x.split()[0] != "0", "the friend watches the game", 12); time.sleep(3); do("b", "wake"); time.sleep(.6); do("b", "shot d-watch"); print("   ", do("b", "fps"))
do("a", "stopshow"); do("a", f"direct {game.pid}"); until("b", "live", lambda x: x == "true", "and once more", 10)
for r in "ab": do(r, "quit")
game.terminate()
