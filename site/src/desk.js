// La consola vista desde la página. Se arma y se dibuja en otro hilo: nada de eso frena el texto ni el scroll.
// De allá vuelve la cámara de cada cuadro, y con ella se sabe aquí, en el acto, qué control hay bajo el dedo.
import { CH, KNOBS, SLOT, STRIP_X, TOP, clamp } from './layout.js';

const font = new URL(['../fonts', 'archivo.woff2'].join('/'), import.meta.url).href; // src/ y assets/ quedan al lado de fonts/
let eye = null, w = 1, h = 1;

function inWorker(canvas, setup, seen, onlost, onstep) {
  return new Promise((done, fail) => {
    const worker = new Worker(new URL('./stage.worker.js', import.meta.url), { type: 'module' });
    const drop = (why) => { worker.terminate(); fail(new Error(why)); };
    worker.onerror = (e) => drop(e.message || 'no abrió el hilo');
    worker.onmessage = ({ data }) => {
      if ('view' in data) seen(data.view);
      else if (data.step) onstep();
      else if (data.ready) {
        worker.onerror = onlost;
        done((m) => worker.postMessage(m));
      } else drop(data.error);
    };
    const surface = canvas.transferControlToOffscreen();
    worker.postMessage({ ...setup, canvas: surface }, [surface]);
  });
}

/** Abre la consola. Devuelve el lienzo en uso y `tell`, que le manda los cambios. `onlost` avisa que dejó de dibujar; `onstep`, cada parte lista. */
export async function openDesk(canvas, names, onview, onlost, onstep) {
  const size = () => ({ w: (w = canvas.clientWidth), h: (h = canvas.clientHeight), dpr: devicePixelRatio });
  const seen = (view) => {
    if (!view) { onlost(); return; }
    eye = view;
    onview();
  };
  const setup = { names, font, size: size() };
  let tell = null;
  if (canvas.transferControlToOffscreen) {
    try {
      tell = await inWorker(canvas, setup, seen, onlost, onstep);
    } catch (e) {
      if (!document.createElement('canvas').getContext('webgl2', { failIfMajorPerformanceCaveat: true })) throw e; // tampoco podrá la página
      // Un lienzo entregado no se puede recuperar: se sigue con uno nuevo, dibujado desde la página.
      console.info('Consola en el hilo de la página:', e.message);
      const fresh = canvas.cloneNode();
      canvas.replaceWith(fresh);
      canvas = fresh;
    }
  }
  tell ??= await (await import('./stage.js')).stage({ ...setup, canvas }, seen, onstep);
  new ResizeObserver(() => { if (canvas.clientWidth) tell({ size: size() }); }).observe(canvas);
  return { canvas, tell };
}

// --- Cuentas de cámara --------------------------------------------------------------------------------
const through = (m, x, y, z) => {
  const k = 1 / (m[3] * x + m[7] * y + m[11] * z + m[15]);
  return [0, 1, 2].map((i) => (m[i] * x + m[i + 4] * y + m[i + 8] * z + m[i + 12]) * k);
};
/** Un punto de la consola, en píxeles de la pantalla. */
export function project(x, y, z) {
  const [a, b] = through(eye.to, x, y, z);
  return [(a * 0.5 + 0.5) * w, (0.5 - b * 0.5) * h];
}
/** El rayo que sale de la cámara por un punto de la pantalla. */
function ray(x, y) {
  const at = [(x / w) * 2 - 1, 1 - (y / h) * 2], from = through(eye.from, ...at, -1), end = through(eye.from, ...at, 1);
  return [from, end.map((v, i) => v - from[i])];
}
/** A qué distancia entra el rayo en una caja, o infinito si no la toca. */
function enters([from, dir], middle, half) {
  let a = 0, b = Infinity;
  for (let i = 0; i < 3; i++) {
    const p = (middle[i] - half[i] - from[i]) / dir[i], q = (middle[i] + half[i] - from[i]) / dir[i];
    a = Math.max(a, Math.min(p, q));
    b = Math.min(b, Math.max(p, q));
  }
  return a <= b ? a : Infinity;
}
/** Qué control hay bajo el puntero: { ch } (fader), { go } (tecla) o { knob }. */
export function pick(x, y, faders) {
  if (!eye) return null;
  const line = ray(x, y);
  const z = (ch) => SLOT[0] + (SLOT[1] - SLOT[0]) * faders[ch];
  const near = [
    ...CH.map((ch, i) => [{ ch }, [STRIP_X[i], TOP + 0.87, z(ch)], [1.13, 0.65, 1.22]]),
    ...CH.map((ch, i) => [{ ch }, [STRIP_X[i], TOP, z(ch)], [2, 0.02, 2]]), // y un margen alrededor, para el dedo
    ...CH.map((go, i) => [{ go }, [STRIP_X[i] + 0.3, TOP, -5.6], [1.48, 0.4, 1.13]]),
    ...KNOBS.map(([kx, kz], knob) => [{ knob }, [kx, TOP + 0.7, kz], [1.2, 0.67, 1.2]]),
  ].map(([o, middle, half]) => [o, enters(line, middle, half)]).sort((a, b) => a[1] - b[1])[0];
  return near[1] < Infinity ? near[0] : null;
}
/** Valor de fader (0–1) que corresponde a un punto de la pantalla. */
export function faderAt(x, y) {
  const [from, dir] = ray(x, y), k = (TOP + 1 - from[1]) / dir[1];
  return k > 0 ? clamp((from[2] + dir[2] * k - SLOT[0]) / (SLOT[1] - SLOT[0])) : null;
}
