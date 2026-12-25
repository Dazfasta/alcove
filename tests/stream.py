"""One streams a made-up screen, the other watches. GSETTINGS_BACKEND=memory SCREEN=2560x1440 dbus-run-session -- sh hidden.sh python3 -B tests/stream.py OUT"""
import duo; from duo import *
def cpu(what, s=4):
    f = lambda r: sum(map(int, open(f"/proc/{P[r].pid}/stat").read().rsplit(")", 1)[1].split()[11:13])); x = {r: f(r) for r in P}; time.sleep(s); print("CPU", what, *(f"{r} {(f(r) - x[r]) / s:.0f} %" for r in P), flush=True)
if __name__ == "__main__":
    pat = subprocess.Popen(["dbus-run-session", "--", "sh", R + "/hidden.sh", "/usr/bin/python3", "-I", R + "/tests/pattern.py", "55"], env={**os.environ, "NAME": f"pattern-{os.getpid()}", "SCREEN": "2560x1440"}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True); node = pat.stdout.readline().strip(); print("node", node)
    # an app with a sound that waits, as every paused player has: it must never hold up the window of the one who streams
    quiet = subprocess.Popen(["/usr/bin/python3", "-I", "-c", "import gi, time; gi.require_version('Gst', '1.0'); from gi.repository import Gst; Gst.init(None); p = Gst.parse_launch('audiotestsrc volume=0 ! pulsesink client-name=Quiet'); p.set_state(Gst.State.PAUSED); time.sleep(90)"], stderr=subprocess.DEVNULL)
    try:
        meet("en"); do("a", "size 1400 900"); do("a", "show " + node); until("b", "live", lambda x: x == "true", "Bo sees that Anna streams", 6); until("a", "peek", lambda x: x != "none", "I see my own stream", 6); do("a", "shot s-peek"); time.sleep(.6); do("b", "shot s-bar"); cpu("nobody watches", 2)
        do("b", "watch"); until("b", "fps", lambda x: int(x.split()[0]) > 50, "the picture moves", 15); print("   ", do("b", "fps"), "|", do("a", "way"), "|", do("b", "way")); time.sleep(.8); do("b", "shot s-watch"); do("a", "shot s-me"); cpu("streaming 1440p60"); print("   ", do("b", "fps"), "|", do("a", "way"))
        do("b", "wide"); time.sleep(1.5); do("b", "shot s-wide"); print("   ", do("b", "fps")); do("b", "wide off"); do("b", "watch off"); time.sleep(.8); cpu("stopped watching", 2)
        do("b", "watch"); until("b", "fps", lambda x: int(x.split()[0]) > 50, "watching again", 10); do("a", "change " + node); time.sleep(.5); print("OK  still live while I change what I show" if do("b", "live") == "true" else "WRONG the stream stopped"); do("b", "fps"); time.sleep(1.5); until("b", "fps", lambda x: int(x.split()[0]) > 50, "the friend sees the new one without doing anything", 10); until("a", "peek", lambda x: x != "none", "and so do I", 6); time.sleep(1); do("a", "shot s-changed"); do("a", "stopshow"); until("b", "live", lambda x: x == "false", "the stream is over", 5); time.sleep(.5); do("a", "sharesheet"); time.sleep(.7); do("a", "shot s-sheet"); print("OK " if do("a", "peek") == "none" else "WRONG", "and not afterwards"); print("wrong:", do("a", "wrong"), "|", do("b", "wrong"))
    finally: pat.terminate(); quiet.terminate()
    do("a", "quit"); do("b", "quit"); print("exit codes", P["a"].returncode, P["b"].returncode)
