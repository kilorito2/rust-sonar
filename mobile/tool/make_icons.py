"""Genera el ícono de la app Android con el mismo dibujo que el de escritorio (anillo turquesa con
tres barras, `installer/make_icon.py` / `app_icon()` de main.rs).

- Ícono adaptativo (Android 8+): fondo #0d0f13 + dibujo en la zona segura, y versión monocroma
  para los íconos temáticos de Android 13+.
- PNG clásicos (Android 7): el dibujo sobre un cuadrado redondeado oscuro.

Uso (desde la raíz del repo): python mobile/tool/make_icons.py
"""
import importlib.util
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
RES = ROOT / "mobile" / "android" / "app" / "src" / "main" / "res"
BG = (0x0D, 0x0F, 0x13, 255)

# El dibujo del escritorio, sin copiarlo.
spec = importlib.util.spec_from_file_location("make_icon", ROOT / "installer" / "make_icon.py")
make_icon = importlib.util.module_from_spec(spec)
spec.loader.exec_module(make_icon)

DENSITIES = {"mdpi": 1.0, "hdpi": 1.5, "xhdpi": 2.0, "xxhdpi": 3.0, "xxxhdpi": 4.0}


def drawing(size: int) -> Image.Image:
    """El dibujo a `size` px, dibujado al doble y reducido (bordes más suaves)."""
    return make_icon.draw(size * 2).resize((size, size), Image.LANCZOS)


def adaptive_foreground(canvas: int) -> Image.Image:
    # Lienzo de 108 dp; se ve un círculo de ~72 dp y la zona segura es de 66 dp: el anillo va en 64 dp.
    img = Image.new("RGBA", (canvas, canvas), (0, 0, 0, 0))
    art = round(canvas * 64 / 108)
    img.alpha_composite(drawing(art), ((canvas - art) // 2, (canvas - art) // 2))
    return img


def legacy(size: int) -> Image.Image:
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    ImageDraw.Draw(img).rounded_rectangle([0, 0, size - 1, size - 1], radius=round(size * 0.22), fill=BG)
    art = round(size * 0.80)
    img.alpha_composite(drawing(art), ((size - art) // 2, (size - art) // 2))
    return img


def main():
    for name, k in DENSITIES.items():
        folder = RES / f"mipmap-{name}"
        folder.mkdir(parents=True, exist_ok=True)
        legacy(round(48 * k)).save(folder / "ic_launcher.png")
        adaptive_foreground(round(108 * k)).save(folder / "ic_launcher_foreground.png")

    anydpi = RES / "mipmap-anydpi-v26"
    anydpi.mkdir(exist_ok=True)
    (anydpi / "ic_launcher.xml").write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        "<!-- Generado por mobile/tool/make_icons.py: el mismo ícono que Rust Sonar en Windows. -->\n"
        '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
        '    <background android:drawable="@color/ic_launcher_background" />\n'
        '    <foreground android:drawable="@mipmap/ic_launcher_foreground" />\n'
        '    <monochrome android:drawable="@mipmap/ic_launcher_foreground" />\n'
        "</adaptive-icon>\n",
        encoding="utf-8",
    )
    (RES / "values" / "ic_launcher_background.xml").write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        "<resources>\n"
        '    <color name="ic_launcher_background">#0D0F13</color>\n'
        "</resources>\n",
        encoding="utf-8",
    )
    print("íconos generados en", RES)


if __name__ == "__main__":
    main()
