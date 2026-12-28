// Las fotos de la app: su interfaz de verdad (la dibuja `web_shots`, en src/ui/tests.rs) en un monitor, con la
// misma consola de la página delante y luz trazada rayo a rayo. Solo corre al hacer las fotos: `npm run shots`.
import {
  BoxGeometry, CanvasTexture, Color, DataTexture, DoubleSide, Group, HalfFloatType, LinearFilter, LinearMipmapLinearFilter, LinearSRGBColorSpace, Mesh,
  MeshStandardMaterial, MeshPhysicalMaterial, NoToneMapping, PlaneGeometry, RectAreaLight, RenderTarget, Scene, SRGBColorSpace, Vector2, Vector3, WebGPURenderer,
} from 'three/webgpu';
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js';
import { WebGPUPathTracer } from 'three-gpu-pathtracer/webgpu';
import { PhysicalCamera } from 'three-gpu-pathtracer';
import { COLORS } from '../src/layout.js';
import { createScene } from '../src/scene.js';
import { noise } from '../src/parts.js';
import { SHOTS } from './shots.js';

const ask = new URLSearchParams(location.search);
const lang = ask.get('lang') ?? 'es', name = ask.get('shot') ?? 'mix', W = +(ask.get('w') ?? 960), SPP = +(ask.get('spp') ?? 32);
const shot = { ...SHOTS[name], ...JSON.parse(ask.get('set') ?? '{}') };
const H = Math.round(W / shot.ratio / 2) * 2;
const NAMES = { es: { game: 'Juego', chat: 'Chat', media: 'Media', aux: 'Aux' }, en: { game: 'Game', chat: 'Chat', media: 'Media', aux: 'Aux' } };

/** Lee el .ppm que escribe la prueba de Rust. */
async function capture(file) {
  const bytes = new Uint8Array(await (await fetch(`/ui/${file}.ppm`)).arrayBuffer());
  const [, w, h] = new TextDecoder().decode(bytes.subarray(0, 20)).split(/\s+/).map(Number);
  const rgb = bytes.subarray(bytes.length - w * h * 3), rgba = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const from = (y * w + x) * 3, to = ((h - 1 - y) * w + x) * 4;
    rgba[to] = rgb[from]; rgba[to + 1] = rgb[from + 1]; rgba[to + 2] = rgb[from + 2]; rgba[to + 3] = 255;
  }
  const t = new DataTexture(rgba, w, h);
  Object.assign(t, { colorSpace: SRGBColorSpace, minFilter: LinearMipmapLinearFilter, magFilter: LinearFilter, generateMipmaps: true, needsUpdate: true });
  return t;
}

/** Los LED de un canal, que en la página los pinta un shader. */
function lamp(color, level) {
  const c = document.createElement('canvas');
  c.width = 74; c.height = 1010;
  const g = c.getContext('2d');
  g.fillStyle = '#000';
  g.fillRect(0, 0, 74, 1010);
  for (let i = 0; i < 20; i++) {
    g.fillStyle = i + 0.5 < level * 20 ? (i > 16 ? '#f51008' : color) : '#080808';
    g.beginPath();
    g.roundRect(14, 1010 - (i + 0.5) * 50.5 - 18, 46, 36, 4);
    g.fill();
  }
  const t = new CanvasTexture(c);
  t.colorSpace = SRGBColorSpace;
  return t;
}

/** La mesa: laca negra con roces apenas visibles, para que el reflejo no sea de espejo. */
function lacquer() {
  const n = 512, data = new Uint8Array(n * n * 4);
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) {
    const u = x / n, v = y / n, k = 0.45 * noise(u, v, 8) + 0.35 * noise(u, v, 32) + 0.2 * noise(u, v, 128);
    data.set([0, 150 + 105 * k, 0, 255], (y * n + x) * 4);
  }
  const t = new DataTexture(data, n, n);
  t.wrapS = t.wrapT = 1000;
  t.repeat.set(5, 5);
  Object.assign(t, { minFilter: LinearFilter, magFilter: LinearFilter, needsUpdate: true });
  return t;
}

const scene = new Scene();
const add = (geometry, material, at = [0, 0, 0], parent = scene) => {
  const m = new Mesh(geometry, material);
  m.position.set(...at);
  parent.add(m);
  return m;
};

// --- Consola ------------------------------------------------------------------------------------------
await document.fonts.load('700 50px Archivo');
const desk = createScene(document.querySelector('#console'), NAMES[lang]);
desk.resize({ w: innerWidth, h: innerHeight, dpr: devicePixelRatio });
await desk.ready();
desk.paint((g, w, h) => {
  g.fillStyle = '#0c0c0e';
  g.fillRect(0, 0, w, h);
  g.beginPath();
  for (let x = 0; x <= w; x += 6) { const u = x / w; g.lineTo(x, 250 - 120 * Math.exp(-(((u - 0.14) / 0.16) ** 2)) + 70 * Math.exp(-(((u - 0.45) / 0.14) ** 2)) - 105 * Math.exp(-(((u - 0.82) / 0.16) ** 2))); }
  g.strokeStyle = COLORS.media;
  g.lineWidth = 10;
  g.stroke();
});
desk.draw({
  at: 0, drift: 0, still: true, t: 1, sky: [10, 10, 10], pile: 0, dust: 0, clean: 1, cables: [true, true, true],
  press: { game: 0, chat: 0, media: 0, aux: 0 }, levels: { game: 0, chat: 0, media: 0, aux: 0 },
  faders: { game: 0.72, chat: 0.9, media: 0.45, aux: 0.6 }, knobs: shot.knobs ?? [0.5, 0.1, -0.35, 0.45],
}, 0);
const LEVEL = { game: 0.78, chat: 0.7, media: 0.62, aux: 0.4 };
const rig = new Group();
let lampIndex = 0;
desk.scene.updateMatrixWorld(true);
desk.scene.traverseVisible((o) => {
  if (!o.isMesh || o.isInstancedMesh || o.material.type === 'ShadowMaterial') return;
  if (o.material.type === 'MeshBasicMaterial') {
    if (!o.material.polygonOffset || o.rotation.y === 0) return; // las sombras pintadas sobran: aquí son de verdad
  }
  let material = o.material;
  if (material.customProgramCacheKey?.() === 'lamp') {
    const ch = ['game', 'chat', 'media', 'aux'][lampIndex++];
    material = new MeshStandardMaterial({ color: '#070708', roughness: 0.2, emissive: '#ffffff', emissiveMap: lamp(COLORS[ch], LEVEL[ch]), emissiveIntensity: shot.led ?? 3 });
  }
  const m = new Mesh(o.geometry, material);
  m.matrixAutoUpdate = false;
  m.matrix.copy(o.matrixWorld);
  rig.add(m);
});
rig.position.set(...(shot.console?.at ?? [0, 0, 0]));
rig.rotation.y = shot.console?.turn ?? 0;
if (shot.console !== null) scene.add(rig);

// --- Monitor ------------------------------------------------------------------------------------------
const PW = 58, PH = PW * 2520 / 4032;
const monitor = new Group();
const panel = new Group();
const frame = new MeshStandardMaterial({ color: '#17171a', roughness: 0.42, metalness: 0.9 });
add(new RoundedBoxGeometry(PW + 1.1, PH + 1.1, 1.1, 5, 0.42), frame, [0, 0, -0.62], panel);
add(new PlaneGeometry(PW + 0.62, PH + 0.62), new MeshStandardMaterial({ color: '#020202', roughness: 0.2 }), [0, 0, -0.045], panel);
const glass = new MeshPhysicalMaterial({ color: '#020203', roughness: 0.17, emissive: '#ffffff', emissiveMap: await capture(`web-${lang}-${shot.view ?? name}`), emissiveIntensity: shot.screen ?? 1 });
add(new PlaneGeometry(PW, PH), glass, [0, 0, -0.03], panel);
panel.position.set(0, PH / 2 + (shot.monitor?.lift ?? 6), 0);
panel.rotation.x = -0.05;
monitor.add(panel);
add(new RoundedBoxGeometry(6, 20, 1.4, 4, 0.5), frame, [0, 10, -3.4], monitor);
add(new RoundedBoxGeometry(26, 0.8, 19, 4, 0.35), frame, [0, 0.4, -3], monitor);
monitor.position.set(...(shot.monitor?.at ?? [0, 0, -25]));
monitor.rotation.y = shot.monitor?.turn ?? 0;
scene.add(monitor);

// --- Estudio ------------------------------------------------------------------------------------------
add(new BoxGeometry(600, 2, 600), new MeshStandardMaterial({ color: '#0a0a0b', roughness: shot.gloss ?? 0.34, roughnessMap: lacquer() }), [0, -1, 0]);
if (shot.wall) add(new PlaneGeometry(900, 400), new MeshStandardMaterial({ color: '#2c2c30', roughness: 0.95, side: DoubleSide }), [0, 150, shot.wall]);
for (const { color = '#ffffff', power, size, at, to } of shot.lights) {
  const l = new RectAreaLight(color, power, ...size);
  l.position.set(...at);
  l.lookAt(...to);
  l.visibleToCameraRays = false;
  scene.add(l);
}
scene.background = new Color(shot.back ?? '#000000');

const camera = new PhysicalCamera(shot.fov, W / H, 0.5, 900);
camera.position.set(...shot.from);
camera.up.set(shot.roll ?? 0, 1, 0);
camera.lookAt(...shot.to);
camera.fStop = 1;
camera.apertureBlades = 0;
camera.focusDistance = shot.focus ? camera.position.distanceTo(new Vector3(...shot.focus)) : 60;
// `blur`: diámetro del lente en centímetros (el trazador lo espera en milésimas de unidad).
camera.bokehSize = (shot.blur ?? 1) * 1000;
if (shot.shift) camera.setViewOffset(W, H, -shot.shift[0] * W, shot.shift[1] * H, W, H);
camera.updateProjectionMatrix();

// --- Revelado -----------------------------------------------------------------------------------------
const renderer = new WebGPURenderer({ antialias: false });
renderer.setPixelRatio(1);
renderer.setSize(W, H);
renderer.toneMapping = NoToneMapping;
document.body.append(renderer.domElement);
await renderer.init();
const tracer = new WebGPUPathTracer(renderer);
Object.assign(tracer, { maxBounces: shot.bounces ?? 5, clampIndirect: 4, filterGlossyFactor: 0.5, maxSamples: SPP, renderToCanvas: false, dynamicLowRes: false, renderDelay: 0, fadeDuration: 0 });
scene.updateMatrixWorld(true);
const t0 = performance.now();
await tracer.setScene(scene, camera);
globalThis.log = () => ({ s: ((performance.now() - t0) / 1000).toFixed(1), complete: tracer.complete });
let frames = 0;
await new Promise((done, fail) => {
  const step = () => {
    try {
      tracer.renderSample();
      frames++;
      if (tracer.complete) return done();
      requestAnimationFrame(step);
    } catch (e) { fail(e); }
  };
  step();
});
const out = new RenderTarget(W, H, { type: HalfFloatType, depthBuffer: false, colorSpace: LinearSRGBColorSpace });
tracer.renderTo(out, { output: 'accumulated' });
const pixels = await renderer.readRenderTargetPixelsAsync(out, 0, 0, W, H);
await fetch(`/save?file=${ask.get('out') ?? `${lang}-${name}`}&w=${W}&h=${H}`, { method: 'POST', body: pixels.buffer });
globalThis.finished = { W, H, frames, length: pixels.length, kind: pixels.constructor.name, seconds: (performance.now() - t0) / 1000 };
