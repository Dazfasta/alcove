#!/usr/bin/env python3
"""Makes data/tones: Alcove's own small sounds. One family: soft wood and glass, in stereo, in a small warm room, all from the same five notes.
usage: python3 tools/tones.py OUT-DIR   (needs numpy and ffmpeg)"""
import numpy as np, subprocess, sys, os
R = 48000; OUT = sys.argv[1]; os.makedirs(OUT, exist_ok=True); rnd = np.random.default_rng(7)
N = {n: 440 * 2 ** (k / 12) for n, k in dict(D3=-19, A3=-12, D4=-7, E4=-5, Fs4=-3, A4=0, B4=2, D5=5, E5=7, Fs5=9, A5=12, B5=14, D6=17, E6=19).items()}
def env(t, up, down): return np.clip(t / up, 0, 1) ** 1.5 * np.exp(-np.maximum(t - up, 0) / down)
def wood(f, long=1.2, soft=.5, glide=0.0):
    """A mallet on wood, with a thread of glass above it: the high parts die first, as in a real one."""
    t = np.arange(int(R * long)) / R; ph = 2 * np.pi * f * (t - glide * .03 * (1 - np.exp(-t / .03))); y = np.zeros((2, len(t)))
    for ch, d in enumerate((-.0011, .0011)):
        p = ph * (1 + d); body = np.sin(p) * env(t, .003, .30) + .20 * np.sin(2 * p + .3) * env(t, .003, .16); bar = .26 * (1 - soft * .5) * np.sin(3.93 * p) * env(t, .002, .055); tip = .07 * (1 - soft) * np.sin(9.2 * p) * env(t, .001, .018); glass = .10 * np.sin(4.0 * p + 1.5 * np.sin(p) * np.exp(-t / .2)) * env(t, .012, .42)
        y[ch] = body + bar + tip + glass
    return y
def air(fs, long, up, down):
    """A breath of chord under the notes."""
    t = np.arange(int(R * long)) / R; y = np.zeros((2, len(t)))
    for f in fs:
        for ch in (0, 1):
            for d in (-.0025, 0, .0027): y[ch] += np.sin(2 * np.pi * f * (1 + d) * t + rnd.uniform(0, 6.28)) / 3
    return y * env(t, up, down) / len(fs)
def put(to, y, at, loud=1.0, side=0.0):
    i = int(at * R); n = min(y.shape[1], to.shape[1] - i); a = (side + 1) * np.pi / 4; to[0, i:i + n] += y[0, :n] * loud * np.cos(a) * 1.414; to[1, i:i + n] += y[1, :n] * loud * np.sin(a) * 1.414
def low(y, hz):
    f = np.fft.rfft(y, axis=1); w = np.fft.rfftfreq(y.shape[1], 1 / R); return np.fft.irfft(f / (1 + (w / hz) ** 4) ** .5, y.shape[1], axis=1)
def room(y, wet=.2, size=.32):
    n = int(R * size * 5); t = np.arange(n) / R; h = rnd.standard_normal((2, n)) * np.exp(-t / size) * np.clip((t - .008) / .01, 0, 1); h = low(h, 3800); h -= low(h, 180); h /= np.sqrt((h ** 2).sum(1, keepdims=True)); m = y.shape[1] + n; w = np.fft.irfft(np.fft.rfft(y, m, axis=1) * np.fft.rfft(h, m, axis=1), m, axis=1)[:, :y.shape[1]]; return y + wet * w
def save(name, y, peak, top=9000, wet=.2, size=.32, loop=False):
    y = room(low(y, top), wet, size); y -= y.mean(1, keepdims=True); y = np.tanh(y / abs(y).max() * 1.1); e = int(.12 * R); y[:, -e:] *= np.cos(np.linspace(0, np.pi / 2, e)) ** 2; y *= 10 ** (peak / 20) / abs(y).max()
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(R), "-ac", "2", "-i", "-", "-map_metadata", "-1", "-fflags", "+bitexact", "-c:a", "libvorbis", "-q:a", "6", f"{OUT}/{name}.ogg"], input=y.T.astype("<f4").tobytes(), check=True); print(name, round(y.shape[1] / R, 2), "s  peak", round(20 * np.log10(abs(y).max()), 1), " rms", round(20 * np.log10(np.sqrt((y ** 2).mean())), 1))
def new(long): return np.zeros((2, int(R * long)))
L = .10          # speakers that sleep swallow the beginning
# into the lounge: a door that opens. Out: the same door, closing
y = new(1.7); [put(y, wood(N[n], soft=.45), L + a, v, s) for n, a, v, s in (("D4", 0, .85, -.35), ("A4", .10, .9, 0), ("E5", .20, 1, .35))]; put(y, air([N["D4"], N["A4"], N["E5"]], 1.4, .16, .38), L + .08, .28); put(y, wood(N["D3"], soft=1), L, .35); save("join", y, -9)
y = new(1.6); [put(y, wood(N[n], soft=.75), L + a, v, s) for n, a, v, s in (("E5", 0, .8, .35), ("A4", .11, .9, 0), ("D4", .23, 1, -.35))]; put(y, wood(N["D3"], soft=1), L + .24, .5); put(y, air([N["D4"], N["A4"]], 1.2, .05, .3), L + .2, .18); save("leave", y, -10, 6000)
# a friend comes, a friend goes
y = new(1.3); put(y, wood(N["A4"], soft=.55), L, .8, .25); put(y, wood(N["D5"], soft=.45), L + .11, 1, .45); save("came", y, -12.5)
y = new(1.3); put(y, wood(N["D5"], soft=.75), L, .8, .45); put(y, wood(N["A4"], soft=.8), L + .12, 1, .25); save("went", y, -13.5, 6000)
# on the air: it lifts off. And lands
y = new(2.1); [put(y, wood(N[n], soft=.3), L + .055 * i, .55 + .09 * i, -.5 + .2 * i) for i, n in enumerate(("D4", "A4", "D5", "E5", "A5", "E6"))]; put(y, air([N["D4"], N["A4"], N["E5"], N["Fs5"]], 1.8, .30, .42), L + .05, .55); put(y, wood(N["D3"], soft=1), L, .5); save("live", y, -9, 11000, .26, .42)
y = new(1.6); [put(y, wood(N[n], soft=.8), L + .075 * i, .9 - .08 * i, .4 - .27 * i) for i, n in enumerate(("A5", "E5", "A4", "D4"))]; put(y, air([N["D4"], N["A4"]], 1.2, .04, .3), L + .2, .2); save("unlive", y, -11.5, 5500)
# a drop of glass
y = new(.95); put(y, wood(N["A5"], .7, .35, glide=1.6), L, .8, .12); put(y, wood(N["E6"], .6, .6), L + .055, .35, -.25); save("message", y, -12.5, 10000, .22, .26)
# I ring: a heart that waits. 3 s, over and over
y = new(1.7); [put(y, wood(N[n], soft=.95), L + a, v, s) for n, a, v, s in (("D4", 0, .9, -.2), ("A4", .0, .55, .2), ("D4", .26, .6, -.2), ("A4", .26, .4, .2))]; save("calling", y, -15, 4500)
# somebody rings me: a tune worth answering. 3.2 s, over and over
y = new(3.2); T = (("D5", 0, .8), ("A4", .16, .6), ("E5", .32, .85), ("Fs5", .48, .9), ("A5", .80, 1), ("E5", .96, .65), ("Fs5", 1.12, .8), ("D5", 1.44, .8), ("B4", 1.60, .6), ("E5", 1.76, .85))
for i, (n, a, v) in enumerate(T): put(y, wood(N[n], soft=.35), .02 + a, v, .4 if i % 2 else -.4)
for n, a in (("D4", 0), ("A3", .80), ("B4", 1.44)): put(y, wood(N[n] / (2 if n == "B4" else 1), 1.4, 1), .02 + a, .7)
put(y, air([N["D4"], N["A4"], N["Fs4"]], 2.6, .2, .8), .02, .3); save("ring", y, -6, 9500, .24, .4)
# what I send leaves softly, and another channel is a page that turns
y = new(.75); put(y, wood(N["D5"], .6, .7, glide=-1.2), L, .8, -.12); put(y, wood(N["A5"], .5, .8), L + .045, .3, .2); save("send", y, -16, 7000, .16, .2)
y = new(.7); put(y, wood(N["A4"], .5, .9), L, .7, -.3); put(y, wood(N["E5"], .5, .85), L + .06, .75, .3); save("channel", y, -17, 6500, .16, .2)
