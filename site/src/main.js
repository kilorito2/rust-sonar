// Une todo: el scroll mueve la cámara, los controles mueven la consola y la consola suena.
import envelopes from './envelopes.json';
import { faderAt, openDesk, pick, project } from './desk.js';
import { translate } from './lang.js';
import { CH, CUBE, clamp, damp, smooth } from './layout.js';

const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const root = document.documentElement;
const readText = (doc) => JSON.parse(doc.querySelector('#ui').textContent);
let text = readText(document);

// --- Estado -----------------------------------------------------------------------------------------
const vol = { game: 0.8, chat: 0.72, media: 0.5, aux: 0.6 };
const DUCK_DB = 14, GAIN = 12;
const bands = [
  { type: 'lowshelf', f: 110, g: 0 },
  { type: 'peaking', f: 420, g: 0 },
  { type: 'peaking', f: 2300, g: 0 },
  { type: 'highshelf', f: 7000, g: 0 },
];
/** Lo que la consola necesita para dibujar un cuadro. Viaja a otro hilo: solo datos. */
const s = {
  at: 0, drift: 0, sky: [52, 211, 153], still: reduced.matches, t: 1.6, dust: 0, clean: 0, pile: 0,
  faders: { ...vol }, press: { game: 0, chat: 0, media: 0, aux: 0 },
  levels: { game: 0, chat: 0, media: 0, aux: 0 }, knobs: [0, 0, 0, 0], cables: [true, true, true],
  rooms: null, low: false, // en vertical, el hueco que deja el texto en cada parada; en pantallas bajas, otro encuadre
};
let stage = 'game', desk = null;
let duckDb = 0, heardDb = 0; // cuánto baja el juego: en la consola y en los parlantes. Solo difieren en pausa
let paused = false, beat = 1.6; // el momento de los bucles que muestra la consola
const duckOn = $('#duck'), cleanOn = $('#clean');

// --- Faders -------------------------------------------------------------------------------------------
const title = $('h1');
const ranges = Object.fromEntries($$('[data-fader]').map((i) => [i.dataset.fader, i]));
function setFader(ch, v) {
  vol[ch] = clamp(v);
  ranges[ch].value = Math.round(vol[ch] * 100);
  wake();
}
for (const ch of CH) ranges[ch].addEventListener('input', () => setFader(ch, ranges[ch].value / 100));

// --- Ecualizador --------------------------------------------------------------------------------------
const N = 96;
const freqs = Float32Array.from({ length: N }, (_, i) => 20 * 1000 ** (i / (N - 1)));
const probe = new OfflineAudioContext(1, 1, 44100);
const setBand = (node, b) => { node.type = b.type; node.frequency.value = b.f; node.gain.value = b.g; node.Q.value = 0.8; };
const probes = bands.map(() => probe.createBiquadFilter());
const curve = new Float32Array(N), mag = new Float32Array(N), phase = new Float32Array(N);
let live = []; // filtros del audio real
const bandRanges = $$('[data-band]');
const presets = $$('[data-preset]');
function setEq(values) {
  curve.fill(0);
  bands.forEach((b, i) => {
    b.g = clamp(values[i], -GAIN, GAIN);
    bandRanges[i].value = Math.round(b.g);
    setBand(probes[i], b);
    probes[i].getFrequencyResponse(freqs, mag, phase);
    for (let j = 0; j < N; j++) curve[j] += 20 * Math.log10(mag[j]);
    if (live[i]) setBand(live[i], b);
  });
  const now = bands.map((b) => Math.round(b.g)).join(',');
  presets.forEach((p) => p.setAttribute('aria-pressed', p.dataset.preset === now));
  wake();
}
const gains = () => bands.map((b) => b.g);
bandRanges.forEach((r, i) => r.addEventListener('input', () => setEq(gains().map((g, j) => (j === i ? +r.value : g)))));
presets.forEach((p) => p.addEventListener('click', () => setEq(p.dataset.preset.split(',').map(Number))));

// --- Cables -------------------------------------------------------------------------------------------
const form = $('.cables');
const checks = $$('input', form);
const sets = $$('[data-cables]', form);
const mb = (v) => `${v.toLocaleString(root.lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} MB`;
function drawCables() {
  const on = checks.filter((c) => c.checked);
  const gives = on.flatMap((c) => c.dataset.gives.split(' '));
  $$('[data-lamp]', form).forEach((l) => l.classList.toggle('on', gives.includes(l.dataset.lamp)));
  $('output', form).textContent = mb(on.reduce((n, c) => n + +c.dataset.mb, +form.dataset.installer));
  const was = s.cables;
  s.cables = checks.map((c) => c.checked);
  if (s.cables.some((v, i) => v !== was[i])) click(s.cables.some((v, i) => v && !was[i]));
  const key = s.cables.map(Number).join('');
  sets.forEach((p) => p.setAttribute('aria-pressed', p.dataset.cables === key));
  wake();
}
form.addEventListener('change', drawCables);
form.addEventListener('submit', (e) => e.preventDefault());
sets.forEach((p) => p.addEventListener('click', () => {
  checks.forEach((c, i) => { c.checked = p.dataset.cables[i] === '1'; });
  drawCables();
}));

// --- Sonido -------------------------------------------------------------------------------------------
// Los bucles se arman en audio/mix.py y se descargan recién al pulsar «Escuchar». Sus envolventes ya
// vienen con la página: los LED se mueven igual con el sonido apagado.
const STEP = 0.04, PAD = 0.15; // segundos por muestra de envolvente; margen repetido a cada lado del archivo
const OUT = 0.07; // nivel de salida: de fondo, bien por debajo de cualquier otra cosa que esté sonando
const here = import.meta.url; // tanto src/ como assets/ quedan al lado de audio/
const VOICES = ['chat', 'mic'], NAMES = ['game', 'media', 'aux', 'fan', ...VOICES];
// En Windows ningún archivo puede llamarse «aux»: el canal Aux suena con `notice`.
const take = (name) => (VOICES.includes(name) ? `${name}-${root.lang}` : name === 'aux' ? 'notice' : name);
const unpack = (file) => Float32Array.from(envelopes[file], (c) => ((c.charCodeAt(0) - 35) / 56) ** 2);
const env = Object.fromEntries(NAMES.map((n) => [n, unpack(take(n))]));
const listen = $$('.listen');
let audio = null;
const files = new Map();
function load(file) {
  if (!files.has(file)) {
    files.set(file, fetch(new URL(['../audio', `${file}.mp3`].join('/'), here), { signal: AbortSignal.timeout(20000) }).then((res) => {
      if (!res.ok) throw new Error(`${file}: ${res.status}`);
      return res.arrayBuffer();
    }).catch((e) => { files.delete(file); throw e; }));
  }
  return files.get(file);
}
const decode = async (ctx, file) => ctx.decodeAudioData((await load(file)).slice(0));

/** Pone a sonar un bucle en la fase que marcan los LED. Si el canal ya tenía uno, se funden. */
function play({ ctx, into, playing }, name, file, buffer) {
  const length = envelopes[file].length * STEP, t = ctx.currentTime + 0.06, old = playing[name];
  const src = new AudioBufferSourceNode(ctx, { buffer, loop: true, loopStart: PAD, loopEnd: PAD + length });
  const g = new GainNode(ctx, { gain: old ? 0 : 1 });
  src.connect(g).connect(into[name]);
  src.start(t, PAD + ((performance.now() / 1000 + 0.06) % length));
  playing[name] = { src, g };
  if (!old) return;
  old.g.gain.cancelScheduledValues(t);
  old.g.gain.setTargetAtTime(0, t, 0.22);
  old.src.stop(t + 1.8);
  g.gain.setTargetAtTime(1, t + 0.25, 0.35);
}

async function startAudio() {
  const ctx = new AudioContext(), master = ctx.createGain(), mine = (audio = { ctx, master, out: {}, into: {}, playing: {}, plug: null });
  master.gain.value = 0;
  master.connect(ctx.destination);
  const wanted = NAMES.map(take);
  const [plug, ...loops] = await Promise.all(['plug', ...wanted].map((f) => decode(ctx, f)));
  if (audio !== mine) return; // lo apagaron mientras cargaba
  mine.plug = plug;
  NAMES.forEach((name, i) => {
    const g = (mine.out[name] = new GainNode(ctx, { gain: 0 }));
    g.connect(master);
    mine.into[name] = g;
    if (name === 'media') {
      live = bands.map((b) => { const f = ctx.createBiquadFilter(); setBand(f, b); return f; });
      live.reduce((a, f) => a.connect(f)).connect(g);
      mine.into[name] = live[0];
    }
    play(mine, name, wanted[i], loops[i]);
  });
  master.gain.setTargetAtTime(OUT, ctx.currentTime, 0.4);
  showAudio();
  if (wanted.some((f, i) => f !== take(NAMES[i]))) tune(); // cambió el idioma mientras cargaba
}
/** Las voces en el idioma de la página. Los LED y la atenuación del juego pasan a seguir a las nuevas. */
async function tune() {
  const lang = root.lang, mine = audio?.plug ? audio : null, wanted = VOICES.map(take);
  const voices = mine && await Promise.all(wanted.map((f) => decode(mine.ctx, f))).catch((e) => { console.info('Sin voces:', e.message); });
  if (root.lang !== lang) return;
  VOICES.forEach((name, i) => {
    env[name] = unpack(wanted[i]);
    if (voices && audio === mine) play(mine, name, wanted[i], voices[i]);
  });
  wake();
}
function stopAudio() {
  // Se cierra del todo: un contexto en pausa volvería desfasado de los LED.
  const { ctx, master } = audio;
  master.gain.setTargetAtTime(0, ctx.currentTime, 0.04);
  setTimeout(() => ctx.close(), 300);
  audio = null;
  live = [];
}
const showAudio = () => listen.forEach((x) => {
  x.setAttribute('aria-pressed', !!audio);
  x.classList.toggle('playing', !!audio?.plug); // apretado pero cargando: las barras todavía no se mueven
});
function toggleAudio() {
  if (audio) stopAudio();
  else {
    startAudio().catch((e) => {
      console.info('Sin sonido:', e.message);
      if (audio) { stopAudio(); say('silent'); }
      showAudio();
    });
  }
  showAudio();
  wake();
}
listen.forEach((b) => b.addEventListener('click', toggleAudio));

/** El clic de enchufar un cable, si el sonido está encendido. */
function click(plugged) {
  if (!audio?.plug) return;
  const src = new AudioBufferSourceNode(audio.ctx, { buffer: audio.plug, playbackRate: plugged ? 1 : 0.8 });
  src.connect(new GainNode(audio.ctx, { gain: 0.5 })).connect(audio.master);
  src.start();
}

/** Ganancia de cada bucle según el canal que se está viendo. */
function mixFor(name) {
  if (stage === 'game') return name in vol ? vol[name] ** 2 : 0;
  if (stage === 'chat') return { game: 0.64 * 10 ** (-heardDb / 20), chat: 0.8 }[name] ?? 0;
  // Subir una banda 12 dB cambia el timbre, no el volumen: se compensa la mitad del realce.
  if (stage === 'media') return name === 'media' ? 0.7 * 10 ** (-Math.max(0, ...bands.map((b) => b.g)) / 40) : 0;
  if (stage === 'mic') return { mic: 0.8, fan: 0.9 * (1 - s.clean) }[name] ?? 0;
  return 0;
}

// --- Pantalla de la consola ---------------------------------------------------------------------------
const at = (name, t) => { const e = env[name], n = e.length; return e[((Math.floor(t / STEP) % n) + n) % n]; };
const meter = (a) => Math.round(clamp(1.16 + (20 * Math.log10(a + 1e-5)) / 38) * 20) / 20; // de a un LED
let shown = '';
/** Manda lo que va en la pantalla, solo cuando cambia. */
function showScreen() {
  const tick = Math.floor(beat / STEP), db = Math.round(duckDb), clean = s.clean > 0.5;
  const key = stage === 'mic' ? `mic ${tick} ${clean} ${root.lang}` : stage === 'chat' ? `chat ${db} ${root.lang}` : `eq ${gains()}`;
  if (key === shown) return;
  shown = key;
  desk.tell({
    screen: stage === 'mic' ? {
      label: clean ? text.clean : text.noisy,
      bars: Array.from({ length: 64 }, (_, i) => { const n = (tick - 63 + i) * STEP; return [at('mic', n) * 620, at('fan', n) * 900 * (1 - s.clean)]; }),
    } : stage === 'chat' ? { label: text.game, db } : { curve: curve.map((v) => v / GAIN) },
  });
}
let sent = [];
/** Manda el estado solo si en la consola se va a notar. En reposo eso deja nada más que los LED. */
function showState() {
  const now = [
    s.at, s.drift, s.pile, s.clean, s.dust, s.dust > 0.01 && s.clean < 0.99 ? s.t : 0, +s.still, +s.low, ...s.sky, ...s.knobs, ...s.cables.map(Number),
    ...[s.faders, s.press, s.levels].flatMap(Object.values), ...(s.rooms ?? []).flatMap(Object.values),
  ];
  if (now.length === sent.length && now.every((v, i) => Math.abs(v - sent[i]) < 2e-4)) return;
  sent = now;
  desk.tell({ state: s });
}

// --- Cuadro -------------------------------------------------------------------------------------------
const labels = { gg: $('[data-label=gg]'), rs: $('[data-label=rs]') };
const talk = $('[data-talk]');
let covered = false, asleep = false; // si la consola no se ve; si tampoco se ve nada más que se mueva solo
let waiting = !reduced.matches, calm = 0; // espera a la consola; hasta `calm`, los faders suben despacio
const speaking = (t) => stage === 'chat' && (at('chat', t) > 0.02 || at('chat', t + 0.12) > 0.02);
function step(dt) {
  const still = (s.still = reduced.matches), now = performance.now() / 1000;
  const follow = (a, b, k) => (still ? b : damp(a, b, k, dt));
  const duck = (db, t) => { const on = speaking(t) && duckOn.checked; return follow(db, on ? DUCK_DB : 0, on ? 14 : 3.5); };
  if (!paused) {
    beat = now;
    s.t += dt;
  }
  duckDb = duck(duckDb, beat);
  heardDb = audio ? duck(heardDb, now) : duckDb;
  for (const ch of CH) {
    const base = stage === 'chat' && ch === 'game' ? 0.8 : vol[ch];
    s.faders[ch] = follow(s.faders[ch], base * (ch === 'game' ? 1 - 0.72 * (duckDb / DUCK_DB) : 1), now < calm ? 4.5 : 18);
    s.levels[ch] = meter(at(ch, beat) * (stage === 'chat' || stage === 'game' ? mixFor(ch) : vol[ch] ** 2));
    s.press[ch] = follow(s.press[ch], stage === ch ? 1 : 0, 10);
  }
  if (desk ? stage === 'game' : !waiting) title.style.setProperty('--v', s.faders.game.toFixed(3));
  bands.forEach((b, i) => { s.knobs[i] = follow(s.knobs[i], b.g / GAIN, 12); });
  s.clean = follow(s.clean, cleanOn.checked ? 1 : 0, 2.6);
  s.dust = follow(s.dust, clamp(1.5 - Math.abs(s.at - 3) * 2.2), 5);
  const word = speaking(beat) ? text.talking : text.quiet;
  if (talk.textContent !== word) talk.textContent = word;
  if (audio) for (const [name, g] of Object.entries(audio.out)) g.gain.setTargetAtTime(mixFor(name), audio.ctx.currentTime, 0.03);
  if (!desk || covered) return;
  showScreen();
  showState();
}
let tagged = true;
/** Los rótulos de las dos pilas van pegados a la consola: se mueven con cada cuadro que ella dibuja. */
function tags() {
  const near = clamp(3.6 - Math.abs(s.at - 4) * 8);
  if (!near && !tagged) return;
  tagged = near > 0;
  for (const [k, spot, y, from] of [['gg', [25.4, CUBE * 11 + 0.6, -5.6], '-100%', 0.94], ['rs', [22.4, 0, 9.4], '14px', 0.16]]) {
    const [px, py] = project(...spot);
    labels[k].style.transform = `translate(${px.toFixed(1)}px, ${py.toFixed(1)}px) translate(-50%, ${y})`;
    labels[k].style.opacity = clamp((s.pile - from) * 18) * near;
  }
}
let last = 0, running = false, extra = 0;
function frame(now) {
  running = false;
  if (document.hidden) return;
  const dt = Math.min(0.05, (now - last) / 1000);
  last = now;
  step(dt);
  if ((!asleep && !(paused && reduced.matches)) || audio || extra-- > 0) loop();
}
function loop() { if (!running) { running = true; requestAnimationFrame(frame); } }
/** Con movimiento reducido, o con la consola fuera de la vista, no hay bucle: se calcula solo cuando algo cambia. */
function wake() { extra = 2; loop(); }
document.addEventListener('visibilitychange', wake);
// Pausa: lo que se mueve solo queda donde está. La cámara y los controles siguen respondiendo, porque los mueve la persona.
// Quien ya pidió menos movimiento en su sistema empieza en pausa.
const pauses = $$('.pause');
function setPaused(v) {
  paused = v;
  pauses.forEach((b) => b.setAttribute('aria-pressed', v));
  root.classList.toggle('paused', v);
  wake();
}
pauses.forEach((b) => b.addEventListener('click', () => setPaused(!paused)));
reduced.addEventListener('change', () => { setPaused(reduced.matches); onScroll(); });
duckOn.addEventListener('change', wake);
cleanOn.addEventListener('change', () => { cleanOn.dataset.touched = '1'; wake(); });

// --- Avisos -------------------------------------------------------------------------------------------
// Una sola zona, siempre en la página: así los lectores de pantalla anuncian lo que aparece en ella.
const notice = $('.sent');
let said = null, hush = 0;
function tell() {
  notice.textContent = { copied: text.copied, failed: `${text.copy_fail} `, silent: text.sound_fail, offline: text.offline }[said] ?? '';
  if (said === 'failed') notice.append(Object.assign(document.createElement('b'), { textContent: location.origin + location.pathname }));
}
/** La confirmación se va sola. Lo que pide hacer algo se queda hasta que la persona sigue con lo suyo. */
function say(what) {
  clearTimeout(hush);
  said = what;
  notice.textContent = ''; // el mismo aviso dos veces también se anuncia
  if (what) requestAnimationFrame(tell);
  if (what === 'copied') hush = setTimeout(say, 6000, null);
}
addEventListener('pointerdown', (e) => { if (said && !notice.contains(e.target)) say(null); });

// --- Descarga -----------------------------------------------------------------------------------------
// La descarga empieza sola con el enlace; el panel cuenta lo que Windows va a mostrar a continuación.
const next = $('.next');
let from = null;
function closeNext(back) {
  if (!next.open) return;
  next.close();
  if (back) from?.focus({ preventScroll: true });
}
$$('a[href$=".exe"]').forEach((a) => a.addEventListener('click', (e) => {
  if (!navigator.onLine) {
    e.preventDefault();
    say('offline');
    return;
  }
  if (!a.matches('.download')) return;
  from = a;
  if (!next.open) next.show();
  $('h2', next).focus({ preventScroll: true });
}));
$('.close', next).addEventListener('click', () => closeNext(true));
addEventListener('keydown', (e) => {
  if (e.key !== 'Escape') return;
  if (said) say(null);
  closeNext(next.contains(document.activeElement)); // si la persona ya está en otro control, el foco no se mueve
});
$$('a[href="#steps"]', next).forEach((a) => a.addEventListener('click', () => closeNext()));

// En un celular o en otro sistema, el enlace se manda al PC.
$$('.send').forEach((b) => b.addEventListener('click', async () => {
  const url = location.origin + location.pathname;
  try {
    if (navigator.share) { await navigator.share({ title: document.title, url }); return; }
    await navigator.clipboard.writeText(url);
    say('copied');
  } catch (e) {
    if (['AbortError', 'InvalidStateError'].includes(e.name)) return; // cerró el menú de compartir, o ya estaba abierto
    say('failed');
  }
}));

// --- Recorrido ----------------------------------------------------------------------------------------
const shots = $$('[data-shot]');
const links = $$('.nav a');
const app = $('#app'), steps = $('#steps');
const fronts = shots.map((x) => $('.front', x)), copies = shots.map((x) => $('.copy', x));
let view = null, broken = false; // medidas de la página; si no hay consola posible
/** Mide la página una vez por cambio de tamaño o de texto, para que el scroll no tenga que preguntar nada. */
function measure() {
  const kind = getComputedStyle(root).getPropertyValue('--frame').trim(); // lo deciden los cortes de style.css
  root.classList.toggle('has-3d', !broken && kind !== 'flat');
  root.classList.toggle('flat', kind === 'flat');
  fronts.map((f) => f.offsetHeight).forEach((n, i) => shots[i].style.setProperty('--h', `${n}px`));
  const edges = (x) => [x.offsetTop, x.offsetTop + x.offsetHeight];
  const all = shots.map(edges);
  view = { tops: all.map((e) => e[0]), ends: all.map((e) => e[1]), app: edges(app), steps: steps.offsetTop, gaps: null };
  view.slides = fronts.map((f) => Math.min(0, (parseFloat(getComputedStyle(f).minHeight) || Infinity) - f.offsetHeight));
  if (kind === 'tall') {
    view.gaps = fronts.map((f, i) => {
      const a = f.getBoundingClientRect(), c = copies[i].getBoundingClientRect();
      const [y, end] = i ? [c.bottom - a.top, a.height] : [title.getBoundingClientRect().bottom - title.parentElement.getBoundingClientRect().top, c.top - a.top];
      return { y, h: Math.max(80, end - y) };
    });
  }
  s.low = kind === 'low';
  if (kind !== 'flat') start(); else if (!desk) waiting = false;
  onScroll();
}
const bar = $('.top'), tint = $('meta[name=theme-color]');
let sky = '';
const skies = shots.map((x) => [1, 3, 5].map((i) => parseInt(x.dataset.sky.slice(i, i + 2), 16)));
function onScroll() {
  const h = innerHeight, mid = scrollY + h / 2;
  const { tops, ends, slides } = view, solid = root.classList.contains('has-3d');
  // Cada viaje entre dos paradas ocupa casi una pantalla, centrada en el cambio de sección.
  let pos = 0, i = 0;
  for (let a = 0; a < shots.length - 1; a++) {
    const k = clamp((mid - (ends[a] + tops[a + 1]) / 2) / (h * 0.95) + 0.5);
    pos += k;
    if (k >= 0.5) i = a + 1;
  }
  s.at = reduced.matches ? i : pos;
  const local = clamp((mid - tops[i]) / (ends[i] - tops[i]));
  s.drift = pos - 2.5; // gira despacio y sin saltos durante todo el recorrido
  stage = shots[i].id;
  s.pile = stage === 'aux' ? (reduced.matches ? 1 : clamp((local - 0.2) / 0.5)) : 0;
  // El primer gesto lo hace el scroll; si la persona ya tocó el interruptor, manda ella.
  if (stage === 'mic' && !cleanOn.dataset.touched && desk) cleanOn.checked = local > 0.56;

  shots.forEach((x, j) => {
    // 1 mientras el texto está fijo; se apaga en el primer tercio de la salida y vuelve al final de la llegada.
    // Si no entra entero, llega encendido: su título empieza a irse apenas toca el borde de arriba.
    const seen = Math.min(j ? smooth((1 - (tops[j] - scrollY) / h - (slides[j] < 0 ? 0.52 : 0.84)) / 0.16) : 1, smooth(1 + (ends[j] - scrollY - h) / (h * (j ? 0.3 : 0.16))));
    x.style.setProperty('--seen', seen.toFixed(3));
    x.classList.toggle('gone', seen < 0.3);
    if (x.id === 'aux') x.style.setProperty('--stood', reduced.matches ? 1 : clamp((s.pile - 0.8) * 5).toFixed(2));
  });
  root.classList.toggle('moved', i > 0 || scrollY > h * 0.6);

  const a = Math.floor(s.at), k = smooth(s.at - a), b = Math.min(a + 1, skies.length - 1);
  // Sin consola cada sección trae su color: la barra toma el de la que tiene debajo.
  s.sky = solid ? skies[a].map((v, j) => Math.round(v + (skies[b][j] - v) * k)) : skies[Math.max(0, tops.findLastIndex((t) => t <= scrollY + 38))];
  if (s.sky.join() !== sky) {
    sky = s.sky.join();
    for (const x of [root, bar]) x.style.setProperty('--sky', `rgb(${sky})`);
  }
  // Si el texto no entra de una vez, se desliza dentro de su parada y la consola sube con él.
  s.rooms = view.gaps?.map(({ y, h: tall }, j) => ({ x: 0, w: root.clientWidth, y: y + clamp(tops[j] - scrollY, slides[j], slides[j] < 0 ? h * 0.4 : 0), h: tall })) ?? null;
  const top = view.app[0] - scrollY, bottom = view.app[1] - scrollY, end = view.steps - scrollY;
  asleep = (top <= 0 && bottom >= h) || end <= 0;
  covered = !solid || asleep;
  const here = top < h / 2 && bottom > h / 2 ? 'app' : stage;
  links.forEach((l) => (l.hash === `#${here}` ? l.setAttribute('aria-current', 'true') : l.removeAttribute('aria-current')));
  const dark = top < 40 && bottom > 40, page = end < 76;
  root.classList.toggle('on-dark', dark);
  root.classList.toggle('on-page', page);
  // En el celular, la barra del navegador toma el color de la sección.
  const paint = dark ? '#0a0a0a' : page ? '#ededed' : shots[i].dataset.sky;
  if (tint.content !== paint) tint.content = paint;
  wake();
}
addEventListener('scroll', onScroll, { passive: true });
let due = 0;
const sizes = new ResizeObserver(() => { due ||= requestAnimationFrame(() => { due = 0; measure(); }); });
for (const x of [document.body, ...shots, ...fronts, ...copies, title]) sizes.observe(x);

// --- Mano sobre la consola ----------------------------------------------------------------------------
let grab = null;
/** El control bajo el puntero, si en esta parada se puede mover. */
function under(e) {
  if (covered) return null;
  const o = pick(e.clientX, e.clientY, s.faders);
  return o && (o.knob === undefined ? stage === 'game' : stage === 'media') ? o : null;
}
let held = null; // lo que hay bajo el dedo, hasta saber si es un gesto sobre la consola o alguien bajando la página
const far = (e) => Math.hypot(e.clientX - held.x, e.clientY - held.y) > 8;
function seize() {
  grab = held;
  root.classList.add('grabbing');
  desk.canvas.setPointerCapture(grab.id);
}
function handle(canvas) {
  canvas.addEventListener('pointerdown', (e) => {
    const o = e.button === 0 && under(e);
    if (!o) return;
    held = { ...o, id: e.pointerId, x: e.clientX, y: e.clientY, g: o.knob === undefined ? 0 : bands[o.knob].g, off: o.ch ? vol[o.ch] - faderAt(e.clientX, e.clientY) : 0 };
    if (!o.go && e.pointerType !== 'touch') seize();
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!grab) {
      if (e.pointerType === 'mouse') {
        const o = under(e);
        canvas.style.cursor = !o ? '' : o.go ? 'pointer' : 'grab';
      }
    } else if (grab.ch) {
      const v = faderAt(e.clientX, e.clientY);
      if (v !== null) setFader(grab.ch, v + grab.off);
    } else setEq(gains().map((g, i) => (i === grab.knob ? grab.g + (e.clientX - grab.x + grab.y - e.clientY) * 0.09 : g)));
  });
  for (const n of ['pointerup', 'pointercancel']) canvas.addEventListener(n, (e) => {
    if (n === 'pointerup' && held?.go && !far(e)) $(`#${held.go}`).scrollIntoView();
    held = grab = null;
    root.classList.remove('grabbing');
  });
  // En táctil decide el primer movimiento. Tirar de un fader hacia abajo lo mueve; hacia arriba, solo si está bajo:
  // con el fader alto, quien desliza hacia arriba quiere seguir leyendo. Las perillas giran de costado.
  canvas.addEventListener('touchmove', (e) => {
    if (!grab && held) {
      const t = e.touches[0], dx = t.clientX - held.x, dy = t.clientY - held.y;
      const mine = held.ch ? Math.abs(dy) > Math.abs(dx) * 0.6 && (dy > 0 || vol[held.ch] < 0.5) : held.knob !== undefined && Math.abs(dx) > Math.abs(dy);
      if (mine && e.cancelable) seize(); else if (!held.go) held = null;
    }
    if (grab && e.cancelable) e.preventDefault();
  }, { passive: false });
}
addEventListener('pointermove', (e) => { if (e.pointerType === 'mouse' && desk && !covered && !reduced.matches) desk.tell({ point: [e.clientX, e.clientY] }); }, { passive: true });

// --- Idioma -------------------------------------------------------------------------------------------
const link = $('.lang'), pages = new Map();
let path = location.pathname, turn = 0;
$$('link[rel=icon]').forEach((l) => { l.href = l.href; }); // completa: al pasar a /es/, la relativa apuntaría a otro lado
function page(url) {
  const key = new URL(url).pathname;
  if (!pages.has(key)) {
    pages.set(key, fetch(key).then((res) => {
      if (!res.ok) throw new Error(`${key}: ${res.status}`);
      return res.text();
    }).then((html) => new DOMParser().parseFromString(html, 'text/html')).catch((e) => { pages.delete(key); throw e; }));
  }
  return pages.get(key);
}
/** Cambian las palabras y las voces, y nada más. Si algo falla, queda el enlace de siempre. */
async function speak(url, push) {
  const mine = ++turn;
  try {
    const doc = await page(url);
    if (mine !== turn) return;
    if (push) history.pushState(null, '', url);
    path = location.pathname;
    translate(doc, reduced.matches);
    text = readText(doc);
  } catch (e) {
    console.info('Cambio de idioma con recarga:', e.message);
    location.href = url;
    return;
  }
  drawCables();
  tell();
  desk?.tell({ names: text });
  tune();
}
link.addEventListener('click', (e) => {
  if (e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
  e.preventDefault();
  speak(link.href, true);
});
for (const n of ['pointerenter', 'focus']) link.addEventListener(n, () => {
  page(link.href).catch(() => {});
  if (audio) VOICES.forEach((v) => load(`${v}-${link.hreflang}`).catch(() => {}));
});
addEventListener('popstate', () => { if (location.pathname !== path) speak(location.href, false); });

// --- Carga: cada canal sube cuando termina de verdad una parte de la consola ---------------------------
const loader = (() => {
  if (!root.classList.contains('loading')) return { step() {}, limit() {}, open() {}, opened: Promise.resolve() };
  const box = $('.load'), bars = [...box.children], skip = ['pointerdown', 'keydown', 'wheel'];
  let parts = 0, up = 0, busy = false, done, open = () => {
    open = () => {};
    skip.forEach((n) => removeEventListener(n, now));
    const here = $$('main > section').findLast((el) => el.getBoundingClientRect().top <= innerHeight / 2);
    bars[['game', 'chat', 'media', 'mic', 'aux'].indexOf(here?.id)]?.classList.add('fill');
    box.classList.add('open');
    setTimeout(done, 340); // los faders empiezan a subir mientras el color termina de abrirse
    setTimeout(() => root.classList.remove('loading'), 780);
  };
  const now = () => open();
  /** De a uno, aunque dos partes terminen juntas: así se lee como un medidor. */
  const raise = () => {
    busy = up < parts;
    if (!busy) return;
    bars[up++].classList.add('up');
    setTimeout(up < bars.length ? raise : now, up < bars.length ? 100 : 480);
  };
  skip.forEach((n) => addEventListener(n, now, { passive: true })); // quien ya quiere usar la página no espera
  return {
    step() { parts = Math.min(parts + 1, bars.length); if (!busy) raise(); },
    /** Con una conexión lenta se abre igual: el texto y la descarga no esperan a la consola. */
    limit: () => setTimeout(now, 3000),
    open: now,
    opened: new Promise((r) => { done = r; }),
  };
})();

// --- Arranque: el texto ya se lee; la consola llega cuando está lista ---------------------------------
let opened = false;
/** Trae la consola la primera vez que la página tiene lugar para ella. */
async function start() {
  if (opened) return;
  opened = true;
  let lit = false, gone = 0;
  /** La placa de video se reinició. Casi siempre vuelve sola; se le dan cinco segundos con la página a la vista. */
  const lost = () => { gone ||= setTimeout(() => { gone = 0; if (document.hidden) lost(); else giveUp(); }, 5000); };
  document.addEventListener('visibilitychange', () => { if (gone) { clearTimeout(gone); gone = 0; lost(); } });
  /** Sin consola queda la página en columnas, con las fotos de la app. */
  const giveUp = () => {
    broken = true;
    waiting = false;
    loader.open();
    desk = null;
    measure();
  };
  await new Promise((r) => requestAnimationFrame(() => setTimeout(r))); // primero se ve el texto: abrir la placa de video frena todo
  loader.limit();
  const names = text;
  let ready;
  try {
    ready = await openDesk($('#console'), names, () => {
      clearTimeout(gone);
      gone = 0;
      tags();
      if (!lit) requestAnimationFrame(() => root.classList.add('lit'));
      lit = true;
    }, lost, loader.step);
  } catch (e) {
    giveUp();
    console.info('Sin consola 3D:', e.message);
    return;
  }
  await loader.opened;
  desk = ready; // recién ahora: con ella puesta, los faders y la palabra ya se mueven
  handle(desk.canvas);
  if (text !== names) desk.tell({ names: text }); // cambió el idioma mientras cargaba
  if (waiting) {
    for (const ch of CH) s.faders[ch] = 0;
    calm = performance.now() / 1000 + 1.6;
  }
  onScroll();
}
CH.forEach((ch) => setFader(ch, vol[ch]));
setEq([9, 2, -2, 1]);
setPaused(reduced.matches);
drawCables();
measure();
