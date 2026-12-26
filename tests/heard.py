"""What does the friend hear of a stream? Everything, one app, an app that is quiet at first, and never the microphone.
Runs in a sound world of its own, without any hardware: dbus-run-session -- bash tests/soundworld.sh sh hidden.sh python3 -B tests/heard.py OUT   (EE=1: with EasyEffects in between)"""
import duo, shutil, numpy as np; from duo import *
EAR = f"{OUT}/ear.raw"; LAB = os.environ["LAB"]; TONES = {"mic": 300, "game": 500, "tune": 700, "other": 900}
def tone(f, name, quiet=0):     # an app that plays one tone, the way a game or a browser does
    return subprocess.Popen(["/usr/bin/python3", "-I", "-c", f"""
import gi, time; gi.require_version('Gst', '1.0'); from gi.repository import Gst; Gst.init(None); time.sleep({quiet})
p = Gst.parse_launch('audiotestsrc is-live=true freq={f} volume=0.2 ! audio/x-raw,rate=48000,channels=2 ! pulsesink client-name="{name}"'); p.set_state(Gst.State.PLAYING); time.sleep(300)"""], stderr=subprocess.DEVNULL)
def tune():     # a player that runs without a sound until it is told to play: ask(file) plays, and stops when the file is gone
    f = f"{LAB}/quiettune"; shutil.copy("/usr/bin/python3", f); return subprocess.Popen([f, "-I", "-c", f"""
import gi, os, time; gi.require_version('Gst', '1.0'); from gi.repository import Gst; Gst.init(None); p = None
while True:
    y = os.path.exists('{LAB}/play')
    if y and not p: p = Gst.parse_launch('audiotestsrc is-live=true freq=700 volume=0.2 ! audio/x-raw,rate=48000,channels=2 ! pulsesink client-name="Quiet Tune"'); p.set_state(Gst.State.PLAYING)
    if p and not y: p.set_state(Gst.State.NULL); p = None
    time.sleep(.05)"""], env={**os.environ, "PYTHONHOME": "/usr"}, stderr=subprocess.DEVNULL)
def play(y): f = f"{LAB}/play"; open(f, "w").close() if y else os.remove(f)
def listed(name, what, want=True, s=6): until("a", "soundlist", lambda x: (name in x.split(" | ")[1].split(", ")) == want, what, s)
def heard(s=2.5):
    n = os.path.getsize(EAR); time.sleep(s); x = np.frombuffer(open(EAR, "rb").read()[n // 4 * 4:], dtype=np.int16).astype(float) / 32768; x = x[:len(x) // 2 * 2].reshape(-1, 2).mean(1); f = np.abs(np.fft.rfft(x * np.hanning(len(x)))) / len(x) * 4; hz = np.fft.rfftfreq(len(x), 1 / 48000)
    return {k: round(20 * np.log10(max(f[(hz > h - 5) & (hz < h + 5)].max(), 1e-9))) for k, h in TONES.items()}
def check(what, want):
    h = heard(); got = {k for k, v in h.items() if v > -45}; print("OK " if got == want else "WRONG", what, "| heard:", ", ".join(sorted(got)) or "nothing", h, flush=True)
if __name__ == "__main__":
    ps = [tone(500, "Cool Game"), tone(900, "Web Player")]
    # the microphone of this world hears 300 Hz all the time
    ps.append(subprocess.Popen(["pw-cat", "-p", "-P", "{ node.autoconnect=false node.name=mic-feed media.class=Stream/Output/Audio/Internal }", f"{LAB}/300.wav"], stderr=subprocess.DEVNULL)); time.sleep(1)
    for c in ("FL", "FR"): subprocess.run(["pw-link", f"mic-feed:output_{c}", f"fake-mic:input_{c}"])
    if os.environ.get("EE"): ps.append(subprocess.Popen(["easyeffects", "--hide-window", "--service-mode"], env={**os.environ, "QT_QPA_PLATFORM": "wayland"}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)); time.sleep(6)
    pat, node = screen(200, "1280x720"); ps.append(pat)
    try:
        _start = duo.start
        def start(r, lang="en", args=(), env={}): _start(r, lang, args, {**env, **({"ALCOVE_EAR": EAR} if r == "b" else {})})
        duo.start = start; meet("en"); do("a", "size 1300 900"); print("    the list:", do("a", "soundlist"))
        do("a", "show " + node); until("b", "live", lambda x: x == "true", "Bo sees that Anna streams", 8); do("a", "mute"); do("b", "join"); time.sleep(1.5); check("nobody watches: nothing is sent", set()); do("b", "watch"); until("b", "fps", lambda x: int(x.split()[0]) > 20, "the picture moves", 15); time.sleep(1.5); check("everything I hear", {"game", "other"})
        do("a", "stopshow"); time.sleep(1); do("a", "sharesheet"); time.sleep(.5); print("    the list:", do("a", "soundlist Cool Game")); do("a", "show " + node); time.sleep(1); do("b", "watch"); time.sleep(3); check("only the game", {"game"})
        ps[0].terminate(); time.sleep(1); check("the game goes away: nothing else instead", set()); ps[0] = tone(500, "Cool Game"); time.sleep(3); check("the game is back, and heard again by itself", {"game"})
        # an app that has played once, and is quiet now: it can still be chosen, and is heard when it plays
        do("a", "stopshow"); q = tune(); ps.append(q); play(True); time.sleep(2.5); play(False); time.sleep(2.5); do("a", "sharesheet"); listed("Quiet Tune", "a quiet app is in the list"); do("a", "soundlist Quiet Tune")
        ps.append(tone(1100, "Late Comer")); listed("Late Comer", "an app that starts while the sheet is open comes by itself"); now = do("a", "soundlist"); print("OK " if now.startswith("Quiet Tune | ") else "WRONG", "the choice stays:", now)
        do("a", "show " + node); time.sleep(1); do("b", "watch"); time.sleep(3); check("a quiet app: nothing yet", set()); play(True); time.sleep(2); check("it starts to play", {"tune"}); play(False); time.sleep(2); check("and stops", set()); play(True); time.sleep(2); check("and plays again", {"tune"})
        do("a", "stopshow"); do("a", "sharesheet"); time.sleep(3); q.kill(); play(False); listed("Quiet Tune", "a chosen app that ends stays until you choose another"); do("a", "soundlist " + "Cool Game"); listed("Quiet Tune", "and is gone then", False, 8)
    finally:
        for p in ps: p.terminate()
    do("a", "quit"); do("b", "quit"); print("exit codes", P["a"].returncode, P["b"].returncode)
