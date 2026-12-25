"""The test friend: comes in, answers, sits down, and leaves nothing behind. Then a real friend, as if it had never been.
NAME=trial-wl SCREEN=1920x1080 GSETTINGS_BACKEND=memory dbus-run-session -- sh hidden.sh python3 -B tests/trial.py OUT"""
import os, signal; os.environ["XDG_CACHE_HOME"] = os.path.abspath(__import__("sys").argv[1]) + "/cache"
from duo import *; O = OUT
def ok(what, x): print("OK " if x else "WRONG", what, flush=True)
T = os.environ["XDG_CACHE_HOME"] + "/alcove-try"; H = O + "/home-a"
import shutil; [shutil.rmtree(f"{O}/{x}", ignore_errors=True) for x in ("home-a", "home-b", "cache")]
start("a", "en"); time.sleep(2); do("a", "alone"); until("a", "online", lambda x: x == "true", "the test friend is here", 5); until("a", "text", lambda x: "test friend" in x, "it says hello", 5); do("a", "shot t-1")
do("a", "say Hello there"); until("a", "text", lambda x: "Hold the pointer" in x, "it answers", 5); do("a", "join"); until("a", "text", lambda x: "Here you talk" in x, "it comes along to the lounge", 6); do("a", "shot t-2"); time.sleep(.5)
do("a", "stoptrying"); time.sleep(1.5); ok("everything is gone", do("a", "online") != "true" and do("a", "trying") == "false" and not os.path.exists(T) and not os.path.exists(H + "/trying")); do("a", "shot t-3"); time.sleep(.5)
do("a", "alone"); until("a", "online", lambda x: x == "true", "again", 5); P["a"].send_signal(signal.SIGKILL); P["a"].wait(); ok("killed in the middle: a mark is left", os.path.exists(H + "/trying"))
start("a", "en"); time.sleep(2.5); ok("and the next start cleans up", do("a", "online") != "true" and not os.path.exists(H + "/trying") and not os.path.exists(T))
# a code that waits for a real friend survives all of it, a crash too
do("a", "add"); do("a", "name Anna"); do("a", "make"); k = until("a", "code", lambda x: x.startswith("alcove-"), "a code for a real friend"); time.sleep(.5)
do("a", "alone"); until("a", "online", lambda x: x == "true", "the test friend, while the code waits", 5); do("a", "stoptrying"); time.sleep(.6); ok("the code is still there", do("a", "code") == k and do("a", "online") != "true")
do("a", "alone"); until("a", "online", lambda x: x == "true", "once more", 5); P["a"].send_signal(signal.SIGKILL); P["a"].wait(); start("a", "en"); time.sleep(2.5); ok("also after a crash", do("a", "code") == k and do("a", "online") != "true" and not os.path.exists(H + "/trying")); do("a", "shot t-4")
start("b", "en"); time.sleep(1.5); do("b", "add"); do("b", "have"); do("b", "name Bo"); do("b", "paste " + k); until("a", "online", lambda x: x == "true", "the real friend comes with that code", 40); do("b", "say hello"); until("a", "text", lambda x: "hello" in x and "test friend" not in x, "and nothing is left of the test friend", 10)
do("a", "alone"); time.sleep(.5); ok("with a real friend there is no trial", do("a", "trying") == "false" and "hello" in do("a", "text"))
do("a", "quit"); do("b", "quit")
