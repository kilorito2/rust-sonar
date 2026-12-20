import React from 'react';
import {AbsoluteFill, Html5Audio, interpolate, staticFile, useCurrentFrame} from 'remotion';
import {TransitionSeries, springTiming, linearTiming} from '@remotion/transitions';
import {fade} from '@remotion/transitions/fade';
import {slide} from '@remotion/transitions/slide';
import {wipe} from '@remotion/transitions/wipe';
import {Fonts} from './components';
import {Benchmark, Equalizer, Fader, Hook, Intro, Microphone, Mixer, Outro, Setup} from './scenes';
import {Remote} from './remote';
import {C, FONT} from './theme';
import TIMELINE from './timeline.json';

// Scene lengths live in timeline.json, shared with audio/music.py: they are chosen so the middle of
// every transition falls on a beat of the 120 BPM soundtrack (one beat = 15 frames).
const T = TIMELINE.transition;
const smooth = springTiming({config: {damping: 200}, durationInFrames: T});

const COMPONENTS: Record<string, React.FC> = {
  intro: Intro,
  hook: Hook,
  mixer: Mixer,
  fader: Fader,
  remote: Remote,
  equalizer: Equalizer,
  microphone: Microphone,
  setup: Setup,
  benchmark: Benchmark,
  outro: Outro,
};

export const SCENES = TIMELINE.scenes.map((s) => ({id: s.id, c: COMPONENTS[s.id], d: s.d}));
export const TOTAL = SCENES.reduce((a, s) => a + s.d, 0) - (SCENES.length - 1) * T;
const STARTS = SCENES.map((_, i) => SCENES.slice(0, i).reduce((a, s) => a + s.d - T, 0));

const TRANSITIONS = [
  fade(),
  slide({direction: 'from-bottom'}),
  slide({direction: 'from-right'}),
  wipe({direction: 'from-right'}),
  slide({direction: 'from-left'}),
  slide({direction: 'from-right'}),
  wipe({direction: 'from-bottom-right'}),
  slide({direction: 'from-bottom'}),
  fade(),
];

// Chapter chip and progress line for the feature scenes.
const CHAPTERS: Record<string, {label: string; color: string}> = {
  mixer: {label: 'Mixer', color: C.accent},
  fader: {label: 'Volume', color: C.game},
  remote: {label: 'Phone remote', color: C.chat},
  equalizer: {label: 'Equalizer', color: C.game},
  microphone: {label: 'Microphone', color: C.mic},
  setup: {label: 'Setup', color: C.accent},
  benchmark: {label: 'Benchmark', color: C.accent},
};
const CHAPTER_IDS = Object.keys(CHAPTERS);

const Chapters: React.FC = () => {
  const frame = useCurrentFrame();
  let i = 0;
  for (let k = 0; k < SCENES.length; k++) if (frame >= STARTS[k] + T / 2) i = k;
  const id = SCENES[i].id;
  const first = STARTS[SCENES.findIndex((s) => s.id === CHAPTER_IDS[0])];
  const last = STARTS[SCENES.findIndex((s) => s.id === 'outro')];
  const show = interpolate(frame, [first + 10, first + 30, last, last + 15], [0, 1, 1, 0], {extrapolateLeft: 'clamp', extrapolateRight: 'clamp'});
  if (show <= 0 || !CHAPTERS[id]) return null;
  const ch = CHAPTERS[id];
  const n = CHAPTER_IDS.indexOf(id) + 1;
  const local = frame - (STARTS[i] + T / 2);
  const pop = interpolate(local, [0, 12], [0, 1], {extrapolateLeft: 'clamp', extrapolateRight: 'clamp'});
  const progress = (frame - first) / (last - first);
  return (
    <AbsoluteFill style={{opacity: show, pointerEvents: 'none'}}>
      <div
        style={{
          position: 'absolute',
          left: 44,
          bottom: 34,
          display: 'flex',
          alignItems: 'center',
          gap: 14,
          fontFamily: FONT,
          fontSize: 20,
          fontWeight: 600,
          letterSpacing: 1.5,
          color: C.text2,
        }}
      >
        <span style={{color: ch.color, fontVariantNumeric: 'tabular-nums'}}>{String(n).padStart(2, '0')}</span>
        <span style={{width: 26 * pop, height: 2, background: ch.color}} />
        <span style={{opacity: pop, transform: `translateX(${(1 - pop) * -10}px)`, textTransform: 'uppercase'}}>{ch.label}</span>
      </div>
      <div style={{position: 'absolute', left: 0, bottom: 0, height: 4, width: '100%', background: '#ffffff0d'}}>
        <div
          style={{
            height: 4,
            width: `${Math.max(0, Math.min(1, progress)) * 100}%`,
            background: `linear-gradient(90deg, ${C.accent}, ${ch.color})`,
            boxShadow: `0 0 12px ${ch.color}`,
          }}
        />
      </div>
    </AbsoluteFill>
  );
};

export const Promo: React.FC = () => (
  <AbsoluteFill style={{background: C.bg}}>
    <Fonts />
    <Html5Audio src={staticFile('audio/soundtrack.wav')} />
    <TransitionSeries>
      {SCENES.flatMap(({c: Scene, d, id}, i) => {
        const items = [
          <TransitionSeries.Sequence key={`s${id}`} durationInFrames={d}>
            <Scene />
          </TransitionSeries.Sequence>,
        ];
        if (i < SCENES.length - 1) {
          items.push(
            <TransitionSeries.Transition
              key={`t${id}`}
              presentation={TRANSITIONS[i] as never}
              timing={i === 0 || i === SCENES.length - 2 ? linearTiming({durationInFrames: T}) : smooth}
            />,
          );
        }
        return items;
      })}
    </TransitionSeries>
    <Chapters />
  </AbsoluteFill>
);
