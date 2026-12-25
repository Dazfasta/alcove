"""Compares what was said with what was heard. usage: voice_score.py speech.wav heard.raw"""
import sys, wave, numpy as np
w = wave.open(sys.argv[1]); r = w.getframerate(); a = np.frombuffer(w.readframes(w.getnframes()), np.int16).astype(float) / 32768
a = np.interp(np.arange(0, len(a), r / 48000), np.arange(len(a)), a)
b = np.fromfile(sys.argv[2], np.int16).reshape(-1, 2).mean(axis=1) / 32768
N, H = 960, 480
def bands(x):
    f = np.array([np.abs(np.fft.rfft(x[i:i + N] * np.hanning(N)))**2 for i in range(0, len(x) - N, H)])
    edges = np.unique((np.geomspace(100, 14000, 33) / 50).astype(int))
    return 10 * np.log10(np.array([f[:, p:q].sum(axis=1) for p, q in zip(edges, edges[1:])]).T + 1e-7), f
A, fa = bands(a); B, fb = bands(b)
ea, eb = fa.sum(axis=1), fb.sum(axis=1)
env = lambda e: np.log10(e + 1e-6) - np.log10(e + 1e-6).mean()
x, y = env(ea), env(eb); n = 1 << 14
c = np.fft.irfft(np.fft.rfft(y, n) * np.conj(np.fft.rfft(x, n)), n); lag = int(np.argmax(c[:max(1, len(y) - len(x) // 2)]))
m = min(len(A), len(B) - lag); A, B, ea, eb = A[:m], B[lag:lag + m], ea[:m], eb[lag:lag + m]
talk = ea > ea.max() * 1e-3
# how alike the colour of the sound is while somebody speaks, band by band over time
like = np.mean([np.corrcoef(A[talk, k], B[talk, k])[0, 1] for k in range(A.shape[1])])
gain = np.median(10 * np.log10((eb[talk] + 1e-9) / (ea[talk] + 1e-9)))
gone = np.mean(eb[talk] * 10**(-gain / 10) < ea[talk] * 0.03) * 100
spec = fb[lag:lag + m][talk].mean(axis=0); top = np.nonzero(spec > spec.max() * 1e-5)[0].max() * 50
print(f"likeness {like:.2f}  dropouts {gone:.1f}%  level {gain:+.1f} dB  highest {top/1000:.1f} kHz  peak {np.abs(b).max():.2f}")
