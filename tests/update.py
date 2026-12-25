"""A newer Alcove appears, is fetched, put in place and opens by itself. Everything in a home of its own.
SCREEN=1920x1080 dbus-run-session -- sh hidden.sh python3 -B tests/update.py OUT NOW.tar.gz NEXT.tar.gz KEY.pk8 (film builds with different versions)"""
import http.server, os, shutil, subprocess, sys, threading, time, functools
OUT = os.path.abspath(sys.argv[1]); NOW, NEXT, KEY = map(os.path.abspath, sys.argv[2:5]); R = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); shutil.rmtree(OUT, ignore_errors=True); H = OUT + "/home"; W = OUT + "/web"; os.makedirs(H); os.makedirs(W + "/latest/download")
def ok(x, what): print(("OK  " if x else "WRONG ") + what, flush=True); x or sys.exit(1)
env = {**os.environ, "HOME": H, "XDG_DATA_HOME": H + "/.local/share", "XDG_CONFIG_HOME": H + "/.config", "XDG_CACHE_HOME": H + "/.cache"}
subprocess.run(f'mkdir -p {OUT}/now && tar xzf {NOW} -C {OUT}/now && sh {OUT}/now/alcove/install.sh', shell=True, env=env, check=True, stdout=subprocess.DEVNULL); BIN = H + "/.local/lib/alcove/alcove"
def note(version, file):
    d = f"{W}/download/v{version}"; os.makedirs(d, exist_ok=True); shutil.copy(file, d + "/alcove-linux.tar.gz"); open(OUT + "/w.zip", "w").write("x")
    s = subprocess.run([R + "/target/release/examples/release", "sign", KEY, version, d + "/alcove-linux.tar.gz", OUT + "/w.zip"], capture_output=True, text=True, check=True).stdout; open(W + "/latest/download/update.txt", "w").write(s); return s
class Q(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
    def copyfile(self, a, b):
        while x := a.read(200_000): b.write(x); time.sleep(.03)
s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Q, directory=W)); threading.Thread(target=s.serve_forever, daemon=True).start(); BASE = f"http://127.0.0.1:{s.server_port}"
N = 0
def start(base=BASE):
    global N; N = 0; [os.path.exists(f"{OUT}/a.{x}") and os.remove(f"{OUT}/a.{x}") for x in ("do", "did")]; open(OUT + "/a.do", "w").close(); return subprocess.Popen([BIN], env={**env, "ALCOVE_HOME": OUT + "/data", "ALCOVE_FILM": OUT, "ALCOVE_ROLE": "a", "ALCOVE_FAKE": "1", "ALCOVE_BOOT": "127.0.0.1:1", "ALCOVE_UPDATE": base}, stderr=open(OUT + "/a.err", "a"))
def do(l):
    global N; N += 1; open(OUT + "/a.do", "a").write(l + "\n"); t = time.time()
    while time.time() - t < 10:
        L = open(OUT + "/a.did").read().splitlines() if os.path.exists(OUT + "/a.did") else []
        if len(L) >= N: return L[N - 1].split(" ", 1)[1]
        time.sleep(.03)
    sys.exit("no answer: " + l + open(OUT + "/a.err").read()[-900:])
def bye(p):
    global N; N += 1; open(OUT + "/a.do", "a").write("quit\n"); p.wait(9)          # it is gone before it can answer
def until(l, f, what, s=20):
    t = time.time()
    while time.time() - t < s:
        x = do(l)
        if f(x): return ok(True, f"{what}: {x!r}")
        time.sleep(.1)
    ok(False, f"{what}: {x!r}")
# nothing newer
p = start(); now = do("version"); note(now, NOW); time.sleep(2.5); ok(do("newest") == "", "nothing newer, nothing said"); do("look"); until("said", lambda x: "newest" in x, "asked by hand"); bye(p)
# a false note, and a false file
good = note("0.0.3", NEXT); open(W + "/latest/download/update.txt", "w").write(good.replace("0.0.3", "0.0.4")); p = start(); time.sleep(3); ok(do("newest") == "", "a note that is not signed right is not believed"); do("look"); until("said", lambda x: "GitHub" in x, "and it says so")
note("0.0.3", NEXT); do("look"); until("newest", lambda x: x == "0.0.3", "the new one is found"); do("shot found"); f = W + "/download/v0.0.3/alcove-linux.tar.gz"; b = bytearray(open(f, "rb").read()); b[5000] ^= 1; open(f, "wb").write(b); do("look"); until("fresh", lambda x: "did not work" in x, "a file that was tampered with is refused"); ok(open(BIN, "rb").read() == subprocess.run(["tar", "xzOf", NOW, "alcove/alcove"], capture_output=True).stdout, "the old one is untouched")
# for real, with something that has to survive
shutil.copy(NEXT, f); seen = set(); do("look"); t = time.time()
while p.poll() is None and time.time() - t < 40:
    try: L = open(OUT + "/a.do", "a").write("fresh\n"); time.sleep(.1); seen.add(open(OUT + "/a.did").read().splitlines()[-1].split(" ", 1)[1])
    except IndexError: pass
ok(p.poll() == 0, f"the old one says goodbye ({time.time() - t:.1f} s)"); ok(sum("%" in x for x in seen) > 2, f"percent on the way: {sorted(x for x in seen if '%' in x)[:4]}")
def running(): return [q for q in os.listdir("/proc") if q.isdigit() and os.path.exists(f"/proc/{q}/exe") and os.readlink(f"/proc/{q}/exe") == BIN]
t = time.time()
while not running() and time.time() - t < 10: time.sleep(.1)
time.sleep(2); ok(len(running()) == 1, "the new one opened by itself"); ok(open(OUT + "/data/version").read() == "0.0.3", "and it is 0.0.3"); ok(not os.path.exists(OUT + "/data/update"), "nothing is left behind"); os.kill(int(running()[0]), 15); print("ALL FINE")
