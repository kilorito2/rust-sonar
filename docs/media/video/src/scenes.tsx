import React from 'react';
import {AbsoluteFill, interpolate, spring, useCurrentFrame, useVideoConfig} from 'remotion';
import {AppWindow, Background, Callout, KineticText, Kicker, Logo, SceneTitle, ease, easeInOut, useSpring} from './components';
import {C, FONT} from './theme';
import TRACK from './fader-track.json';

// ------------------------------------------------------------------------------------------------
// Spectrum: a row of bars that dance like an analyser (deterministic, so every render matches).
// ------------------------------------------------------------------------------------------------

const Spectrum: React.FC<{bars?: number; width?: number; height?: number; delay?: number; colors?: string[]}> = ({
  bars = 64,
  width = 1100,
  height = 120,
  delay = 0,
  colors = [C.game, C.chat, C.media, C.aux],
}) => {
  const frame = useCurrentFrame();
  const show = interpolate(frame - delay, [0, 24], [0, 1], {extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: ease});
  const beat = Math.exp(-((frame % 15) / 5)); // 120 BPM pulse
  const gap = 6;
  const bw = (width - gap * (bars - 1)) / bars;
  return (
    <div style={{display: 'flex', alignItems: 'flex-end', gap, width, height}}>
      {Array.from({length: bars}, (_, i) => {
        const x = i / (bars - 1);
        const shape = Math.exp(-((x - 0.35) ** 2) / 0.09) * 0.8 + 0.25;
        const wob = 0.5 + 0.5 * Math.sin(frame / 4.3 + i * 0.9) * Math.sin(frame / 7.1 + i * 0.37);
        const h = height * Math.min(1, shape * (0.35 + 0.45 * wob + 0.25 * beat)) * show;
        const color = colors[Math.min(colors.length - 1, Math.floor(x * colors.length))];
        return <div key={i} style={{width: bw, height: Math.max(3, h), borderRadius: bw, background: color, opacity: 0.35 + 0.5 * (h / height), boxShadow: `0 0 12px ${color}55`}} />;
      })}
    </div>
  );
};

// ------------------------------------------------------------------------------------------------
// 1. Intro: logo draws in, name, tagline, and the four channel colours as a live spectrum.
// ------------------------------------------------------------------------------------------------

export const Intro: React.FC = () => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();
  const logo = spring({frame, fps, config: {damping: 12, stiffness: 90, mass: 0.8}});
  const ring = interpolate(frame, [0, 30], [0, 1], {extrapolateRight: 'clamp', easing: ease});
  const glow = interpolate(frame, [10, 50], [0, 1], {extrapolateRight: 'clamp'});
  const outScale = interpolate(frame, [95, 130], [1, 1.06], {extrapolateLeft: 'clamp', extrapolateRight: 'clamp'});
  const sweep = interpolate(frame, [34, 70], [-30, 130], {extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: easeInOut});
  return (
    <AbsoluteFill>
      <Background />
      <AbsoluteFill style={{alignItems: 'center', justifyContent: 'center', transform: `scale(${outScale})`}}>
        <div
          style={{
            position: 'absolute',
            width: 900,
            height: 900,
            borderRadius: 900,
            background: `radial-gradient(circle, ${C.accent}33 0%, transparent 60%)`,
            opacity: glow,
            transform: `scale(${0.6 + 0.4 * glow})`,
          }}
        />
        {/* expanding rings, like a sonar ping */}
        {[0, 1, 2].map((i) => {
          const p = ((frame - 8 - i * 18) % 54) / 54;
          if (frame < 8 + i * 18) return null;
          return (
            <div
              key={i}
              style={{
                position: 'absolute',
                top: 540 - 250 - 110,
                width: 220,
                height: 220,
                borderRadius: 220,
                border: `2px solid ${C.accent}`,
                opacity: (1 - p) * 0.5,
                transform: `scale(${1 + p * 2.6})`,
              }}
            />
          );
        })}
        <div style={{display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 36}}>
          <div style={{transform: `scale(${logo}) rotate(${(1 - ring) * -90}deg)`, filter: `drop-shadow(0 0 40px ${C.accent}88)`}}>
            <Logo size={220} />
          </div>
          <div style={{position: 'relative'}}>
            <KineticText text="Rust Sonar" size={132} delay={14} stagger={6} />
            {/* light sweep over the name */}
            <div
              style={{
                position: 'absolute',
                inset: '-10px -40px',
                background: `linear-gradient(105deg, transparent ${sweep - 12}%, #ffffff55 ${sweep}%, transparent ${sweep + 12}%)`,
                mixBlendMode: 'overlay',
                pointerEvents: 'none',
              }}
            />
          </div>
          <div style={{marginTop: -8}}>
            <KineticText text="The per-channel audio mixer for Windows." size={40} weight={400} color={C.text2} delay={30} stagger={2} />
          </div>
          <div style={{marginTop: 30}}>
            <Spectrum delay={40} width={980} height={90} bars={56} />
          </div>
        </div>
      </AbsoluteFill>
    </AbsoluteFill>
  );
};

// ------------------------------------------------------------------------------------------------
// 2. Hook: three channels, each in its colour with its own level bar, then the promise.
// ------------------------------------------------------------------------------------------------

export const Hook: React.FC = () => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();
  const words = [
    {t: 'Your game.', c: C.game, level: 0.85},
    {t: 'Your chat.', c: C.chat, level: 0.55},
    {t: 'Your music.', c: C.media, level: 0.7},
  ];
  const second = interpolate(frame, [70, 82], [0, 1], {extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: ease});
  return (
    <AbsoluteFill>
      <Background tint={C.chat} />
      <AbsoluteFill style={{alignItems: 'center', justifyContent: 'center'}}>
        <div style={{display: 'flex', gap: 46, transform: `translateY(${-second * 70}px) scale(${1 - second * 0.12})`}}>
          {words.map((w, i) => {
            const d = 14 + i * 14;
            const bar = spring({frame: frame - d - 8, fps, config: {damping: 16, stiffness: 120}});
            const live = 0.82 + 0.18 * Math.sin(frame / 5 + i * 2);
            return (
              <div key={i} style={{display: 'flex', flexDirection: 'column', gap: 18}}>
                <KineticText text={w.t} size={104} delay={d} color={w.c} stagger={3} />
                <div style={{height: 10, borderRadius: 5, background: `${w.c}22`, overflow: 'hidden'}}>
                  <div style={{height: 10, borderRadius: 5, width: `${bar * w.level * live * 100}%`, background: w.c, boxShadow: `0 0 18px ${w.c}`}} />
                </div>
              </div>
            );
          })}
        </div>
        <div style={{position: 'absolute', top: 610, opacity: second, transform: `translateY(${(1 - second) * 30}px)`}}>
          <KineticText text="Each one on its own fader." size={64} weight={500} color={C.text} delay={72} stagger={3} />
        </div>
      </AbsoluteFill>
    </AbsoluteFill>
  );
};

// ------------------------------------------------------------------------------------------------
// 3. Mixer overview.
// ------------------------------------------------------------------------------------------------

export const Mixer: React.FC = () => (
  <AbsoluteFill>
    <Background />
    <SceneTitle kicker="Mixer" title="Four channels. Live meters. Zero lag." colors={{Four: C.accent}} />
    <AppWindow
      clip="mix"
      enterDelay={4}
      shots={[
        {f: 0, x: 683, y: 384, s: 1},
        {f: 60, x: 683, y: 384, s: 1},
        {f: 120, x: 790, y: 330, s: 1.45},
        {f: 175, x: 700, y: 560, s: 1.5},
      ]}
    >
      <Callout text="Game · Chat · Media · Aux" x={700} y={8} delay={70} out={150} color={C.accent} icon="◆" />
      <Callout text="Each app goes to its channel" x={520} y={690} delay={140} color={C.game} icon="⇄" />
    </AppWindow>
  </AbsoluteFill>
);

// ------------------------------------------------------------------------------------------------
// 4. Real per-channel volume (the 0.3.2 fix): the fader moves and the meter follows.
// ------------------------------------------------------------------------------------------------

export const Fader: React.FC = () => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();
  // Read from the capture itself (fader-track.json: % per captured frame at 15 fps), smoothed.
  const at = (i: number) => TRACK[Math.max(0, Math.min(TRACK.length - 1, i))];
  const c = frame / 2;
  let sum = 0;
  for (let k = -4; k <= 4; k++) sum += at(Math.floor(c + k)) * (1 - (c + k - Math.floor(c + k))) + at(Math.floor(c + k) + 1) * (c + k - Math.floor(c + k));
  const pct = Math.round(sum / 9);
  const panel = spring({frame: frame - 30, fps, config: {damping: 20}});
  return (
    <AbsoluteFill>
      <Background tint={C.game} />
      <SceneTitle kicker="Volume" title="Turn one channel down. Only that one." color={C.game} colors={{one: C.game}} />
      <AppWindow
        clip="fader"
        accent={C.game}
        width={1060}
        left={150}
        top={330}
        shots={[
          {f: 0, x: 683, y: 384, s: 1},
          {f: 45, x: 505, y: 350, s: 1.75},
          {f: 230, x: 505, y: 350, s: 1.75},
        ]}
      />
      <div
        style={{
          position: 'absolute',
          left: 1290,
          top: 360,
          width: 500,
          fontFamily: FONT,
          fontVariantNumeric: 'tabular-nums',
          opacity: panel,
          transform: `translateX(${(1 - panel) * 60}px)`,
        }}
      >
        <div style={{fontSize: 28, fontWeight: 600, letterSpacing: 3, color: C.game}}>GAME CHANNEL</div>
        <div style={{fontSize: 210, fontWeight: 600, color: C.text, lineHeight: 1, marginTop: 8, textShadow: `0 0 60px ${C.game}55`}}>
          {pct}
          <span style={{fontSize: 80, color: C.text3}}>%</span>
        </div>
        <div style={{height: 14, borderRadius: 7, background: C.surface2, marginTop: 24, width: 440}}>
          <div style={{height: 14, borderRadius: 7, width: 440 * (pct / 100), background: C.game, boxShadow: `0 0 20px ${C.game}`}} />
        </div>
        <div style={{fontSize: 30, color: C.text2, marginTop: 34, lineHeight: 1.4, opacity: interpolate(frame, [80, 100], [0, 1], {extrapolateLeft: 'clamp', extrapolateRight: 'clamp'})}}>
          The meter follows the fader.
          <br />
          Chat and music stay where they were.
        </div>
      </div>
    </AbsoluteFill>
  );
};

// ------------------------------------------------------------------------------------------------
// 5. Equaliser.
// ------------------------------------------------------------------------------------------------

export const Equalizer: React.FC = () => (
  <AbsoluteFill>
    <Background tint={C.game} />
    <SceneTitle kicker="Equalizer" title="Shape every channel." color={C.game} colors={{every: C.game}} />
    <AppWindow
      clip="juego"
      accent={C.game}
      shots={[
        {f: 0, x: 790, y: 330, s: 1.15},
        {f: 70, x: 790, y: 500, s: 1.45},
        {f: 170, x: 760, y: 560, s: 1.6},
      ]}
    >
      <Callout text="10-band parametric EQ" x={420} y={130} delay={40} color={C.game} icon="∿" />
      <Callout text="Import Sonar presets" x={1040} y={690} delay={95} color={C.accent} icon="↓" />
    </AppWindow>
  </AbsoluteFill>
);

// ------------------------------------------------------------------------------------------------
// 6. Microphone.
// ------------------------------------------------------------------------------------------------

export const Microphone: React.FC = () => (
  <AbsoluteFill>
    <Background tint={C.mic} />
    <SceneTitle kicker="Microphone" title="AI noise removal. Fully local." color={C.mic} colors={{AI: C.mic}} />
    <AppWindow
      clip="micro"
      accent={C.mic}
      shots={[
        {f: 0, x: 683, y: 384, s: 1},
        {f: 50, x: 1070, y: 270, s: 1.7},
        {f: 110, x: 1070, y: 270, s: 1.7},
        {f: 165, x: 500, y: 330, s: 1.7},
      ]}
    >
      <Callout text="RNNoise neural network" x={250} y={600} delay={55} out={115} color={C.mic} icon="✦" />
      <Callout text="Discord hears the clean voice" x={1000} y={680} delay={125} color={C.mic} icon="🎙" />
    </AppWindow>
  </AbsoluteFill>
);

// ------------------------------------------------------------------------------------------------
// 7. Setup.
// ------------------------------------------------------------------------------------------------

export const Setup: React.FC = () => (
  <AbsoluteFill>
    <Background />
    <SceneTitle kicker="Setup" title="One click and it's ready." colors={{One: C.accent, click: C.accent}} />
    <AppWindow
      clip="ajustes"
      shots={[
        {f: 0, x: 780, y: 340, s: 1.1},
        {f: 60, x: 560, y: 380, s: 1.6},
        {f: 140, x: 450, y: 420, s: 2.1},
      ]}
    >
      <Callout text="Virtual devices set up for you" x={980} y={8} delay={30} color={C.accent} icon="⚡" />
      <Callout text="Streamer mode · Hotkeys · Overlay" x={700} y={690} delay={90} color={C.aux} icon="+" />
    </AppWindow>
  </AbsoluteFill>
);

// ------------------------------------------------------------------------------------------------
// 8. Benchmark: animated bars, counters and multipliers.
// ------------------------------------------------------------------------------------------------

// Same numbers as the README table (same PC, same signal, 45 s per scenario).
const BENCH = [
  {label: 'Window open', rs: 98, sonar: 881, unit: 'MB'},
  {label: 'In the tray', rs: 4.8, sonar: 275, unit: 'MB'},
  {label: 'Tray, playing audio', rs: 5.2, sonar: 273, unit: 'MB'},
  {label: 'Disk space', rs: 24, sonar: 1338, unit: 'MB'},
];

const Bar: React.FC<{value: number; max: number; color: string; delay: number; width: number; label: string}> = ({
  value,
  max,
  color,
  delay,
  width,
  label,
}) => {
  const frame = useCurrentFrame();
  const k = interpolate(frame - delay, [0, 40], [0, 1], {extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: ease});
  const w = Math.max(14, (value / max) * width * k);
  const shown = value * k;
  return (
    <div style={{display: 'flex', alignItems: 'center', gap: 20, height: 40}}>
      <div style={{width: 170, fontSize: 22, color: C.text3, fontWeight: 500, textAlign: 'right'}}>{label}</div>
      <div style={{width, height: 26, borderRadius: 13, background: C.surface2, position: 'relative'}}>
        <div
          style={{
            width: w,
            height: 26,
            borderRadius: 13,
            background: `linear-gradient(90deg, ${color}cc, ${color})`,
            boxShadow: `0 0 24px -4px ${color}`,
          }}
        />
      </div>
      <div style={{width: 170, fontSize: 30, fontWeight: 600, color, fontVariantNumeric: 'tabular-nums'}}>
        {shown >= 100 ? Math.round(shown).toLocaleString('en-US') : shown.toFixed(1)} MB
      </div>
    </div>
  );
};

export const Benchmark: React.FC = () => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();
  return (
    <AbsoluteFill>
      <Background />
      <div style={{position: 'absolute', top: 64, left: 0, right: 0, display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 22}}>
        <Kicker text="Benchmark · same PC" />
        <KineticText text="Up to 57× less memory than Sonar." size={64} delay={6} colors={{'57×': C.accent}} />
      </div>
      <div
        style={{
          position: 'absolute',
          top: 300,
          left: 150,
          right: 150,
          display: 'grid',
          gridTemplateColumns: '1fr',
          gap: 34,
          fontFamily: FONT,
        }}
      >
        {BENCH.map((b, i) => {
          const d = 24 + i * 18;
          const s = spring({frame: frame - d, fps, config: {damping: 20}});
          const ratio = Math.round(b.sonar / b.rs);
          const badge = spring({frame: frame - d - 45, fps, config: {damping: 10, stiffness: 180}});
          return (
            <div
              key={b.label}
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 30,
                padding: '22px 34px',
                borderRadius: 24,
                background: `${C.surface}e6`,
                border: `1.5px solid ${C.border}`,
                opacity: s,
                transform: `translateX(${(1 - s) * -80}px)`,
              }}
            >
              <div style={{width: 300, fontSize: 32, fontWeight: 600, color: C.text}}>{b.label}</div>
              <div style={{display: 'flex', flexDirection: 'column', gap: 10}}>
                <Bar value={b.rs} max={1338} color={C.accent} delay={d + 8} width={760} label="Rust Sonar" />
                <Bar value={b.sonar} max={1338} color={C.other} delay={d + 8} width={760} label="Sonar" />
              </div>
              <div
                style={{
                  marginLeft: 'auto',
                  fontSize: 52,
                  fontWeight: 600,
                  color: C.accent,
                  transform: `scale(${badge})`,
                  textShadow: `0 0 30px ${C.accent}77`,
                }}
              >
                {ratio}×
              </div>
            </div>
          );
        })}
      </div>
      <div
        style={{
          position: 'absolute',
          bottom: 34,
          width: '100%',
          textAlign: 'center',
          fontFamily: FONT,
          fontSize: 20,
          color: C.text3,
          opacity: interpolate(frame, [100, 130], [0, 1], {extrapolateLeft: 'clamp', extrapolateRight: 'clamp'}),
        }}
      >
        Private memory · Ryzen 5 4600G, Windows 11 · same channels and the same test signal on both
      </div>
    </AbsoluteFill>
  );
};

// ------------------------------------------------------------------------------------------------
// 9. Outro.
// ------------------------------------------------------------------------------------------------

export const Outro: React.FC = () => {
  const frame = useCurrentFrame();
  const s = useSpring(0, {damping: 14, stiffness: 100});
  const line = useSpring(30, {damping: 200});
  const chips = useSpring(44, {damping: 200});
  // the soundtrack's final hit lands on local frame 10
  const hit = frame >= 10 ? Math.exp(-(frame - 10) / 8) : 0;
  return (
    <AbsoluteFill>
      <Background />
      <AbsoluteFill style={{alignItems: 'center', justifyContent: 'center', flexDirection: 'column', gap: 34, fontFamily: FONT}}>
        {frame >= 10 && (
          <div
            style={{
              position: 'absolute',
              top: 540 - 250 - 85,
              width: 170,
              height: 170,
              borderRadius: 170,
              border: `3px solid ${C.accent}`,
              opacity: interpolate(frame - 10, [0, 30], [0.8, 0], {extrapolateRight: 'clamp'}),
              transform: `scale(${interpolate(frame - 10, [0, 30], [1, 3.2], {extrapolateRight: 'clamp'})})`,
            }}
          />
        )}
        <div style={{transform: `scale(${s * (1 + 0.08 * hit)})`, filter: `drop-shadow(0 0 ${40 + 40 * hit}px ${C.accent}88)`}}>
          <Logo size={170} />
        </div>
        <KineticText text="Rust Sonar" size={110} delay={8} stagger={5} />
        <div style={{display: 'flex', gap: 18, marginTop: 4}}>
          {['Free', 'Open source', 'MIT'].map((t, i) => (
            <Kicker key={t} text={t} delay={26 + i * 6} color={[C.accent, C.chat, C.aux][i]} />
          ))}
        </div>
        <div
          style={{
            marginTop: 26,
            fontSize: 40,
            fontWeight: 500,
            color: C.text,
            opacity: line,
            transform: `translateY(${(1 - line) * 20}px)`,
            padding: '18px 36px',
            borderRadius: 18,
            background: C.surface,
            border: `1.5px solid ${C.border}`,
            boxShadow: `0 0 60px -20px ${C.accent}88`,
          }}
        >
          github.com/<span style={{color: C.accent}}>kilorito2/rust-sonar</span>
        </div>
        <div style={{fontSize: 24, color: C.text2, opacity: chips, transform: `translateY(${(1 - chips) * 14}px)`, letterSpacing: 0.5}}>
          Windows 10 &amp; 11 · Android remote app · ~6 MB in the tray
        </div>
      </AbsoluteFill>
    </AbsoluteFill>
  );
};
