#!/usr/bin/env python3
"""Makes data/tones: Alcove's own small sounds. One voice for all of them: a round, warm synth with a soft bass under it, played low and short.
Nothing rings: every overtone is a whole one, and a filter closes over it at once, like a hand on a string.
usage: python3 tools/tones.py OUT-DIR   (needs numpy and ffmpeg)"""
import numpy as np, subprocess, sys, os
R = 48000; OUT = sys.argv[1]; os.makedirs(OUT, exist_ok=True); rnd = np.random.default_rng(11); L = .09          # speakers that sleep swallow the beginning
def hz(n): return 440 * 2 ** (("C C#D D#E F F#G G#A A#B ".index(n[:-1].ljust(2)) // 2 - 9 + 12 * (int(n[-1]) - 4)) / 12)
def ease(x): x = np.clip(x, 0, 1); return x * x * (3 - 2 * x)
def voice(notes, long, bright=1500, dark=260, shut=.09, hold=.0, fall=.16, sub=.55, wide=.004, up=.006, slide=.028):
    """One line, played legato: `notes` are (when, which, how loud), and the voice slides from one to the next. The filter opens at every note and shuts again."""
    t = np.arange(int(R * long)) / R; f = np.full(len(t), hz(notes[0][1])); amp = np.zeros(len(t)); cut = np.full(len(t), float(dark))
    for i, (at, n, v) in enumerate(notes):
        if i: f = np.exp(np.log(f) + (np.log(hz(n)) - np.log(f)) * ease((t - at) / slide))
        x = t - at; e = ease(x / up) * np.exp(-np.maximum(x - up - hold, 0) / fall) * v; end = notes[i + 1][0] if i + 1 < len(notes) else 9; e *= 1 - ease((t - end) / .02); amp += e; cut = np.maximum(cut, np.where(x >= 0, dark + (bright - dark) * ease(x / .008) * np.exp(-np.maximum(x, 0) / shut), 0))
    out = np.zeros((2, len(t))); base = 2 * np.pi * np.cumsum(f) / R
    for ch, side in enumerate((-1, 1)):
        for d, g in ((0, .6), (side * wide, .4)):
            for k in range(1, 25):
                fk = f * k; lp = 1 / (1 + (fk / cut) ** 4); out[ch] += g * np.sin(base * (1 + d) * k) * lp * (1.0 if k == 1 else .85 / k ** 1.15)
        out[ch] += sub * np.sin(base / 2) * np.exp(-np.maximum(t - notes[0][0], 0) / .22)
    return out * amp
def thump(at, long, hi=150, lo=58, fall=.055, v=1.0):
    """The floor under it: felt more than heard."""
    t = np.arange(int(R * long)) / R; x = np.maximum(t - at, 0); f = lo + (hi - lo) * np.exp(-x / .018); y = np.sin(2 * np.pi * np.cumsum(f) / R) * ease(x / .003) * np.exp(-x / fall) * v; return np.stack([y, y])
def breath(at, long, rise, top, v):
    """A little moving air, for what lifts off or lands."""
    n = int(R * long); t = np.arange(n) / R; y = low(rnd.standard_normal((2, n)), top); y -= low(y, 250); y /= abs(y).max(); x = t - at; return y * v * np.where(x < 0, 0, ease(x / rise) * np.exp(-np.maximum(x - rise, 0) / .07))
def low(y, c):
    F = np.fft.rfft(y, axis=1); w = np.fft.rfftfreq(y.shape[1], 1 / R); return np.fft.irfft(F / (1 + (w / c) ** 4), y.shape[1], axis=1)
def close(y, wet):
    """A small furnished room: a few early echoes, darker each time, and no tail."""
    o = y.copy()
    for ms, g, ch in ((11, .55, 0), (17, .5, 1), (27, .36, 0), (37, .32, 1), (52, .2, 0), (67, .17, 1)): d = int(ms * R / 1000); o[ch, d:] += low(y[1 - ch:2 - ch], 1700)[0, :-d] * g * wet
    return o
def save(name, y, peak, top=5200, wet=.35):
    y = low(close(y, wet), top); y -= y.mean(1, keepdims=True); y = np.tanh(1.5 * y / abs(y).max()); e = int(.06 * R); y[:, -e:] *= np.cos(np.linspace(0, np.pi / 2, e)) ** 2; y *= 10 ** (peak / 20) / abs(y).max()
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(R), "-ac", "2", "-i", "-", "-map_metadata", "-1", "-fflags", "+bitexact", "-c:a", "libvorbis", "-q:a", "6", f"{OUT}/{name}.ogg"], input=y.T.astype("<f4").tobytes(), check=True)
    F = abs(np.fft.rfft(y[0])) ** 2; w = np.fft.rfftfreq(y.shape[1], 1 / R); print(f"{name:8} {y.shape[1] / R:.2f} s  centre {(F * w).sum() / F.sum():4.0f} Hz  above 2 kHz {100 * F[w > 2000].sum() / F.sum():.1f} %")
# into the lounge, and out: one round step up a fifth, one down
save("join", voice([(L, "A3", .85), (L + .105, "E4", 1)], .85, 1700, fall=.17) + thump(L, .85, v=.5), -9)
save("leave", voice([(L, "E4", .85), (L + .115, "A3", 1)], .85, 1050, shut=.07, fall=.15) + thump(L + .115, .85, 130, 52, v=.6), -9.5, 3800)
# a friend, the same step but smaller and lighter
save("came", voice([(L, "D4", .8), (L + .085, "G4", 1)], .65, 1500, fall=.11, sub=.35), -12)
save("went", voice([(L, "G4", .8), (L + .09, "D4", 1)], .65, 950, shut=.06, fall=.11, sub=.4), -12.5, 3600)
# live: it lifts off in three steps, with air under it. The end of it lands
save("live", voice([(L, "A3", .7), (L + .10, "E4", .85), (L + .20, "A4", 1)], 1.15, 2300, 300, .16, .05, .22) + thump(L, 1.15, 170, 55, .09, .7) + breath(L, 1.15, .22, 2600, .10), -8.5, 6200, .45)
save("unlive", voice([(L, "A4", .85), (L + .10, "E4", .9), (L + .20, "A3", 1)], 1.0, 1000, shut=.07, fall=.16) + thump(L + .20, 1.0, 140, 50, .08, .7), -10, 3600)
# somebody starts to watch, and stops
save("seen", voice([(L, "E4", .75), (L + .06, "B4", 1)], .55, 1700, shut=.06, fall=.085, sub=.3, slide=.02), -12)
save("unseen", voice([(L, "B4", .75), (L + .065, "E4", 1)], .55, 1000, shut=.05, fall=.085, sub=.35, slide=.02), -12.5, 3600)
# the chat: one soft knock for what comes, half of one for what I send, a tick for another channel
save("message", voice([(L, "E4", .7), (L + .045, "A4", 1)], .5, 1800, shut=.05, fall=.075, sub=.45, slide=.014) + thump(L, .5, 170, 80, .03, .35), -11)
save("send", voice([(L, "A3", .8), (L + .04, "D4", 1)], .4, 1100, shut=.035, fall=.05, sub=.4, slide=.02), -16, 3600)
save("channel", voice([(L, "D4", 1)], .32, 900, shut=.02, fall=.028, sub=.4) + thump(L, .32, 200, 95, .018, .5), -17, 3200)
# I ring: a slow pulse that waits. Over and over, 3 s apart
save("calling", voice([(L, "A3", 1)], 1.3, 800, 230, .12, .16, .13) + voice([(L, "E4", .6)], 1.3, 800, 230, .12, .16, .13, .0) + np.roll(voice([(L, "A3", .7)], 1.3, 700, 230, .1, .10, .12) + voice([(L, "E4", .4)], 1.3, 700, 230, .1, .10, .12, 0), int(.42 * R), axis=1), -15, 3000)
# somebody rings me: a groove in A, with a bass. 3.2 s, over and over
y = np.zeros((2, int(R * 3.2))); B = .2
def at(part, when):
    i = int(when * R); n = min(part.shape[1], y.shape[1] - i); y[:, i:i + n] += part[:, :n]
for bar, (bass, tune) in enumerate((("A2", (("E4", 0), ("A4", 1), ("B4", 2), ("A4", 3.5), ("E4", 5))), ("F2", (("C5", 0), ("B4", 1), ("A4", 2), ("E4", 3.5), ("G4", 5))))):
    for n, s in tune: at(voice([(0, n, 1)], .7, 2300, 320, .10, .03, .14, .25), .02 + bar * 1.6 + s * B)
    for s in (0, 3.5, 5): at(voice([(0, bass, .95)], .6, 700, 200, .12, .06, .13, .5) + thump(0, .6, 150, 55, .06, .8 if s == 0 else .4), .02 + bar * 1.6 + s * B)
save("ring", y, -6.5, 5600, .45)
