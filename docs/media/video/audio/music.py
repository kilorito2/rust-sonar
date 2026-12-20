"""Soundtrack for the promo video, synthesised from scratch with numpy (no samples, no licences).

    python audio/music.py            -> public/audio/soundtrack.wav

120 BPM, so one beat is 15 frames at 30 fps. Scene lengths in src/timeline.json are chosen so every
transition's midpoint lands on a beat: the whooshes and hits below line up with the cuts.
Layers: pad (Am-F-C-G), bass, kick, clap, hats, pluck arpeggio, risers, a whoosh per transition,
soft blips on the benchmark badges and on the phone taps (src/remote-track.json).
"""
import json
import wave
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
SR = 48000
BPM = 120
BEAT = 60 / BPM
rng = np.random.default_rng(3)

tl = json.loads((ROOT / "src/timeline.json").read_text())
FPS, T = tl["fps"], tl["transition"]
starts, s = {}, 0
for sc in tl["scenes"]:
    starts[sc["id"]] = s
    s += sc["d"] - T
END_F = s + T
DUR = END_F / FPS + 0.2
N = int(DUR * SR)
t = np.arange(N) / SR

def sec(frame):
    return frame / FPS

GRID0 = sec(starts["hook"] + T // 2)  # beat 0 = middle of the first transition
MIX_IN = sec(starts["mixer"] + T // 2)  # full groove
OUTRO = sec(starts["outro"] + T // 2)  # groove stops


def midi(n):
    return 440.0 * 2 ** ((n - 69) / 12)


CHORDS = [  # (bass root, pad notes)
    (45, [57, 60, 64, 69]),  # Am
    (41, [53, 57, 60, 65]),  # F
    (48, [55, 60, 64, 67]),  # C
    (43, [55, 59, 62, 67]),  # G
]


def chord_at(time):
    if time < GRID0:
        return 0
    return int((time - GRID0) // (4 * BEAT)) % 4


# ---------------------------------------------------------------- helpers

def lowpass(x, fc, order=2):
    X = np.fft.rfft(x)
    f = np.fft.rfftfreq(len(x), 1 / SR)
    X *= 1 / np.sqrt(1 + (f / fc) ** (2 * order))
    return np.fft.irfft(X, len(x))


def highpass(x, fc, order=2):
    X = np.fft.rfft(x)
    f = np.fft.rfftfreq(len(x), 1 / SR)
    X *= 1 / np.sqrt(1 + (fc / np.maximum(f, 1e-3)) ** (2 * order))
    return np.fft.irfft(X, len(x))


def saw(freq, tt, phase=0.0):
    return 2 * ((freq * tt + phase) % 1.0) - 1


def swept_noise(length, f_from, f_to, width=0.35, shape=None):
    """Noise through a band-pass whose centre glides f_from -> f_to (log), via STFT."""
    n = int(length * SR)
    hop, win = 512, 2048
    noise = rng.standard_normal(n + win)
    out = np.zeros(n + win)
    w = np.hanning(win)
    freqs = np.fft.rfftfreq(win, 1 / SR)
    lf = np.log(np.maximum(freqs, 1))
    frames = range(0, n, hop)
    for i, a in enumerate(frames):
        x = a / max(1, n - 1)
        c = np.exp(np.log(f_from) + (np.log(f_to) - np.log(f_from)) * (shape(x) if shape else x))
        mask = np.exp(-0.5 * ((lf - np.log(c)) / width) ** 2)
        seg = np.fft.irfft(np.fft.rfft(noise[a:a + win] * w) * mask, win)
        out[a:a + win] += seg * w
    return out[:n] / (np.max(np.abs(out[:n])) + 1e-9)


def place(dst, src, at_s, gain=1.0, pan=0.0):
    """Adds mono src into stereo dst at time at_s with constant-power pan (-1 left … 1 right)."""
    i = int(at_s * SR)
    if i >= dst.shape[1] or i + len(src) <= 0:
        return
    j0 = max(0, -i)
    src = src[j0:]
    i = max(0, i)
    n = min(len(src), dst.shape[1] - i)
    ang = (pan + 1) * np.pi / 4
    dst[0, i:i + n] += src[:n] * gain * np.cos(ang)
    dst[1, i:i + n] += src[:n] * gain * np.sin(ang)


def reverb(x, seconds=1.6, mix=0.25):
    ir_n = int(seconds * SR)
    ir_t = np.arange(ir_n) / SR
    out = np.zeros_like(x)
    for ch in range(2):
        ir = rng.standard_normal(ir_n) * np.exp(-ir_t / (seconds / 5))
        ir = lowpass(ir, 5000)
        ir /= np.sqrt(np.sum(ir ** 2))
        size = 1 << int(np.ceil(np.log2(x.shape[1] + ir_n)))
        wet = np.fft.irfft(np.fft.rfft(x[ch], size) * np.fft.rfft(ir, size), size)[: x.shape[1]]
        out[ch] = x[ch] * (1 - mix) + wet * mix
    return out


beats = np.arange(int((DUR - GRID0) / BEAT) + 1) * BEAT + GRID0
mix = np.zeros((2, N))
music_bus = np.zeros((2, N))  # gets reverb

# ---------------------------------------------------------------- pad
pad = np.zeros((2, N))
chord_idx = np.array([chord_at(x) for x in np.arange(0, DUR, BEAT)])
seg_len = int(BEAT * SR)
for k, ci in enumerate(chord_idx):
    a = k * seg_len
    b = min(N, a + seg_len)
    if a >= N:
        break
    tt = t[a:b]
    for v, note in enumerate(CHORDS[ci][1]):
        f = midi(note)
        for det, pan in ((-0.07, -0.6), (0.0, 0.0), (0.07, 0.6)):
            ff = f * 2 ** (det / 12)
            sig = saw(ff, tt, phase=(v * 0.37 + det) % 1)
            ang = (pan + 1) * np.pi / 4
            pad[0, a:b] += sig * np.cos(ang)
            pad[1, a:b] += sig * np.sin(ang)
# smooth chord seams, then a soft low-pass that opens up during the intro
for ch in range(2):
    pad[ch] = np.convolve(pad[ch], np.hanning(1200) / np.sum(np.hanning(1200)), mode="same")
dark = np.stack([lowpass(pad[c], 700) for c in range(2)])
bright = np.stack([lowpass(pad[c], 2600) for c in range(2)])
open_ = np.clip((t - 0.5) / (GRID0 - 0.5), 0, 1) ** 1.5
open_ = np.where(t > OUTRO, np.clip(1 - (t - OUTRO) / 3, 0.3, 1), open_)
pad = dark * (1 - open_) + bright * open_
pad_env = np.clip(t / 2.5, 0, 1) * np.where(t > OUTRO + 0.6, np.exp(-(t - OUTRO - 0.6) / 1.8), 1)
music_bus += pad * pad_env * 0.11

# ---------------------------------------------------------------- kick (with sidechain envelope)
kick_len = int(0.4 * SR)
kt = np.arange(kick_len) / SR
kf = 46 + 110 * np.exp(-kt / 0.035)
kick = np.sin(2 * np.pi * np.cumsum(kf) / SR) * np.exp(-kt / 0.22)
kick += 0.25 * lowpass(rng.standard_normal(kick_len), 3000) * np.exp(-kt / 0.006)
duck = np.ones(N)
for i, b in enumerate(beats):
    if b >= OUTRO + 0.01:
        break
    full = b >= MIX_IN - 1e-6
    place(mix, kick, b, gain=0.55 if full else 0.38)
    j = int(b * SR)
    L = min(N - j, int(0.3 * SR))
    duck[j:j + L] = np.minimum(duck[j:j + L], 1 - 0.55 * np.exp(-np.arange(L) / SR / 0.09))
# final hit at the outro
place(mix, kick, OUTRO, gain=0.6)

music_bus *= duck

# ---------------------------------------------------------------- bass
bass = np.zeros(N)
for b in beats:
    if b >= OUTRO:
        break
    for half in (0, 0.5):
        st = b + half * BEAT
        ci = chord_at(st + 1e-3)
        f = midi(CHORDS[ci][0])
        L = int(BEAT * 0.48 * SR)
        tt = np.arange(L) / SR
        note = 0.6 * saw(f, tt) + 0.8 * np.sin(2 * np.pi * f * tt)
        env = (1 - np.exp(-tt / 0.004)) * np.exp(-tt / 0.18)
        i = int(st * SR)
        n = min(L, N - i)
        bass[i:i + n] += (note * env)[:n] * (1.0 if st >= MIX_IN else 0.6)
bass = lowpass(bass, 420, order=3) * duck
place(mix, bass, 0, gain=0.42)

# ---------------------------------------------------------------- clap and hats
clap_len = int(0.35 * SR)
ct = np.arange(clap_len) / SR
clap_n = rng.standard_normal(clap_len)
clap = highpass(lowpass(clap_n, 3200), 900) * (np.exp(-ct / 0.07) + 0.5 * np.exp(-np.maximum(ct - 0.012, 0) / 0.05) * (ct > 0.012))
clap /= np.max(np.abs(clap))
hat_len = int(0.08 * SR)
hat = highpass(rng.standard_normal(hat_len), 7500, order=3) * np.exp(-np.arange(hat_len) / SR / 0.018)
hat /= np.max(np.abs(hat))
for i, b in enumerate(beats):
    if b < MIX_IN - 1e-6 or b >= OUTRO:
        continue
    if i % 4 in (1, 3):
        place(music_bus, clap, b, gain=0.2, pan=0.05)
    place(mix, hat, b + BEAT / 2, gain=0.10, pan=0.35)
    if i % 2 == 0:
        place(mix, hat, b + BEAT * 0.75, gain=0.045, pan=-0.3)

# ---------------------------------------------------------------- pluck arpeggio (16ths)
pl_len = int(0.3 * SR)
pt = np.arange(pl_len) / SR
pattern = [0, 2, 1, 3, 2, 1, 3, 2]
for i, b in enumerate(beats):
    if b < MIX_IN - 1e-6 or b >= OUTRO:
        continue
    for k in range(4):
        st = b + k * BEAT / 4
        ci = chord_at(st + 1e-3)
        note = CHORDS[ci][1][pattern[(i * 4 + k) % len(pattern)] % 4] + 12
        f = midi(note)
        tone = (saw(f, pt) * 0.5 + np.sign(np.sin(2 * np.pi * f * pt)) * 0.2) * np.exp(-pt / 0.09)
        place(music_bus, tone, st, gain=0.045, pan=0.45 if k % 2 else -0.45)
intro_arp = np.zeros((2, N))
k = 0
st = 0.8
while st < MIX_IN - 0.05:
    ci = chord_at(st + 1e-3)
    note = CHORDS[ci][1][[0, 1, 2, 3, 2, 1][k % 6]] + 12
    f = midi(note)
    tone = np.sin(2 * np.pi * f * pt) * np.exp(-pt / 0.16) + 0.3 * np.sin(4 * np.pi * f * pt) * np.exp(-pt / 0.05)
    place(intro_arp, tone, st, gain=0.05 * min(1, st / 2.5), pan=0.4 if k % 2 else -0.4)
    st += BEAT / 2
    k += 1
music_bus += intro_arp
arp_lp = np.stack([lowpass(music_bus[c], 4200) for c in range(2)])
music_bus = arp_lp

# ---------------------------------------------------------------- risers, crash, whooshes, impacts
riser = swept_noise(GRID0 - 0.6, 250, 7000, width=0.3, shape=lambda x: x ** 2)
riser *= np.linspace(0, 1, len(riser)) ** 2
place(mix, riser, 0.6, gain=0.2)

crash_len = int(2.2 * SR)
crash = highpass(rng.standard_normal(crash_len), 4500) * np.exp(-np.arange(crash_len) / SR / 0.55)
crash /= np.max(np.abs(crash))
sub_len = int(1.2 * SR)
st_ = np.arange(sub_len) / SR
sub = np.sin(2 * np.pi * np.cumsum(38 + 50 * np.exp(-st_ / 0.08)) / SR) * np.exp(-st_ / 0.45)

for key in ("hook", "mixer", "remote", "benchmark"):
    place(mix, crash, sec(starts[key] + T // 2), gain=0.13 if key != "hook" else 0.18)
place(mix, sub, GRID0, gain=0.35)
place(mix, sub, OUTRO, gain=0.35)
place(mix, crash, OUTRO, gain=0.2)

whoosh_len = 0.9
for sc in tl["scenes"][1:]:
    mid = sec(starts[sc["id"]] + T // 2)
    w = swept_noise(whoosh_len, 400, 3500, width=0.45, shape=lambda x: np.sin(np.pi * x))
    env = np.sin(np.pi * np.linspace(0, 1, len(w))) ** 2
    # pan sweep left -> right
    half = len(w) // 2
    place(mix, (w * env)[:half], mid - whoosh_len / 2, gain=0.13, pan=-0.5)
    place(mix, (w * env)[half:], mid, gain=0.13, pan=0.5)

# ---------------------------------------------------------------- blips (UI)
def blip(freq=1320, length=0.09):
    L = int(length * SR)
    bt = np.arange(L) / SR
    return (np.sin(2 * np.pi * freq * bt) + 0.35 * np.sin(2 * np.pi * freq * 1.5 * bt)) * np.exp(-bt / 0.025)

bench0 = starts["benchmark"]
for i in range(4):
    place(mix, blip(1320 + i * 110), sec(bench0 + 24 + i * 18 + 45), gain=0.10, pan=0.2)

track = ROOT / "src/remote-track.json"
if track.exists():
    rt = json.loads(track.read_text())
    off = starts["remote"] + rt["offsetFrames"]
    for e in rt["events"]:
        at = sec(off) + e["t"] / 1000
        place(mix, blip(1700 if e["type"] == "tap" else 1100, 0.06), at, gain=0.07 if e["type"] == "tap" else 0.05, pan=0.4)

# ---------------------------------------------------------------- master
mix += reverb(music_bus, 1.8, 0.28)
fade_in = np.clip(t / 0.4, 0, 1)
fade_out = np.clip((DUR - 0.2 - t) / 2.5, 0, 1)
mix *= fade_in * fade_out
mix = np.tanh(mix * 1.6) / 1.6
mix /= np.max(np.abs(mix)) / 0.89  # peak about -1 dBFS
rms = np.sqrt(np.mean(mix[:, int(GRID0 * SR):int(OUTRO * SR)] ** 2))
mix *= min(1.0, 0.15 / rms)  # keep it a background track
out = ROOT / "public/audio/soundtrack.wav"
out.parent.mkdir(parents=True, exist_ok=True)
pcm = (mix.T * 32767).astype("<i2")
with wave.open(str(out), "wb") as wf:
    wf.setnchannels(2)
    wf.setsampwidth(2)
    wf.setframerate(SR)
    wf.writeframes(pcm.tobytes())
print(f"{out} · {DUR:.1f} s · scene starts {starts}")
