// El taller: formas, micro-texturas y acabados con los que scene.js arma la consola.
import {
  BackSide, BoxGeometry, BufferAttribute, BufferGeometry, CanvasTexture, Color, DataTexture, LatheGeometry, LinearFilter,
  LinearMipmapLinearFilter, Mesh, MeshBasicMaterial, PlaneGeometry, RepeatWrapping, RGBAFormat, Scene, SRGBColorSpace, Vector2,
} from 'three';

// --- Formas -------------------------------------------------------------------------------------------
/** Rectángulo redondeado visto desde arriba. Empieza y termina en medio del lado derecho, donde la costura no se ve. */
export function outline(w, d, r, seg = 10) {
  const pts = [[w / 2, 0]], cx = w / 2 - r, cz = d / 2 - r;
  for (const [sx, sz, a0] of [[1, -1, 0], [-1, -1, 1], [-1, 1, 2], [1, 1, 3]]) for (let i = 0; i <= seg; i++) {
    const a = (a0 + i / seg) * Math.PI / 2;
    pts.push([sx * cx + r * Math.cos(a), sz * cz - r * Math.sin(a)]);
  }
  pts.push([w / 2, 0]);
  return pts;
}

/**
 * Levanta un rectángulo redondeado siguiendo un perfil de [entrada, altura], de abajo hacia arriba.
 * Un punto repetido deja una arista viva. `fit` estira la textura sobre toda la pieza.
 */
export function loft(w, d, r, profile, { seg = 10, fit = false } = {}) {
  const pos = [], uv = [], idx = [], n = outline(w, d, r, seg).length;
  profile.forEach(([inset, y], j) => {
    const step = (k) => { const a = profile[k], b = profile[k + 1]; return a && b && (a[0] !== b[0] || a[1] !== b[1]) ? [b[0] - a[0], b[1] - a[1]] : null; };
    const [di, dy] = step(j) ?? step(j - 1) ?? [1, 0];
    const wall = !fit && Math.abs(dy) > Math.abs(di);
    let run = 0, last = null;
    for (const [x, z] of outline(w - inset * 2, d - inset * 2, Math.max(r - inset, 0.01), seg)) {
      if (last) run += Math.hypot(x - last[0], z - last[1]);
      last = [x, z];
      pos.push(x, y, z);
      if (fit) uv.push(x / w + 0.5, 0.5 - z / d);
      else uv.push(wall ? run : x, wall ? y : -z);
    }
  });
  for (let j = 0; j < profile.length - 1; j++) for (let i = 0; i < n - 1; i++) {
    const a = j * n + i, b = a + 1, c = b + n, e = a + n;
    idx.push(a, b, c, a, c, e);
  }
  const mid = fit ? 0.5 : 0, top = (profile.length - 1) * n, low = pos.length / 3;
  pos.push(0, profile[0][1], 0, 0, profile.at(-1)[1], 0);
  uv.push(mid, mid, mid, mid);
  for (let i = 0; i < n - 1; i++) idx.push(low, i + 1, i, low + 1, top + i, top + i + 1);
  const g = new BufferGeometry();
  g.setAttribute('position', new BufferAttribute(new Float32Array(pos), 3));
  g.setAttribute('uv', new BufferAttribute(new Float32Array(uv), 2));
  g.setIndex(idx);
  g.computeVertexNormals();
  return g;
}

/** Pieza torneada: puntos [radio, altura] de abajo hacia arriba. Un punto repetido deja una arista viva. */
export const lathe = (points, seg = 64) => new LatheGeometry(points.map(([r, y]) => new Vector2(Math.max(r, 1e-4), y)), seg);

/** Moleteado: dientes verticales entre dos alturas. */
export function knurl(g, y0, y1, teeth, depth) {
  const p = g.attributes.position;
  for (let i = 0; i < p.count; i++) {
    const x = p.getX(i), y = p.getY(i), z = p.getZ(i);
    if (y < y0 - 1e-4 || y > y1 + 1e-4 || Math.hypot(x, z) < 0.3) continue;
    const c = Math.cos(Math.atan2(z, x) * teeth), k = 1 - depth * (0.5 - 0.5 * Math.sign(c) * Math.abs(c) ** 0.5);
    p.setXYZ(i, x * k, y, z * k);
  }
  g.computeVertexNormals();
  return g;
}

// --- Texturas -----------------------------------------------------------------------------------------
function tile(size, fill) {
  const data = new Uint8Array(size * size * 4);
  for (let y = 0, i = 0; y < size; y++) for (let x = 0; x < size; x++, i += 4) data.set(fill(x, y), i);
  const t = new DataTexture(data, size, size, RGBAFormat);
  t.wrapS = t.wrapT = RepeatWrapping;
  t.magFilter = LinearFilter;
  t.minFilter = LinearMipmapLinearFilter;
  t.generateMipmaps = true;
  t.anisotropy = 4;
  t.needsUpdate = true;
  return t;
}
/** Relieve que se repite sin costura, a partir de una altura h(u, v). */
function relief(size, strength, h) {
  const a = new Float32Array(size * size);
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) a[y * size + x] = h(x / size, y / size);
  const at = (x, y) => a[((y + size) % size) * size + ((x + size) % size)];
  return tile(size, (x, y) => {
    const dx = (at(x - 1, y) - at(x + 1, y)) * strength, dy = (at(x, y - 1) - at(x, y + 1)) * strength, l = 1 / Math.hypot(dx, dy, 1);
    return [(dx * l * 0.5 + 0.5) * 255, (dy * l * 0.5 + 0.5) * 255, (l * 0.5 + 0.5) * 255, 255];
  });
}
const lattice = Float32Array.from({ length: 4096 }, (_, i) => { const s = Math.sin(i * 127.1 + 11.7) * 43758.5453; return s - Math.floor(s); });
export function noise(u, v, cells) {
  const x = u * cells, y = v * cells, x0 = Math.floor(x), y0 = Math.floor(y), s = (t) => t * t * (3 - 2 * t);
  const at = (i, j) => lattice[(((j + cells) % cells) * cells + ((i + cells) % cells)) & 4095];
  const fx = s(x - x0), fy = s(y - y0);
  return (at(x0, y0) * (1 - fx) + at(x0 + 1, y0) * fx) * (1 - fy) + (at(x0, y0 + 1) * (1 - fx) + at(x0 + 1, y0 + 1) * fx) * fy;
}
/** Pintura en polvo: la piel de naranja fina de las carcasas de metal. */
export const powder = () => relief(256, 1.5, (u, v) => noise(u, v, 32) * 0.7 + noise(u, v, 64) * 0.5);
/** Funda trenzada de los cables. */
export const braid = () => relief(64, 2.4, (u, v) => {
  const a = (u + v) * 2, b = (u - v + 1) * 2, f = (t) => Math.sin(Math.PI * (t - Math.floor(t)));
  return (Math.floor(a) + Math.floor(b)) % 2 ? f(a) : f(b);
});
/** Malla de alambre del micrófono: relieve y color, con los huecos negros. */
export function wire() {
  const strand = (across, along, k) => {
    const p = 1 - ((across - (k ? 0.75 : 0.25)) / 0.155) ** 2;
    return p > 0 ? 0.35 + 0.4 * Math.sqrt(p) + 0.25 * Math.sin(along * Math.PI * 2) * (k ? -1 : 1) : 0;
  };
  const h = (u, v) => Math.max(strand(u, v, 0), strand(u, v, 1), strand(v, u, 1), strand(v, u, 0));
  const map = tile(64, (x, y) => { const c = h(x / 64, y / 64), l = c ? 70 + 150 * c : 5; return [l, l, l * 1.02, 255]; });
  map.colorSpace = SRGBColorSpace;
  return { map, normalMap: relief(64, 3, h) };
}
export function textCanvas(w, h) {
  const c = globalThis.document ? Object.assign(document.createElement('canvas'), { width: w, height: h }) : new OffscreenCanvas(w, h);
  return [c, c.getContext('2d')];
}
export function picture(canvas) {
  const t = new CanvasTexture(canvas);
  t.colorSpace = SRGBColorSpace;
  t.anisotropy = 8;
  return t;
}
/** Mancha difusa: la sombra de contacto que ninguna luz direccional da. Se dibuja fuera del lienzo; solo queda su sombra. */
export function smudge(g, x, y, w, h, r, blur, alpha) {
  g.save();
  g.shadowColor = `rgba(20,16,12,${alpha})`;
  g.shadowBlur = blur;
  g.shadowOffsetX = 9000;
  g.fillStyle = '#000';
  g.beginPath();
  g.roundRect(x - w / 2 - 9000, y - h / 2, w, h, r);
  g.fill();
  g.restore();
}

// --- Luz ----------------------------------------------------------------------------------------------
/** Estudio de foto de producto: cuarto gris, una caja de luz grande, una tira lateral y un contraluz. */
export function studio() {
  const room = new Scene();
  const light = (v, w, h, x, y, z) => {
    const m = new Mesh(new PlaneGeometry(w, h), new MeshBasicMaterial({ color: new Color(v, v, v) }));
    m.position.set(x, y, z);
    m.lookAt(0, 0, 0);
    room.add(m);
  };
  const wall = (v) => new MeshBasicMaterial({ color: new Color(v, v, v), side: BackSide });
  // Paredes +x, −x, techo, piso, +z, −z.
  room.add(new Mesh(new BoxGeometry(40, 24, 40), [wall(0.34), wall(0.44), wall(0.62), wall(0.6), wall(0.4), wall(0.3)]));
  light(8.5, 15, 10, -9, 10.5, 3);
  light(5, 3, 15, 17, 5, 5);
  light(4.2, 18, 3, 2, 7, -17);
  light(0.05, 7, 9, 9, 4, 15); // bandera negra: da contraste a los metales
  return room;
}

/** Color del fondo de la página. Tiñe lo que mira hacia el piso, como en una foto sobre papel de color. */
export const sky = { value: new Color('#34d399') };

/** Acabado común: se oscurece donde las piezas se tocan y recoge el color del piso. `lamp` agrega los LED. */
export function finish(material, lamp) {
  if (lamp) material.defines = { ...material.defines, USE_UV: '' };
  material.onBeforeCompile = (sh) => {
    Object.assign(sh.uniforms, { uSky: sky }, lamp);
    sh.vertexShader = sh.vertexShader
      .replace('#include <common>', '#include <common>\nvarying vec3 vAt;')
      .replace('#include <project_vertex>', /* glsl */ `#include <project_vertex>
        vec4 at4 = vec4(transformed, 1.);
        #ifdef USE_INSTANCING
          at4 = instanceMatrix * at4;
        #endif
        vAt = (modelMatrix * at4).xyz;`);
    sh.fragmentShader = sh.fragmentShader
      .replace('#include <common>', `#include <common>\nvarying vec3 vAt; uniform vec3 uSky;${lamp ? ' uniform vec3 uLamp; uniform float uLevel;' : ''}`)
      .replace('#include <emissivemap_fragment>', `#include <emissivemap_fragment>${lamp ? /* glsl */ `
        float ledN = vUv.y * 20., ledI = floor(ledN);
        vec2 ledQ = abs(vec2((vUv.x - .5) * .74, (fract(ledN) - .5) * .505)) - vec2(.23, .15);
        float ledD = length(max(ledQ, 0.)) + min(max(ledQ.x, ledQ.y), 0.) - .035, ledW = fwidth(ledD);
        float ledOn = step(ledI + .5, uLevel * 20.), ledCore = 1. - smoothstep(-ledW, ledW, ledD);
        vec3 ledC = ledI > 16.5 ? vec3(.95, .06, .05) : uLamp;
        totalEmissiveRadiance += ledOn * ledC * (ledCore * .95 + .22 * exp(-max(ledD, 0.) * 11.)) + (1. - ledOn) * ledCore * vec3(.022);` : ''}`)
      .replace('#include <aomap_fragment>', /* glsl */ `#include <aomap_fragment>
        vec3 upN = inverseTransformDirection(geometryNormal, viewMatrix);
        vec3 refl = inverseTransformDirection(reflect(-geometryViewDir, geometryNormal), viewMatrix);
        bool lid = abs(vAt.x) < 14.08 && abs(vAt.z) < 9.58;
        float occ = lid && vAt.y > 2.99 ? mix(.3, 1., smoothstep(-.05, .6, vAt.y - 3.)) : lid && vAt.y > 2. ? .22 : mix(.35, 1., smoothstep(0., 1.7, vAt.y));
        occ = mix(occ, 1., smoothstep(.2, .95, upN.y));
        reflectedLight.indirectDiffuse *= occ;
        reflectedLight.indirectSpecular *= occ;
        reflectedLight.directDiffuse *= mix(.7, 1., occ);
        // Lo que mira hacia abajo ve el papel del fondo; lo que está sobre la tapa, ve la tapa.
        vec3 below = lid && vAt.y > 2.99 ? mix(vec3(.62, .6, .56), uSky, smoothstep(2., 9., vAt.y - 3.)) : uSky;
        reflectedLight.indirectDiffuse += diffuseColor.rgb * (1. - metalnessFactor) * below * occ * .42 * pow(.5 - .5 * upN.y, 1.5);
        reflectedLight.indirectSpecular *= mix(vec3(1.), below * 1.4 + .06, smoothstep(.45, -.75, refl.y));
        // La caja de luz está a la izquierda: la luz cae hacia el otro lado.
        float fall = mix(1.06, .8, smoothstep(-15., 19., vAt.x * .81 - vAt.z * .59));
        reflectedLight.directDiffuse *= fall;
        reflectedLight.indirectDiffuse *= fall;`);
  };
  material.customProgramCacheKey = () => (lamp ? 'lamp' : 'finish');
  return material;
}
