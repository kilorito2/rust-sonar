# Promo video

The README video (`assets/readme/demo.gif` and `demo.mp4`) is built with [Remotion](https://www.remotion.dev/):
React components render every frame, so it can be regenerated after each UI change. Everything on
screen is the real app: captures of the Windows window and, for the phone, the Flutter app itself.

## 1. Capture the app

With Rust Sonar running, its virtual devices set up and an output that works (the meters only move
while the engine is mixing):

```powershell
powershell -ExecutionPolicy Bypass -File docs\media\video\capture\capture_all.ps1
```

It plays demo signals into the Game, Chat and Media cables (as an app called `Game`), opens the window
(`--ui`, English, one tab at a time), captures each tab with `PrintWindow` at 15 fps, and records the
Game fader going 100 → 25 → 100 % through the local API. Frames land in `capture/cap/`.
Then encode the frames into `public/clips/` (`mix`, `fader`, `juego`, `micro`, `ajustes`):

```bash
ffmpeg -framerate 15 -i cap/mix/%04d.png -c:v libx264 -crf 14 -pix_fmt yuv420p -vf fps=30 public/clips/mix.mp4
```

`src/fader-track.json` is the fader position read from each captured frame, so the big counter matches it.

### Phone remote scene

Turn on *Settings → Remote control*, close the Rust Sonar window, then:

```powershell
powershell -ExecutionPolicy Bypass -File docs\media\video\capture\capture_remote.ps1
python docs\media\video\capture\build_remote.py docs\media\video\capture\cap\remote
```

`capture_remote.ps1` opens the window and captures it while `remote_demo.mjs` plays the phone: it
drives Rust Sonar through the remote listener (port 7879) with the same REST calls and token as the
Android app (Chat fader down and up, Media mute, mic mute) and records the WebSocket stream the phone
receives. `build_remote.py` resamples the window capture to 30 fps from its timestamps, renders the
real Flutter app frame by frame from that recording (`mobile/tool/video_frames_test.dart`, touches
replayed as gestures) and writes `src/remote-track.json` to keep both in sync.
If the Media channel has a large boost, lower its demo signal with `SIGNAL_MEDIA_GAIN` (the script uses 0.05).

## 2. Soundtrack

```bash
python audio/music.py              # public/audio/soundtrack.wav
```

Synthesised from scratch with numpy (pad, bass, drums, arpeggio, risers, whooshes, UI blips), so
there are no samples or licences. 120 BPM: one beat is 15 frames, and the scene lengths in
`src/timeline.json` put the middle of every transition on a beat. Run it again after changing the
timeline or recapturing the phone scene (the tap blips come from `src/remote-track.json`).

## 3. Render

```bash
npm install
npm run studio                     # preview and tweak
npm run render                     # out/rust-sonar.mp4, 1920×1080, 58 s, with the soundtrack
# README copy (assets/readme/demo.mp4, ~12 MB) and source of the GIF: no grain, so it compresses well
npx remotion render src/index.ts Promo out/lite.mp4 --props='{"lite":true}' --crf 23 --audio-bitrate 128k
```

README GIF (13 s highlight: mixer + fader):

```bash
ffmpeg -ss 7.3 -t 12.8 -i out/lite.mp4 -vf "fps=10,scale=800:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" ../../../assets/readme/demo.gif
```

Benchmark numbers in `src/scenes.tsx` are the ones in the README table. The other product is named
"Sonar" on screen; no brand assets are used.
