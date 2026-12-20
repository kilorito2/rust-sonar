import React, {useEffect, useState} from 'react';
import {
  AbsoluteFill,
  Easing,
  OffthreadVideo,
  continueRender,
  delayRender,
  getInputProps,
  interpolate,
  spring,
  staticFile,
  useCurrentFrame,
  useVideoConfig,
} from 'remotion';
import {C, CAP_H, CAP_W, FONT} from './theme';

// ------------------------------------------------------------------------------------------------
// Fonts: the app's own Inter files, loaded before the first frame renders.
// ------------------------------------------------------------------------------------------------

export const Fonts: React.FC = () => {
  const [handle] = useState(() => delayRender('fonts'));
  useEffect(() => {
    const faces = [400, 500, 600].map(
      (w) => new FontFace('Inter', `url(${staticFile(`fonts/latin-${w}-normal.ttf`)})`, {weight: String(w)}),
    );
    Promise.all(faces.map((f) => f.load()))
      .then((loaded) => {
        loaded.forEach((f) => document.fonts.add(f));
        continueRender(handle);
      })
      .catch(() => continueRender(handle));
  }, [handle]);
  return null;
};

// ------------------------------------------------------------------------------------------------
// Helpers
// ------------------------------------------------------------------------------------------------

export const ease = Easing.bezier(0.22, 1, 0.36, 1); // easeOutQuint-ish
export const easeInOut = Easing.bezier(0.65, 0, 0.35, 1);

export function useSpring(delay = 0, config: {damping?: number; stiffness?: number; mass?: number} = {damping: 200}, durationInFrames?: number) {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();
  return spring({frame: frame - delay, fps, config, durationInFrames});
}

/** `--props='{"lite":true}'`: no animated grain, so the README GIF compresses well. */
const LITE = Boolean((getInputProps() as {lite?: boolean}).lite);

// ------------------------------------------------------------------------------------------------
// Background: deep gradient, two slow drifting glows, faint grid and grain.
// ------------------------------------------------------------------------------------------------

export const Background: React.FC<{tint?: string}> = ({tint = C.accent}) => {
  const frame = useCurrentFrame();
  const x1 = 20 + 8 * Math.sin(frame / 90);
  const y1 = 30 + 6 * Math.cos(frame / 110);
  const x2 = 80 + 7 * Math.cos(frame / 100);
  const y2 = 75 + 6 * Math.sin(frame / 80);
  return (
    <AbsoluteFill style={{background: `linear-gradient(135deg, ${C.bg2} 0%, ${C.bg} 70%)`}}>
      <AbsoluteFill
        style={{
          background: `radial-gradient(circle at ${x1}% ${y1}%, ${tint}2e 0%, transparent 42%),
                       radial-gradient(circle at ${x2}% ${y2}%, #6366f124 0%, transparent 45%)`,
        }}
      />
      <AbsoluteFill
        style={{
          backgroundImage: `linear-gradient(${C.border}55 1px, transparent 1px), linear-gradient(90deg, ${C.border}55 1px, transparent 1px)`,
          backgroundSize: '64px 64px',
          backgroundPosition: `${(frame * 0.3) % 64}px ${(frame * 0.3) % 64}px`,
          maskImage: 'radial-gradient(ellipse at center, black 20%, transparent 75%)',
          opacity: 0.5,
        }}
      />
      {!LITE && <AbsoluteFill style={{opacity: 0.05, mixBlendMode: 'overlay'}}>
        <svg width="100%" height="100%">
          <filter id="grain">
            <feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="2" seed={frame % 8} />
          </filter>
          <rect width="100%" height="100%" filter="url(#grain)" />
        </svg>
      </AbsoluteFill>}
    </AbsoluteFill>
  );
};

// ------------------------------------------------------------------------------------------------
// Logo: ring + three bars, the bars bounce like meters.
// ------------------------------------------------------------------------------------------------

export const Logo: React.FC<{size?: number; animate?: boolean}> = ({size = 160, animate = true}) => {
  const frame = useCurrentFrame();
  const bar = (phase: number) => (animate ? 0.55 + 0.45 * Math.abs(Math.sin(frame / 9 + phase)) : 1);
  const bars = [
    {x: -30, h: 44, p: 0.9},
    {x: -6, h: 80, p: 0},
    {x: 18, h: 58, p: 2.1},
  ];
  return (
    <svg width={size} height={size} viewBox="-80 -80 160 160">
      <circle r="72" fill={C.accent} fillOpacity="0.12" />
      <circle r="64" fill="none" stroke={C.accent} strokeWidth="11" />
      {bars.map((b, i) => {
        const h = b.h * bar(b.p);
        return <rect key={i} x={b.x} y={-h / 2} width="12" height={h} rx="6" fill={C.accent} />;
      })}
    </svg>
  );
};

// ------------------------------------------------------------------------------------------------
// Kinetic title: words rise in one after another, from blur.
// ------------------------------------------------------------------------------------------------

export const KineticText: React.FC<{
  text: string;
  delay?: number;
  size?: number;
  weight?: number;
  color?: string;
  colors?: Record<string, string>;
  stagger?: number;
  align?: 'left' | 'center';
}> = ({text, delay = 0, size = 72, weight = 600, color = C.text, colors = {}, stagger = 4, align = 'center'}) => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();
  const words = text.split(' ');
  return (
    <div
      style={{
        fontFamily: FONT,
        fontSize: size,
        fontWeight: weight,
        letterSpacing: -size * 0.025,
        lineHeight: 1.12,
        display: 'flex',
        flexWrap: 'wrap',
        justifyContent: align === 'center' ? 'center' : 'flex-start',
        gap: `0 ${size * 0.26}px`,
      }}
    >
      {words.map((w, i) => {
        const s = spring({frame: frame - delay - i * stagger, fps, config: {damping: 18, stiffness: 120, mass: 0.7}});
        const clean = w.replace(/[.,]/g, '');
        return (
          <span
            key={i}
            style={{
              display: 'inline-block',
              color: colors[clean] ?? color,
              opacity: interpolate(s, [0, 0.6], [0, 1], {extrapolateRight: 'clamp'}),
              transform: `translateY(${(1 - s) * size * 0.6}px)`,
              filter: `blur(${(1 - s) * 10}px)`,
            }}
          >
            {w}
          </span>
        );
      })}
    </div>
  );
};

/** Small uppercase label above a title, with an accent dot. */
export const Kicker: React.FC<{text: string; color?: string; delay?: number}> = ({text, color = C.accent, delay = 0}) => {
  const s = useSpring(delay, {damping: 200});
  return (
    <div
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        gap: 12,
        padding: '10px 20px',
        borderRadius: 999,
        border: `1.5px solid ${color}55`,
        background: `${color}14`,
        fontFamily: FONT,
        fontWeight: 600,
        fontSize: 22,
        letterSpacing: 2.5,
        textTransform: 'uppercase',
        color,
        opacity: s,
        transform: `translateY(${(1 - s) * 16}px)`,
      }}
    >
      <span style={{width: 9, height: 9, borderRadius: 9, background: color, boxShadow: `0 0 14px ${color}`}} />
      {text}
    </div>
  );
};

// ------------------------------------------------------------------------------------------------
// App window with a camera: the frame stays put, the capture inside pans and zooms.
// ------------------------------------------------------------------------------------------------

export type Shot = {f: number; x: number; y: number; s: number};

function camera(frame: number, shots: Shot[]): Shot {
  if (frame <= shots[0].f) return shots[0];
  for (let i = 0; i < shots.length - 1; i++) {
    const a = shots[i];
    const b = shots[i + 1];
    if (frame <= b.f) {
      const t = easeInOut((frame - a.f) / (b.f - a.f));
      // Interpolate zoom in log space so it feels constant-speed.
      const s = Math.exp(Math.log(a.s) + (Math.log(b.s) - Math.log(a.s)) * t);
      return {f: frame, x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, s};
    }
  }
  return shots[shots.length - 1];
}

export const AppWindow: React.FC<{
  clip: string;
  shots: Shot[];
  width?: number;
  top?: number;
  enterDelay?: number;
  accent?: string;
  left?: number;
  startFrom?: number;
  children?: React.ReactNode;
}> = ({clip, shots, width = 1400, top = 250, enterDelay = 0, accent = C.accent, left, startFrom, children}) => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();
  const height = (width * CAP_H) / CAP_W;
  const enter = spring({frame: frame - enterDelay, fps, config: {damping: 22, stiffness: 90, mass: 0.9}});
  const cam = camera(frame, shots);
  const k = width / CAP_W; // capture px -> screen px at zoom 1
  const s = cam.s;
  // Keep the camera inside the capture so no empty edge shows.
  const half = (v: number, total: number) => Math.min(Math.max(v, total / (2 * s)), total - total / (2 * s));
  const cx = half(cam.x, CAP_W);
  const cy = half(cam.y, CAP_H);
  const tx = width / 2 - cx * k * s;
  const ty = height / 2 - cy * k * s;
  return (
    <div
      style={{
        position: 'absolute',
        left: left ?? (1920 - width) / 2,
        top,
        width,
        height,
        perspective: 2400,
      }}
    >
      <div
        style={{
          width: '100%',
          height: '100%',
          transform: `translateY(${(1 - enter) * 140}px) rotateX(${(1 - enter) * 24}deg) scale(${0.9 + 0.1 * enter})`,
          opacity: interpolate(enter, [0, 0.4], [0, 1], {extrapolateRight: 'clamp'}),
          transformOrigin: '50% 100%',
        }}
      >
        <div
          style={{
            position: 'absolute',
            inset: -2,
            borderRadius: 22,
            background: `linear-gradient(140deg, ${accent}aa, ${C.border} 35%, ${C.border} 70%, ${accent}66)`,
            boxShadow: `0 50px 120px -20px #000c, 0 0 90px -30px ${accent}88`,
          }}
        />
        <div style={{position: 'absolute', inset: 0, borderRadius: 20, overflow: 'hidden', background: C.bg}}>
          <div
            style={{
              position: 'absolute',
              left: 0,
              top: 0,
              width: CAP_W,
              height: CAP_H,
              transformOrigin: '0 0',
              transform: `translate(${tx}px, ${ty}px) scale(${k * s})`,
            }}
          >
            <OffthreadVideo src={staticFile(`clips/${clip}.mp4`)} trimBefore={startFrom} muted style={{width: CAP_W, height: CAP_H}} />
          </div>
          {/* Soft vignette and a glass highlight on top of the capture. */}
          <AbsoluteFill
            style={{
              background: 'linear-gradient(180deg, #ffffff0d 0%, transparent 18%), radial-gradient(ellipse at center, transparent 60%, #0006 100%)',
            }}
          />
        </div>
        {children}
      </div>
    </div>
  );
};

// ------------------------------------------------------------------------------------------------
// Callout pill that pops in at a screen position.
// ------------------------------------------------------------------------------------------------

export const Callout: React.FC<{
  text: string;
  x: number;
  y: number;
  delay: number;
  out?: number;
  color?: string;
  icon?: string;
}> = ({text, x, y, delay, out, color = C.accent, icon}) => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();
  const s = spring({frame: frame - delay, fps, config: {damping: 14, stiffness: 160, mass: 0.6}});
  const o = out === undefined ? 1 : interpolate(frame, [out, out + 10], [1, 0], {extrapolateLeft: 'clamp', extrapolateRight: 'clamp'});
  return (
    <div
      style={{
        position: 'absolute',
        left: x,
        top: y,
        transform: `translate(-50%, -50%) scale(${0.6 + 0.4 * s})`,
        opacity: Math.min(s * 1.5, 1) * o,
        display: 'flex',
        alignItems: 'center',
        gap: 14,
        padding: '16px 26px',
        borderRadius: 999,
        background: '#0d1016ee',
        border: `2px solid ${color}`,
        boxShadow: `0 18px 50px -10px #000, 0 0 40px -8px ${color}aa`,
        fontFamily: FONT,
        fontSize: 30,
        fontWeight: 600,
        color: C.text,
        whiteSpace: 'nowrap',
      }}
    >
      <span
        style={{
          width: 38,
          height: 38,
          borderRadius: 38,
          background: `${color}26`,
          color,
          display: 'grid',
          placeItems: 'center',
          fontSize: 22,
        }}
      >
        {icon ?? '✓'}
      </span>
      {text}
    </div>
  );
};

/** Title block at the top of a feature scene. */
export const SceneTitle: React.FC<{kicker: string; title: string; color?: string; colors?: Record<string, string>}> = ({
  kicker,
  title,
  color = C.accent,
  colors,
}) => (
  <div style={{position: 'absolute', top: 56, left: 0, right: 0, display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 22}}>
    <Kicker text={kicker} color={color} />
    <KineticText text={title} size={64} delay={6} colors={colors} />
  </div>
);
