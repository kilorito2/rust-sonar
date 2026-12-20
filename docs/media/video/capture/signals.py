"""Reproduce señales de demostración en los cables de Rust Sonar (WASAPI) durante N segundos,
para que los vúmetros se muevan en las capturas: Juego = golpes rítmicos, Chat = «voz» (formantes
modulados), Media = acordes con bajo. Nivel moderado.

    python signals.py <segundos>
"""
import sys
import threading

import numpy as np
import sounddevice as sd

SR = 48000
secs = float(sys.argv[1])
n = int(SR * secs)
t = np.arange(n) / SR
rng = np.random.default_rng(7)


def env_hits(period, decay, jitter=0.0):
    e = np.zeros(n)
    k = 0.0
    while k < secs:
        i = int(k * SR)
        L = min(n - i, int(SR * decay * 6))
        e[i:i + L] += np.exp(-np.arange(L) / (SR * decay))
        k += period * (1 + jitter * rng.uniform(-1, 1))
    return e


# Juego: disparos/golpes = ruido filtrado con envolvente rápida + un «kick».
noise = rng.standard_normal(n)
noise = np.convolve(noise, np.ones(6) / 6, mode="same")
game = 0.5 * noise * env_hits(0.23, 0.05, 0.4) + 0.6 * np.sin(2 * np.pi * 55 * t) * env_hits(0.46, 0.12)

# Chat: sílabas (4-6 por segundo) con formantes.
syl = (np.sin(2 * np.pi * 4.7 * t) > -0.2) * (0.5 + 0.5 * np.sin(2 * np.pi * 0.31 * t + 1) ** 2)
syl = np.convolve(syl, np.ones(800) / 800, mode="same")
f0 = 140 + 25 * np.sin(2 * np.pi * 0.9 * t)
ph = 2 * np.pi * np.cumsum(f0) / SR
voice = sum(np.sin(k * ph) / k * np.exp(-((k * f0 - 700) / 500) ** 2) for k in range(1, 30))
chat = 0.9 * voice * syl

# Media: progresión de acordes + bajo + hi-hat.
chords = [(220, 277.2, 329.6), (196, 246.9, 293.7), (174.6, 220, 261.6), (196, 246.9, 311.1)]
media = np.zeros(n)
for i in range(int(secs / 1.6) + 1):
    a, b = int(i * 1.6 * SR), min(n, int((i + 1) * 1.6 * SR))
    if a >= n:
        break
    tt = t[a:b] - t[a]
    for f in chords[i % 4]:
        media[a:b] += 0.18 * np.sin(2 * np.pi * f * tt) * (0.6 + 0.4 * np.exp(-tt * 2))
    media[a:b] += 0.35 * np.sin(2 * np.pi * chords[i % 4][0] / 2 * tt)
media += 0.12 * rng.standard_normal(n) * env_hits(0.2, 0.02)


def play(sig, name, gain):
    dev = next(i for i, d in enumerate(sd.query_devices())
               if name in d["name"] and d["hostapi"] == 2 and d["max_output_channels"] > 0)
    x = (np.tanh(sig) * gain).astype(np.float32)
    sd.play(np.column_stack([x, x]), SR, device=dev, blocking=False)


streams = []
# SIGNAL_MEDIA_GAIN: lower it when the Media channel has a big boost (it would pin the meters).
import os
media_gain = float(os.environ.get("SIGNAL_MEDIA_GAIN", "0.30"))
for sig, name, g in [(game, "Juego", 0.30), (chat, "Chat", 0.35), (media, "Media", media_gain)]:
    dev = next(i for i, d in enumerate(sd.query_devices())
               if name in d["name"] and d["hostapi"] == 2 and d["max_output_channels"] > 0)
    x = (np.tanh(sig) * g).astype(np.float32)
    data = np.column_stack([x, x])
    pos = [0]

    def cb(out, frames, _t, _s, data=data, pos=pos):
        chunk = data[pos[0]:pos[0] + frames]
        out[:len(chunk)] = chunk
        out[len(chunk):] = 0
        pos[0] += frames

    s = sd.OutputStream(samplerate=SR, channels=2, device=dev, callback=cb, dtype="float32")
    s.start()
    streams.append(s)
sd.sleep(int(secs * 1000))
for s in streams:
    s.stop()
    s.close()
