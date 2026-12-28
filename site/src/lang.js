// Cambio de idioma sin recargar: la consola sigue viva, nadie se mueve de lugar y lo que está a la vista
// cambia palabra por palabra, en una ola que baja por la pantalla. El resto cambia de una vez.
// Las dos páginas salen de src/template.html, así que sus árboles coinciden etiqueta por etiqueta.
const ATTRS = ['lang', 'hreflang', 'href', 'aria-label', 'title'];
const OWN = 'script, canvas, output, [data-talk], .sent'; // lo que escribe main.js, lo traduce main.js
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const split = (t) => t.trim().split(/[ \n]+/); // el espacio duro queda dentro de la palabra: «23 MB»
let settle = null;

/** Los hijos alternados: texto, etiqueta, texto… Donde un idioma no lleva palabras queda un texto vacío. */
function slots(el) {
  const out = [];
  let text = null;
  for (const n of [...el.childNodes]) {
    if (n.nodeType === 3) { text = n; continue; }
    if (n.nodeType !== 1) continue;
    if (!text) n.before((text = el.ownerDocument.createTextNode('')));
    out.push(text, n);
    text = null;
  }
  if (!text) el.append((text = el.ownerDocument.createTextNode('')));
  return [...out, text];
}

/** La foto en el otro idioma entra encima de la anterior y recién entonces se quita la vieja. */
async function swapPhoto(figure, next, still) {
  const picture = document.importNode(next.querySelector('picture'), true), img = picture.querySelector('img');
  const box = figure.getBoundingClientRect();
  if (still || box.bottom < 0 || box.top > innerHeight) { figure.replaceChildren(picture); return; }
  picture.className = 'over';
  picture.style.opacity = 0;
  figure.append(picture);
  img.loading = 'eager';
  await img.decode().catch(() => {});
  picture.style.opacity = '';
  await picture.animate({ opacity: [0, 1] }, { duration: 900, easing: 'ease-in-out' }).finished.catch(() => {});
  while (picture.previousSibling) picture.previousSibling.remove();
  picture.className = '';
}

export function translate(doc, still) {
  settle?.(); // un segundo clic no espera a que termine la ola anterior
  const changes = [], photos = [];
  const walk = (a, b) => {
    if (a.matches(OWN)) return;
    if (a.matches('.photo')) { photos.push([a, b]); return; }
    for (const k of ATTRS) if (b.hasAttribute(k) && a.getAttribute(k) !== b.getAttribute(k)) a.setAttribute(k, b.getAttribute(k));
    const A = slots(a), B = slots(b);
    if (A.length !== B.length) throw new Error(`No coinciden: ${a.outerHTML.slice(0, 80)}`);
    A.forEach((n, i) => {
      if (n.nodeType === 1) walk(n, B[i]);
      else if (n.data !== B[i].data && (n.data.trim() || B[i].data.trim())) changes.push({ node: n, to: B[i].data });
    });
  };
  walk(document.body, doc.body);
  document.documentElement.lang = doc.documentElement.lang;
  document.title = doc.title;
  document.querySelector('meta[name=description]').content = doc.querySelector('meta[name=description]').content;
  for (const [a, b] of photos) swapPhoto(a, b, still);

  // Primero se mide todo y después se escribe: al revés, cada palabra obligaría a recalcular la página.
  const range = document.createRange();
  for (const c of changes) {
    range.selectNodeContents(c.node.data ? c.node : c.node.parentNode);
    const r = range.getBoundingClientRect();
    c.seen = !still && r.width > 0 && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth;
    c.at = 380 * clamp(r.top / innerHeight, 0, 1) + 160 * clamp(r.left / innerWidth, 0, 1);
  }
  // Lo de arriba puede cambiar de alto: el bloque que se está leyendo se queda donde estaba.
  const blocks = document.querySelectorAll('main > section, .app > *, .more > div, .steps > *, .steps li, .end > div > *');
  const anchor = [...blocks].findLast((x) => x.getBoundingClientRect().top <= innerHeight * 0.3);
  const holding = (write) => {
    const was = anchor?.getBoundingClientRect().top;
    write();
    const moved = anchor ? anchor.getBoundingClientRect().top - was : 0;
    if (Math.abs(moved) > 0.5) scrollBy({ top: moved, behavior: 'instant' });
  };

  const steps = [], ends = [];
  holding(() => {
    for (const { node, to, seen, at } of changes) {
      if (!seen) { node.data = to; continue; }
      const now = split(node.data), then = split(to), n = Math.max(now.length, then.length);
      const word = (w, k) => (w ? (k ? ' ' : '') + w : '');
      const box = document.createElement('x-line');
      const words = Array.from({ length: n }, (_, k) => { const w = document.createElement('x-word'); w.textContent = word(now[k], k); return w; });
      const edge = (re) => (re.test(node.data) || re.test(to) ? ' ' : '');
      box.append(edge(/^\s/), ...words, edge(/\s$/));
      node.replaceWith(box);
      const pace = clamp(950 / n, 18, 95); // un párrafo largo tarda lo mismo que uno corto
      words.forEach((w, k) => {
        if (now[k] !== then[k]) steps.push({ t: at + k * pace, run: () => { w.textContent = word(then[k], k); w.className = 'fresh'; } });
      });
      ends.push(() => { node.data = to; box.replaceWith(node); });
    }
  });
  if (!ends.length) return;

  steps.sort((x, y) => x.t - y.t);
  document.documentElement.classList.add('turning');
  const start = performance.now(), end = (steps.at(-1)?.t ?? 0) + 520;
  let raf = 0, i = 0;
  settle = () => {
    settle = null;
    cancelAnimationFrame(raf);
    holding(() => ends.forEach((f) => f()));
    document.documentElement.classList.remove('turning');
  };
  const frame = (now) => {
    const due = [];
    while (i < steps.length && steps[i].t <= now - start) due.push(steps[i++]);
    if (due.length) holding(() => due.forEach((s) => s.run()));
    if (now - start > end) settle?.();
    else raf = requestAnimationFrame(frame);
  };
  raf = requestAnimationFrame(frame);
}
