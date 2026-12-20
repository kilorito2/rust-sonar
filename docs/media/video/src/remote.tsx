import React from 'react';
import {AbsoluteFill, Freeze, OffthreadVideo, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig} from 'remotion';
import {AppWindow, Background, Callout, SceneTitle} from './components';
import {C, FONT} from './theme';
import TRACK from './remote-track.json';

// The phone scene. Both clips come from one take (capture/capture_remote.ps1):
//  · remote.mp4: the PC window, while remote_demo.mjs drove Rust Sonar through the remote listener,
//    with the same REST calls and token as the Android app;
//  · phone.mp4: the Flutter app itself, rendered frame by frame from what the PC sent back
//    (mobile/tool/video_frames_test.dart), with the touches replayed as real gestures.
// Recording time 0 is frame TRACK.offsetFrames of remote.mp4 and frame 0 of phone.mp4.

type Touch = {f: number; x: number; y: number; kind: 'drag' | 'tap'};
const touches = TRACK.phone.touches as Touch[];
const [PW, PH] = TRACK.phone.size as [number, number]; // logical phone px
const PHONE_FRAMES = TRACK.phoneFrames - 1; // last frame of phone.mp4: held after it ends

// Phone placement on screen.
const PHONE_H = 770;
const PHONE_W = (PHONE_H * PW) / PH;
const PHONE_X = 1440;
const PHONE_Y = 282;
const BEZEL = 12;
const k = (PHONE_W - 2 * BEZEL) / PW; // logical phone px -> screen px

const StatusBar: React.FC = () => (
  <div
    style={{
      position: 'absolute',
      top: 0,
      left: 0,
      right: 0,
      height: 32 * k,
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'space-between',
      padding: `0 ${22 * k}px`,
      fontFamily: FONT,
      fontWeight: 600,
      fontSize: 14 * k,
      color: C.text,
    }}
  >
    <span>9:41</span>
    <svg width={52 * k} height={14 * k} viewBox="0 0 52 14">
      {/* wifi */}
      <path d="M2 5.5a10 10 0 0 1 14 0M4.6 8a6.2 6.2 0 0 1 8.8 0M7.2 10.6a2.4 2.4 0 0 1 3.6 0" stroke={C.text} strokeWidth="1.8" fill="none" strokeLinecap="round" />
      {/* battery */}
      <rect x="24" y="2.5" width="22" height="10" rx="3" stroke={C.text2} strokeWidth="1.4" fill="none" />
      <rect x="26" y="4.5" width="15" height="6" rx="1.5" fill={C.text} />
      <rect x="47.5" y="5.5" width="2" height="4" rx="1" fill={C.text2} />
    </svg>
  </div>
);

/** Finger: a soft dot that follows drags, and a ring that expands on taps. */
const Finger: React.FC<{f: number}> = ({f}) => {
  const drag = touches.find((t) => t.kind === 'drag' && t.f === f);
  const taps = touches.filter((t) => t.kind === 'tap' && f >= t.f - 4 && f < t.f + 16);
  return (
    <>
      {drag && (
        <div
          style={{
            position: 'absolute',
            left: drag.x * k - 26,
            top: drag.y * k - 26,
            width: 52,
            height: 52,
            borderRadius: 52,
            background: '#ffffff40',
            border: '2px solid #ffffffb0',
            boxShadow: '0 0 24px #ffffff55',
          }}
        />
      )}
      {taps.map((t) => {
        const p = (f - (t.f - 4)) / 20;
        const press = f < t.f ? (f - (t.f - 4)) / 4 : 1;
        return (
          <React.Fragment key={t.f}>
            <div
              style={{
                position: 'absolute',
                left: t.x * k - 26,
                top: t.y * k - 26,
                width: 52,
                height: 52,
                borderRadius: 52,
                background: '#ffffff40',
                border: '2px solid #ffffffb0',
                opacity: interpolate(p, [0, 0.2, 0.7, 1], [0, 1, 1, 0]),
                transform: `scale(${1.25 - 0.25 * press})`,
              }}
            />
            {f >= t.f && (
              <div
                style={{
                  position: 'absolute',
                  left: t.x * k - 40,
                  top: t.y * k - 40,
                  width: 80,
                  height: 80,
                  borderRadius: 80,
                  border: `3px solid ${C.accent}`,
                  opacity: interpolate(f - t.f, [0, 14], [0.9, 0], {extrapolateRight: 'clamp'}),
                  transform: `scale(${interpolate(f - t.f, [0, 14], [0.5, 1.6], {extrapolateRight: 'clamp'})})`,
                }}
              />
            )}
          </React.Fragment>
        );
      })}
    </>
  );
};

const Phone: React.FC<{enter: number}> = ({enter}) => {
  const frame = useCurrentFrame();
  const f = Math.min(frame, PHONE_FRAMES);
  const float = Math.sin(frame / 40) * 6;
  return (
    <div style={{position: 'absolute', left: PHONE_X, top: PHONE_Y, width: PHONE_W, height: PHONE_H, perspective: 1800}}>
      <div
        style={{
          width: '100%',
          height: '100%',
          transform: `translateY(${(1 - enter) * 260 + float}px) rotateY(${-16 + 10 * enter}deg) rotateX(${(1 - enter) * 10}deg)`,
          opacity: interpolate(enter, [0, 0.3], [0, 1], {extrapolateRight: 'clamp'}),
          transformStyle: 'preserve-3d',
        }}
      >
        {/* side buttons */}
        <div style={{position: 'absolute', right: -4, top: 150, width: 5, height: 70, borderRadius: 3, background: '#2b303a'}} />
        <div style={{position: 'absolute', right: -4, top: 240, width: 5, height: 110, borderRadius: 3, background: '#2b303a'}} />
        <div
          style={{
            position: 'absolute',
            inset: 0,
            borderRadius: 54,
            background: 'linear-gradient(150deg, #3a404c, #14171d 40%, #0c0e12 70%, #2a2f38)',
            boxShadow: `0 60px 120px -30px #000e, 0 0 100px -30px ${C.accent}99`,
          }}
        />
        <div style={{position: 'absolute', inset: BEZEL, borderRadius: 44, overflow: 'hidden', background: '#0e1116'}}>
          <Freeze frame={f} active={frame >= PHONE_FRAMES}>
            <OffthreadVideo src={staticFile('clips/phone.mp4')} muted style={{width: '100%', height: '100%', display: 'block'}} />
          </Freeze>
          <StatusBar />
          {/* punch-hole camera */}
          <div style={{position: 'absolute', top: 10 * k, left: '50%', width: 14 * k, height: 14 * k, marginLeft: -7 * k, borderRadius: 20, background: '#000'}} />
          <Finger f={f} />
          {/* glass */}
          <AbsoluteFill style={{background: 'linear-gradient(115deg, #ffffff12 0%, transparent 30%, transparent 70%, #ffffff08 100%)'}} />
        </div>
      </div>
    </div>
  );
};

/** Little packets flying from the phone to the PC while a command goes out. */
const Packets: React.FC = () => {
  const frame = useCurrentFrame();
  const sends: number[] = [];
  for (const e of TRACK.events) {
    const f0 = Math.round((e.t / 1000) * 30);
    if (e.type === 'drag') {
      const n = Math.round(((e as {ms: number}).ms / 1000) * 30);
      for (let i = 0; i <= n; i += 3) sends.push(f0 + i);
    } else if ((e as {what?: string}).what !== 'tab') {
      sends.push(f0, f0 + 3, f0 + 6);
    }
  }
  const from = {x: PHONE_X + 6, y: 560};
  const to = {x: 1282, y: 600};
  const ctrl = {x: (from.x + to.x) / 2, y: 470};
  const LIFE = 16;
  return (
    <svg style={{position: 'absolute', inset: 0}} width={1920} height={1080}>
      <path
        d={`M${from.x} ${from.y} Q${ctrl.x} ${ctrl.y} ${to.x} ${to.y}`}
        stroke={C.accent}
        strokeOpacity={0.18}
        strokeWidth={2}
        strokeDasharray="4 8"
        fill="none"
      />
      {sends
        .filter((s) => frame >= s && frame < s + LIFE)
        .map((s) => {
          const u = (frame - s) / LIFE;
          const x = (1 - u) ** 2 * from.x + 2 * (1 - u) * u * ctrl.x + u * u * to.x;
          const y = (1 - u) ** 2 * from.y + 2 * (1 - u) * u * ctrl.y + u * u * to.y;
          return <circle key={s} cx={x} cy={y} r={6} fill={C.accent} opacity={Math.sin(Math.PI * u)} style={{filter: `drop-shadow(0 0 8px ${C.accent})`}} />;
        })}
    </svg>
  );
};

export const Remote: React.FC = () => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();
  const enter = spring({frame: frame - 6, fps, config: {damping: 20, stiffness: 80, mass: 1}});
  return (
    <AbsoluteFill>
      <Background tint={C.chat} />
      <SceneTitle kicker="Phone remote" title="Your phone is the remote." color={C.chat} colors={{phone: C.chat}} />
      <AppWindow
        clip="remote"
        accent={C.chat}
        width={1200}
        left={90}
        top={330}
        startFrom={TRACK.offsetFrames}
        shots={[
          {f: 0, x: 760, y: 360, s: 1.12},
          {f: 30, x: 700, y: 330, s: 1.5},
          {f: 200, x: 720, y: 330, s: 1.5},
          {f: 240, x: 1020, y: 330, s: 1.5},
        ]}
      >
        <Callout text="Pair once with a QR code" x={330} y={8} delay={40} out={170} color={C.chat} icon="▣" />
        <Callout text="Same Wi-Fi · nothing goes to the cloud" x={600} y={650} delay={180} color={C.accent} icon="⌁" />
      </AppWindow>
      <Packets />
      <Phone enter={enter} />
    </AbsoluteFill>
  );
};
