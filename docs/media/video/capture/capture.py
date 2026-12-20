"""Captura la ventana de Rust Sonar (proceso --ui) como secuencia de PNG con PrintWindow.

    python capture.py <pid> <out_dir> <frames> <fps>
"""
import ctypes
import json
import ctypes.wintypes as wt
import sys
import time
from pathlib import Path

from PIL import Image

user32 = ctypes.WinDLL("user32", use_last_error=True)
gdi32 = ctypes.WinDLL("gdi32")
user32.SetProcessDPIAware()

pid, out, frames, fps = int(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]), float(sys.argv[4])
out.mkdir(parents=True, exist_ok=True)

wins = []
EnumProc = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)


def cb(hwnd, _):
    p = wt.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(p))
    if p.value == pid and user32.IsWindowVisible(hwnd):
        r = wt.RECT()
        user32.GetWindowRect(hwnd, ctypes.byref(r))
        wins.append(((r.right - r.left) * (r.bottom - r.top), hwnd, r))
    return True


user32.EnumWindows(EnumProc(cb), 0)
if not wins:
    sys.exit("no hay ventana visible")
_, hwnd, r = max(wins, key=lambda w: w[0])
user32.ShowWindow(hwnd, 3)
user32.SetForegroundWindow(hwnd)
time.sleep(1.5)
cr = wt.RECT()
user32.GetClientRect(hwnd, ctypes.byref(cr))
w, h = cr.right, cr.bottom


class BIH(ctypes.Structure):
    _fields_ = [("biSize", wt.DWORD), ("biWidth", wt.LONG), ("biHeight", wt.LONG), ("biPlanes", wt.WORD),
                ("biBitCount", wt.WORD), ("biCompression", wt.DWORD), ("biSizeImage", wt.DWORD),
                ("biXPelsPerMeter", wt.LONG), ("biYPelsPerMeter", wt.LONG), ("biClrUsed", wt.DWORD),
                ("biClrImportant", wt.DWORD)]


hdc = user32.GetDC(hwnd)
mem = gdi32.CreateCompatibleDC(hdc)
bmp = gdi32.CreateCompatibleBitmap(hdc, w, h)
gdi32.SelectObject(mem, bmp)
bih = BIH(ctypes.sizeof(BIH), w, -h, 1, 32, 0, 0, 0, 0, 0, 0)
buf = ctypes.create_string_buffer(w * h * 4)
t0 = time.perf_counter()
stamps = []
for i in range(frames):
    stamps.append(time.time() * 1000)
    user32.PrintWindow(hwnd, mem, 3)  # PW_CLIENTONLY | PW_RENDERFULLCONTENT
    gdi32.GetDIBits(mem, bmp, 0, h, buf, ctypes.byref(bih), 0)
    Image.frombuffer("RGBA", (w, h), buf, "raw", "BGRA", 0, 1).convert("RGB").save(out / f"{i:04d}.png", compress_level=1)
    nxt = t0 + (i + 1) / fps
    time.sleep(max(0, nxt - time.perf_counter()))
(out / "times.json").write_text(json.dumps(stamps))  # wall clock (ms) of each frame, to sync
print(f"{frames} frames {w}x{h} en {out}")
