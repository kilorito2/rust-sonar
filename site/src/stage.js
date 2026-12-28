// El escenario: dibuja la consola cuando hay algo nuevo que mostrar, y se queda quieto cuando no.
// Corre en su propio hilo (stage.worker.js). Donde el navegador no puede, el mismo código corre en la página.
import { COLORS } from './layout.js';
import { createScene } from './scene.js';

/** La pantalla de la consola. `d` trae solo uno: la curva del ecualizador, la atenuación o la onda del micrófono. */
function paintScreen(g, w, h, d) {
  g.fillStyle = '#0c0c0e';
  g.fillRect(0, 0, w, h);
  g.font = '650 40px Archivo';
  g.textAlign = 'left';
  const label = (t, c) => { g.fillStyle = c; g.fillText(t, 34, 62); };
  if (d.bars) {
    label(d.label, COLORS.mic);
    const step = w / d.bars.length;
    d.bars.forEach(([voice, fan], i) => {
      g.fillStyle = '#77777d';
      g.fillRect(i * step + 2, 270 - (voice + fan) / 2, step * 0.55, Math.max(4, voice + fan));
      g.fillStyle = COLORS.mic;
      if (voice > 3) g.fillRect(i * step + 2, 270 - voice / 2, step * 0.55, voice);
    });
  } else if (d.curve) {
    label('EQ', COLORS.media);
    g.strokeStyle = '#29292e';
    g.lineWidth = 3;
    g.beginPath();
    for (const x of [0.233, 0.566, 0.9]) { g.moveTo(x * w, 90); g.lineTo(x * w, h); }
    g.moveTo(0, 280);
    g.lineTo(w, 280);
    g.stroke();
    g.beginPath();
    d.curve.forEach((v, i) => g.lineTo((i / (d.curve.length - 1)) * w, 280 - v * 165));
    g.strokeStyle = COLORS.media;
    g.lineWidth = 9;
    g.lineJoin = 'round';
    g.stroke();
    g.lineTo(w, 280);
    g.lineTo(0, 280);
    g.globalAlpha = 0.2;
    g.fillStyle = COLORS.media;
    g.fill();
    g.globalAlpha = 1;
  } else {
    label(d.label, COLORS.game);
    g.font = '750 190px Archivo';
    g.fillStyle = '#fff';
    g.fillText(`${d.db ? '−' : ''}${d.db} dB`, 28, 300);
    g.fillStyle = d.db ? COLORS.chat : '#3a3a40';
    g.fillRect(34, 372, 652, 22);
  }
}

/** La serigrafía usa la letra de la página. En otro hilo hay que cargarla aparte (sale de la caché). */
async function letters(url) {
  if (self.document) return document.fonts.load('700 50px Archivo');
  const face = new FontFace('Archivo', `url(${url})`, { weight: '100 900', stretch: '62% 125%' });
  return self.fonts.add(await face.load());
}
const onFrame = self.requestAnimationFrame?.bind(self) ?? ((f) => setTimeout(() => f(performance.now()), 16));

/**
 * Arma la consola y devuelve la función que recibe los cambios. `show` recibe la cámara de cada cuadro, o nada si se perdió la placa de video.
 * `step` avisa cada parte terminada, cinco en total: placa de video, luces, modelo, serigrafía y materiales.
 */
export async function stage({ canvas, names, font, size }, show, step) {
  const loaded = letters(font).catch((e) => console.info('Sin letra propia:', e.message));
  const scene = createScene(canvas, names, step);
  scene.resize(size);
  step();
  await loaded;
  await scene.ready();
  step();
  let state = null, queued = false, moving = false, lost = false;
  const draw = (now) => {
    if (!state || lost) return;
    moving = scene.draw(state, now, moving);
    show(scene.view());
    if (moving) next();
  };
  const next = () => {
    if (queued) return;
    queued = true;
    onFrame((now) => { queued = false; draw(now); });
  };
  canvas.addEventListener('webglcontextlost', () => { lost = true; show(null); });
  canvas.addEventListener('webglcontextrestored', () => { lost = false; scene.light(); next(); });
  return (m) => {
    if (m.names) scene.rename(m.names);
    if (m.point) scene.point(...m.point);
    if (m.screen) scene.paint((g, w, h) => paintScreen(g, w, h, m.screen));
    if (m.state) state = m.state;
    if (m.size) { scene.resize(m.size); draw(performance.now()); } // en el acto: cambiar el tamaño borra el lienzo
    else next();
  };
}
