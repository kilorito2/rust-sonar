"""Genera assets/rust_sonar.ico con el mismo dibujo que `icon_pixel()` de src/ui/logo_shape.rs
(cuadrado redondeado negro con el logotipo blanco: anillo con tres barras de onda), en los
tamaños que usa Windows.

Uso: python installer/make_icon.py
"""
import math
from pathlib import Path

from PIL import Image

# Medidas en la rejilla de 64 px (las mismas que LOGO_* en src/ui/logo_shape.rs).
LOGO_RING = 28.0
LOGO_HW = 3.0
LOGO_BARS = ((-11.0, 7.0), (0.0, 14.0), (11.0, 10.0))
HALF, RADIUS, SCALE = 31.0, 14.0, 0.72


def clamp(v, lo, hi):
    return max(lo, min(hi, v))


def logo_coverage(dx, dy, aa):
    cov = lambda dist: clamp(0.5 - dist / aa, 0.0, 1.0)
    a = cov(abs(math.hypot(dx, dy) - LOGO_RING) - LOGO_HW)
    for x, h in LOGO_BARS:
        ey = max(abs(dy) - h, 0.0)
        a = max(a, cov(math.hypot(dx - x, ey) - LOGO_HW))
    return a


def icon_pixel(dx, dy, aa):
    qx, qy = abs(dx) - (HALF - RADIUS), abs(dy) - (HALF - RADIUS)
    outside = math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - RADIUS
    shape = clamp(0.5 - outside / aa, 0.0, 1.0)
    border = clamp(0.5 - abs(outside + 1.25) / aa + 0.75, 0.0, 1.0)
    t = (dy + HALF) / (2 * HALF)
    bg = 0x22 * (1 - t) + 0x0C * t
    base = bg + (0x3A - bg) * border
    mark = logo_coverage(dx / SCALE, dy / SCALE, aa / SCALE)
    v = round(base + (0xEE - base) * mark)
    return (v, v, v, round(shape * 255))


def draw(n: int) -> Image.Image:
    img = Image.new("RGBA", (n, n))
    px = img.load()
    k = n / 64.0
    c = (n - 1) / 2.0
    for y in range(n):
        for x in range(n):
            px[x, y] = icon_pixel((x - c) / k, (y - c) / k, 1.0 / k)
    return img


def main():
    out = Path(__file__).resolve().parent.parent / "assets" / "rust_sonar.ico"
    sizes = [16, 24, 32, 48, 64, 128, 256]
    big = draw(256)
    big.save(out, format="ICO", sizes=[(s, s) for s in sizes], append_images=[draw(s) for s in sizes[:-1]])
    print(f"icono: {out}")


if __name__ == "__main__":
    main()
