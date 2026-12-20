"""Turns a capture_remote.ps1 take into the phone scene's inputs:

    python capture/build_remote.py <take dir>

  · public/clips/remote.mp4  the PC window, resampled to a steady 30 fps from each frame's timestamp
  · public/clips/phone.mp4   the Flutter app rendered from the same recording (flutter test, ~1 min)
  · src/remote-track.json    where recording time 0 falls in remote.mp4, the touches, the events
"""
import bisect
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
VIDEO = HERE.parent
MOBILE = VIDEO.parents[2] / "mobile"
take = Path(sys.argv[1]).resolve()
times = json.loads((take / "times.json").read_text())
rec = json.loads((take / "recording.json").read_text())

with tempfile.TemporaryDirectory() as tmp:
    tmp = Path(tmp)
    pc, phone = tmp / "pc", tmp / "phone"
    pc.mkdir()
    n = int((times[-1] - times[0]) / 1000 * 30)
    for k in range(n):
        at = times[0] + k * 1000 / 30
        i = bisect.bisect_left(times, at)
        if i > 0 and (i >= len(times) or at - times[i - 1] < times[i] - at):
            i -= 1
        shutil.copy(take / f"{min(i, len(times) - 1):04d}.png", pc / f"{k:04d}.png")
    enc = ["ffmpeg", "-v", "error", "-y", "-framerate", "30", "-i"]
    subprocess.run(enc + [str(pc / "%04d.png"), "-c:v", "libx264", "-crf", "14", "-pix_fmt", "yuv420p", str(VIDEO / "public/clips/remote.mp4")], check=True)

    flutter = "flutter.bat" if os.name == "nt" else "flutter"
    subprocess.run([flutter, "test", "tool/video_frames_test.dart", f"--dart-define=REC={take / 'recording.json'}", f"--dart-define=OUT={phone}"], cwd=MOBILE, check=True)
    subprocess.run(enc + [str(phone / "%04d.png"), "-c:v", "libx264", "-crf", "16", "-pix_fmt", "yuv420p", str(VIDEO / "public/clips/phone.mp4")], check=True)
    touches = json.loads((phone / "touches.json").read_text())
    frames = len(list(phone.glob("*.png")))

offset = rec["start"] - times[0]
track = {"offsetMs": offset, "offsetFrames": round(offset / 1000 * 30), "phoneFrames": frames, "events": rec["events"], "phone": touches}
(VIDEO / "src/remote-track.json").write_text(json.dumps(track))
print(f"remote.mp4 ({n} frames), phone.mp4 ({frames} frames), recording starts at PC frame {track['offsetFrames']}")
