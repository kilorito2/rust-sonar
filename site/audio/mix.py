"""Arma los bucles de la página con las tomas de audio/src y saca las envolventes de los LED.

    python audio/mix.py        (necesita ffmpeg y numpy)

Cada archivo lleva un margen repetido a los dos lados: el MP3 agrega silencio al principio y al
final, y con el margen el bucle (loopStart/loopEnd en main.js) nunca llega a tocarlo.
"""
import json, pathlib, subprocess
import numpy as np

HERE = pathlib.Path(__file__).parent
OUT = HERE.parent / 'public' / 'audio'
RATE, LOOP, PAD, STEP = 44100, 16.0, 0.15, 0.04
db = lambda v: 10 ** (v / 20)
n = lambda s: int(round(s * RATE))


def load(name):
    raw = subprocess.run(['ffmpeg', '-v', 'error', '-i', HERE / 'src' / f'{name}.mp3', '-f', 'f32le', '-ac', '2', '-ar', str(RATE), '-'], capture_output=True, check=True).stdout
    return np.frombuffer(raw, '<f4').reshape(-1, 2).astype(np.float64)


def rms(x):
    """Nivel de lo que suena, sin contar los silencios."""
    k = n(0.05)
    p = (x[: len(x) // k * k].reshape(-1, k, 2) ** 2).mean((1, 2))
    return np.sqrt(p[p > p.max() * 1e-3].mean())


def level(x, target):
    return x * (db(target) / rms(x))


def limit(x, ceiling=0.89):
    """Baja los picos con una curva suave de 5 ms por lado, sin recortar la onda."""
    k = n(0.005)
    peak = np.abs(x).max(1)
    held = np.lib.stride_tricks.sliding_window_view(np.pad(peak, k, mode='wrap'), 2 * k + 1).max(1)
    gain = np.minimum(1, ceiling / np.maximum(held, 1e-9))
    w = np.hanning(2 * k + 1)
    return x * np.convolve(np.pad(gain, k, mode='wrap'), w / w.sum(), 'valid')[:, None]


def put(bed, clip, at, gain=1.0, pan=0.0):
    """Suma una toma; lo que pasa del final sigue al principio, así el bucle no se corta."""
    fade = n(0.012)
    clip = clip.copy()
    clip[-fade:] *= np.linspace(1, 0, fade)[:, None]
    idx = (n(at) + np.arange(len(clip))) % len(bed)
    np.add.at(bed, idx, clip * gain * np.array([np.sqrt((1 - pan)), np.sqrt((1 + pan))]))


def tile(x, seconds, cross=0.5):
    """Estira un fondo continuo a `seconds` y funde el final con el principio."""
    need, c = n(seconds), n(cross)
    x = np.concatenate([x] * int(np.ceil((need + c) / len(x))))[: need + c].copy()
    r = np.sqrt(np.linspace(0, 1, c))[:, None]
    x[:c] = x[:c] * r + x[need:] * r[::-1]
    return x[:need]


def music():
    """Busca los 16 s (8 compases a 120) que mejor empalman consigo mismos."""
    x = load('musica')
    mono = x.mean(1)
    hop = n(0.01)
    e = np.sqrt((mono[: len(mono) // hop * hop].reshape(-1, hop) ** 2).mean(1))
    on = np.maximum(0, np.diff(np.log(e + 1e-3)))
    lag = np.array([np.dot(on[: -k], on[k:]) for k in range(30, 110)])
    print('  pulso (s):', (30 + np.argsort(lag)[::-1][:4]) * 0.01)
    beat = max(range(50), key=lambda p: on[p::50].sum()) * 0.01
    best = (-1, 0, 0)
    w = n(1.0)
    for b in np.arange(beat, len(mono) / RATE - LOOP - 1.05, 0.5):
        a = mono[n(b): n(b) + w]
        for d in range(-n(0.02), n(0.02), 8):
            i = n(b + LOOP) + d
            c = mono[i: i + w]
            r = np.dot(a, c) / np.sqrt(np.dot(a, a) * np.dot(c, c) + 1e-12)
            if r > best[0]:
                best = (r, b, d)
    r, b, d = best
    print(f'  empalme: parecido {r:.3f}, empieza en {b:.2f} s, corrimiento {d / RATE * 1000:.1f} ms')
    size = n(LOOP)
    cut = x[n(b): n(b) + size + d].copy()
    # Ajusta la duración exacta (menos de 20 ms en 16 s: no se oye) y funde la entrada.
    if d:
        t = np.linspace(0, len(cut) - 1, size)
        cut = np.stack([np.interp(t, np.arange(len(cut)), cut[:, k]) for k in (0, 1)], 1)
    c = n(0.03)
    tail = x[n(b) + size + d: n(b) + size + d + c]
    k = np.linspace(0, 1, c)[:, None]
    cut[:c] = cut[:c] * k + tail * (1 - k)
    return cut


def save(name, x, bitrate, channels=1):
    p = n(PAD)
    if channels == 1:  # ffmpeg sumaría los dos lados con 3 dB de más
        x = x.mean(1, keepdims=True)
    full = np.concatenate([x[-p:], x, x[:p]]).astype('<f4')
    OUT.mkdir(parents=True, exist_ok=True)
    f = OUT / f'{name}.mp3'
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'f32le', '-ac', str(channels), '-ar', str(RATE), '-i', '-', '-c:a', 'libmp3lame', '-b:a', bitrate, '-map_metadata', '-1', f], input=full.tobytes(), check=True)
    k = n(STEP)
    e = np.sqrt((x[: len(x) // k * k].reshape(-1, k, x.shape[1]) ** 2).mean((1, 2)))
    env[name] = ''.join(chr(35 + int(round(min(1, v) ** 0.5 * 56))) for v in e)  # sin comillas ni barras
    print(f'{name:8} {len(x) / RATE:5.1f} s  {f.stat().st_size / 1024:5.0f} KB  pico {20 * np.log10(np.abs(x).max()):5.1f} dB')


env = {}

# Juego: viento de fondo, pasos, recarga, tiros y una granada. Los tiros caen justo con el «¡cuidado!».
game = level(tile(load('ambiente'), LOOP), -31)
steps, burst, boom, reload_ = (load(k) for k in ('pasos', 'rafaga', 'granada', 'recarga'))
put(game, level(steps, -23), 0.2, 1, -0.3)
put(game, level(burst, -15), 2.9, 1, 0.35)
put(game, level(burst, -17), 4.1, 1, 0.45)
put(game, level(reload_, -22), 6.1, 1, -0.1)
put(game, level(steps, -22), 7.6, 1, 0.2)
put(game, level(boom, -15), 9.9, 1, -0.35)
put(game, level(burst, -20), 12.4, 1, -0.6)
put(game, level(steps, -23), 13.3, 1, 0.0)
save('game', limit(level(game, -18)), '112k', 2)
save('media', limit(level(music(), -17)), '128k', 2)
aux = np.zeros((n(LOOP), 2))
for at in (1.0, 6.5, 12.0):
    put(aux, load('aviso'), at)
save('notice', limit(level(aux, -17)), '40k')

for lang in ('es', 'en'):
    chat = np.zeros((n(LOOP), 2))
    put(chat, level(load(f'{lang}-amigo'), -15), 0.3)
    put(chat, level(load(f'{lang}-amiga'), -15), 9.3)
    save(f'chat-{lang}', limit(chat), '64k')
    you = np.zeros((n(LOOP / 2), 2))
    put(you, level(load(f'{lang}-tu'), -15), 0.5)
    save(f'mic-{lang}', limit(you), '64k')
save('fan', level(tile(load('ventilador'), LOOP / 2), -18), '64k')

plug = load('enchufe')
plug = level(plug, -20) * np.minimum(1, np.linspace(0, 40, len(plug)))[:, None]
subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'f32le', '-ac', '2', '-ar', str(RATE), '-i', '-', '-ac', '1', '-c:a', 'libmp3lame', '-b:a', '64k', '-map_metadata', '-1', OUT / 'plug.mp3'], input=limit(plug, 0.7).astype('<f4').tobytes(), check=True)

(HERE.parent / 'src' / 'envelopes.json').write_text(json.dumps(env, indent=1) + '\n', encoding='utf-8')
