"""Revela las tomas de shots/raw (exposición, halo del lente, viñeta y grano) y las deja en public/img.

    python shots/develop.py            # todas, para la web
    python shots/develop.py carpeta    # en .png, para mirarlas
"""
import re
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

RAW = Path(__file__).with_name("raw")
INK = 0x0A / 255


def load(f: Path) -> np.ndarray:
    w, h = map(int, re.search(r"\.(\d+)x(\d+)\.f16$", f.name).groups())
    a = np.fromfile(f, np.float16)
    row = a.size // h
    return np.nan_to_num(a.reshape(h, row)[:, : w * 4].reshape(h, w, 4)[..., :3].astype(np.float32), posinf=50.0)


def blur(a: np.ndarray, r: float) -> np.ndarray:
    """Tres pasadas de caja: casi una gaussiana."""
    n = max(1, int(r))
    for axis in (0, 1):
        for _ in range(3):
            pad = [(0, 0)] * 3
            pad[axis] = (n + 1, n)
            c = np.cumsum(np.pad(a, pad, mode="edge"), axis=axis, dtype=np.float64)
            size = a.shape[axis]
            hi, lo = np.take(c, range(2 * n + 1, 2 * n + 1 + size), axis), np.take(c, range(0, size), axis)
            a = ((hi - lo) / (2 * n + 1)).astype(np.float32)
    return a


def develop(a: np.ndarray, seed: int = 7) -> np.ndarray:
    h, w, _ = a.shape
    a = a * 1.15
    # Halo: la luz de la pantalla se desparrama un poco dentro del lente.
    a = a * 0.93 + 0.045 * blur(a, w / 260) + 0.03 * blur(a, w / 60) + 0.018 * blur(a, w / 16)
    # Curva: recta en los medios, hombro suave arriba.
    k = 0.78
    a = np.where(a > k, k + (1 - k) * (1 - np.exp(-(a - k) / (1 - k))), a)
    v = np.where(a <= 0.0031308, a * 12.92, 1.055 * np.maximum(a, 1e-9) ** (1 / 2.4) - 0.055)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    r = np.hypot((x / w - 0.5) * 1.05, (y / h - 0.5) * 0.9)
    v *= (1 - 0.34 * np.clip((r - 0.28) / 0.42, 0, 1) ** 1.6)[..., None]
    # Los negros descansan en la tinta de la página, así la foto no tiene borde.
    v = INK + v * (1 - INK)
    grain = np.random.default_rng(seed).normal(0, 1, (h, w, 1)).astype(np.float32)
    grain = grain * 0.7 + 0.3 * blur(grain, 1) * 3
    v += grain * (0.0042 + 0.006 * np.sqrt(np.clip(v.mean(2, keepdims=True), 0, 1)) * (1 - v.mean(2, keepdims=True)))
    return (np.clip(v, 0, 1) * 255 + 0.5).astype(np.uint8)


def export(name: str, f: Path, folder: str | None) -> str:
    im = Image.fromarray(develop(load(f)))
    if folder:
        im.save(Path(folder) / f"{name}.png")
    else:
        lang, shot = name.split("-")
        out = RAW.parent.parent / "public" / "img" / f"{shot}-{lang}"
        small = im.resize((1600, round(1600 * im.height / im.width)), Image.LANCZOS)
        im.save(f"{out}-2560.avif", quality=82, speed=4, subsampling="4:4:4")
        small.save(f"{out}-1600.avif", quality=82, speed=4, subsampling="4:4:4")
        small.save(f"{out}.webp", quality=90, method=6)
    return f"{name} {im.size}"


if __name__ == "__main__":
    folder = sys.argv[1] if len(sys.argv) > 1 else None
    if folder:
        Path(folder).mkdir(parents=True, exist_ok=True)
    newest = {f.name.split(".")[0]: f for f in sorted(RAW.glob("??-*.f16"), key=lambda f: f.stat().st_mtime)}
    with ProcessPoolExecutor(3) as pool:
        for line in pool.map(export, newest, newest.values(), [folder] * len(newest)):
            print(line)
