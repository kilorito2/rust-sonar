// La consola en 3D. Todo es geometría hecha aquí: no se descarga ningún modelo.
// Unidades: centímetros, más o menos. La tapa mira hacia +Y y el frente hacia +Z.
import {
  BoxGeometry, BufferAttribute, BufferGeometry, CatmullRomCurve3, Color, CylinderGeometry, DirectionalLight, DynamicDrawUsage,
  ExtrudeGeometry, Group, HemisphereLight, InstancedMesh, LinearFilter, MathUtils, Matrix4, Mesh, MeshBasicMaterial, MeshPhysicalMaterial,
  MeshStandardMaterial, NeutralToneMapping, Path, PCFShadowMap, PerspectiveCamera, PlaneGeometry, PMREMGenerator, Points,
  Quaternion, Scene, ShaderMaterial, ShadowMaterial, Shape, SRGBColorSpace, TubeGeometry, Vector2, Vector3, WebGLRenderer,
} from 'three';
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js';
import { mergeGeometries, toCreasedNormals } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import { CH, COLORS, CUBE, KNOBS, SLOT, STRIP_X, TOP, clamp, damp, smooth } from './layout.js';
import { braid, finish, knurl, lathe, loft, outline, picture, powder, sky, smudge, studio, textCanvas, wire } from './parts.js';

const LED = 1.72; // x del medidor respecto a su canal
const PILE = 275, OURS = 5;

/**
 * Paradas de la cámara: desde dónde mira, a qué, y a qué lado de la pantalla queda lo que mira.
 * `tall`: en vertical, dónde cae dentro del hueco que deja el texto (x desde el centro, y de 0 a 1), el
 * acercamiento y el alto de hueco para el que se compuso, con 390 px de ancho.
 * `low`: en pantallas bajas, lo que cambia respecto de `shift` y `zoom`.
 */
const STOPS = {
  game: { from: [-8, 33, 32], to: [0, 0, 0], shift: [0.2, -0.22], zoom: 0.84, tall: [0.02, 0.477, 0.78, 287], low: [0.27, -0.17, 0.74] },
  chat: { from: [-19, 16, 24], to: [-5, 2, 0], shift: [0.27, -0.04], zoom: 0.84, tall: [0.06, 0.512, 0.8, 450], low: [0.34, -0.05, 0.76] },
  media: { from: [21, 25, 20], to: [8.6, 2, 0], shift: [-0.24, -0.02], zoom: 0.96, tall: [-0.02, 0.634, 0.74, 404], low: [-0.31, -0.03, 0.84] },
  mic: { from: [25, 13, 21], to: [6.4, 11.4, -5], shift: [0.22, 0], zoom: 1, tall: [0, 0.431, 1, 475], low: [0.33, -0.2, 0.86] },
  aux: { from: [-14, 20, 66], to: [8, 8, 0], shift: [0.03, -0.12], zoom: 1.02, tall: [0, 0.518, 0.76, 490], low: [0.22, -0.1, 0.62] },
  install: { from: [-15, 27, -36], to: [0, 0, -6], shift: [0.35, 0.02], zoom: 0.78, tall: [0.02, 0.735, 0.68, 318], low: [0.44, 0.05, 0.72] },
};
const ORDER = Object.keys(STOPS);

/** `step` avisa que terminó una parte de la carga: placa de video, luces y, en `ready`, serigrafía. */
export function createScene(canvas, names, step = () => {}) {
  // Dibujada por software iría a tirones: ahí falla a propósito y queda la página en columnas.
  const renderer = new WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: 'high-performance', failIfMajorPerformanceCaveat: true });
  step();
  renderer.debug.checkShaderErrors = import.meta.env.DEV; // comprobarlos obliga a esperar a la placa
  renderer.toneMapping = NeutralToneMapping;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = PCFShadowMap;
  renderer.shadowMap.autoUpdate = false; // se rehace solo cuando algo se mueve, no con la cámara
  const scene = new Scene();
  const camera = new PerspectiveCamera(28, 1, 5, 600);
  scene.environmentIntensity = 0.62;
  /** Los reflejos y las sombras viven solo en la placa de video: si se reinicia, hay que hacerlos otra vez. */
  function light() {
    const pmrem = new PMREMGenerator(renderer);
    scene.environment = pmrem.fromScene(studio(), 0.015).texture;
    pmrem.dispose();
    renderer.shadowMap.needsUpdate = true;
  }
  light();
  step();

  const sun = new DirectionalLight('#fff4e6', 2.5);
  sun.position.set(-22, 40, 16);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  Object.assign(sun.shadow.camera, { left: -36, right: 44, top: 40, bottom: -34, near: 5, far: 110 });
  sun.shadow.radius = 3;
  sun.shadow.normalBias = 0.05;
  scene.add(sun, new HemisphereLight('#ffffff', '#8d8d8d', 0.25));

  const m4 = new Matrix4(), q = new Quaternion(), zAxis = new Vector3(0, 0, 1);
  const flat = (geometry, material, x, y, z) => {
    const m = new Mesh(geometry.rotateX(-Math.PI / 2), material);
    m.position.set(x, y, z);
    scene.add(m);
    return m;
  };
  const floor = flat(new PlaneGeometry(400, 400), new ShadowMaterial({ opacity: 0.42 }), 0, 0, 0);
  floor.receiveShadow = true;
  // Sombras de contacto: una bajo la consola y una que viaja con cada fader.
  const soft = (w, h, draw) => {
    const [c, g] = textCanvas(w, h);
    draw(g);
    return new MeshBasicMaterial({ map: picture(c), transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2 });
  };
  const under = flat(new PlaneGeometry(48, 39), soft(480, 390, (g) => {
    smudge(g, 240, 195, 290, 200, 20, 90, 0.5);
    smudge(g, 240, 195, 286, 196, 20, 26, 0.7);
  }), 0, 0.02, 0);
  under.material.opacity = 0.75;

  const solid = (geometry, material, x = 0, y = 0, z = 0, parent = scene) => {
    const m = new Mesh(geometry, material);
    m.position.set(x, y, z);
    m.castShadow = m.receiveShadow = true;
    parent.add(m);
    return m;
  };
  const make = (o) => finish(new MeshStandardMaterial(o));
  const grain = powder();
  grain.repeat.set(0.4, 0.4);
  const paint = { color: '#ebe8e1', roughness: 0.5, normalMap: grain, normalScale: new Vector2(0.13, 0.13) };
  const shell = make(paint);
  const tray = make({ ...paint, color: '#2a2a2d', roughness: 0.55 });
  const ink = make({ color: '#161618', roughness: 0.4 });
  const rubber = make({ color: '#121213', roughness: 0.82 });
  const hole = make({ color: '#060607', roughness: 0.95 });
  const metal = make({ color: '#b9babd', roughness: 0.27, metalness: 1 });
  const turned = finish(new MeshPhysicalMaterial({ color: '#cfd0d3', roughness: 0.34, metalness: 1, anisotropy: 0.85 }));
  const tint = (c) => make({ color: c, roughness: 0.36 });

  // --- Cuerpo: bandeja oscura, junta, y carcasa con la tapa encajada ----------------------------------
  solid(loft(29.5, 20.5, 2, [[1.1, 0.42], [0.4, 0.48], [0.12, 0.7], [0, 1.05], [0, 1.44], [0.05, 1.5], [0.05, 1.5], [0.5, 1.5]]), tray);
  solid(loft(28.8, 19.8, 1.7, [[0, 1.45], [0, 1.7]]), hole);
  solid(loft(30, 21, 2.2, [
    [0.6, 1.6], [0.08, 1.6], [0.02, 1.63], [0, 1.7], [0, 2.5], [0.03, 2.68], [0.12, 2.85], [0.26, 2.97], [0.44, 3.02], [0.44, 3.02],
    [0.88, 3.02], [0.88, 3.02], [0.92, 2.99], [0.93, 2.95], [0.93, 2.95], [0.93, 2.5],
  ], { seg: 14 }), shell);
  solid(new BoxGeometry(28.1, 0.05, 19.1), hole, 0, 2.55, 0);
  const foot = lathe([[0, 0], [1.05, 0], [1.15, 0.08], [1.2, 0.5], [0, 0.5]], 40);
  for (const x of [-12, 12]) for (const z of [-7.6, 7.6]) solid(foot, rubber, x, 0, z);

  // La tapa es una plancha con los huecos cortados de verdad: por ellos se ve el fondo.
  const cut = (w, d, r, x, z, Type = Path, seg = 6) => {
    const p = new Type();
    let last = [];
    outline(w, d, r, seg).slice(0, -1).forEach(([a, b], i) => {
      if (i && Math.hypot(a - last[0], b - last[1]) < 1e-4) return;
      p[i ? 'lineTo' : 'moveTo'](a + x, -(b + z));
      last = [a, b];
    });
    return p;
  };
  const midZ = (SLOT[0] + SLOT[1]) / 2, slotLen = SLOT[0] - SLOT[1] + 2.2;
  const CORNERS = [[-13.2, -8.7], [13.2, -8.7], [-13.2, 8.7], [13.2, 8.7]];
  const face = cut(28.06, 19.06, 1.24, 0, 0, Shape, 12);
  for (const x of STRIP_X) face.holes.push(cut(0.5, slotLen, 0.25, x, midZ), cut(0.78, 10.16, 0.1, x + LED, midZ, Path, 3), cut(3.14, 2.44, 0.5, x + 0.3, -5.6, Path, 8));
  for (const [x, z] of CORNERS) face.holes.push(cut(0.8, 0.8, 0.399, x, z));
  const lidGeo = new ExtrudeGeometry(face, { depth: 0.3, bevelSize: 0.045, bevelThickness: 0.045, bevelOffset: -0.045, bevelSegments: 2 });
  lidGeo.rotateX(-Math.PI / 2).translate(0, TOP - 0.345, 0);
  const [printC, print] = textCanvas(2256, 1536);
  const printTex = picture(printC);
  printTex.repeat.set(1 / 28.2, 1 / 19.2);
  printTex.offset.set(0.5, 0.5);
  solid(lidGeo, make({ ...paint, color: '#ffffff', map: printTex }));

  // Tornillos Allen, en su avellanado.
  const hex = new Shape().absarc(0, 0, 0.27, 0, Math.PI * 2), socket = new Path();
  for (let i = 0; i < 6; i++) socket[i ? 'lineTo' : 'moveTo'](Math.cos(i * Math.PI / 3) * 0.14, Math.sin(i * Math.PI / 3) * 0.14);
  hex.holes.push(socket);
  const screw = new ExtrudeGeometry(hex, { depth: 0.16, bevelSize: 0.05, bevelThickness: 0.05, bevelOffset: 0, bevelSegments: 3, curveSegments: 20 }).rotateX(-Math.PI / 2);
  CORNERS.forEach(([x, z], i) => {
    const s = solid(screw, metal, x, TOP - 0.26, z);
    s.rotation.y = i * 1.3;
    solid(new CylinderGeometry(0.2, 0.2, 0.02, 12), hole, x, TOP - 0.16, z);
  });

  // Pintura y serigrafía de la tapa, con la sombra de contacto de cada pieza ya puesta.
  const px = (v) => (v / 28.2 + 0.5) * 2256, pz = (v) => (v / 19.2 + 0.5) * 1536, S = 80;
  const NAME = [300, 64], nameAt = (i) => [Math.round(px(STRIP_X[i])) - 150, Math.round(pz(9.02)) - 46];
  const drawName = (i) => {
    print.fillStyle = paint.color;
    print.fillRect(...nameAt(i), ...NAME);
    print.fillStyle = '#1b1b1e';
    print.textAlign = 'center';
    print.font = '700 52px Archivo';
    print.fillText(names[CH[i]], px(STRIP_X[i]), pz(9.02));
  };
  const drawPrint = () => {
    print.fillStyle = paint.color;
    print.fillRect(0, 0, 2256, 1536);
    const shade = (x, z, w, d, r, blur, alpha) => smudge(print, px(x), pz(z), w * S, d * S, r * S, blur * S, alpha);
    shade(9.5, -5.6, 7.9, 5.7, 0.55, 1.5, 0.42);
    shade(9.5, -5.6, 7.9, 5.7, 0.55, 0.3, 0.5);
    for (const [x, z] of KNOBS) { shade(x, z, 2.8, 2.8, 1.4, 1.3, 0.5); shade(x, z, 2.8, 2.8, 1.4, 0.3, 0.6); }
    shade(4.4, -8.4, 2, 2, 1, 1.1, 0.5);
    shade(4.4, -8.4, 2, 2, 1, 0.25, 0.6);
    for (const x of STRIP_X) shade(x + 0.3, -5.6, 3.1, 2.4, 0.5, 0.7, 0.4);
    print.fillStyle = print.strokeStyle = '#1b1b1e';
    print.textAlign = 'center';
    STRIP_X.forEach((x, i) => {
      drawName(i);
      print.font = '600 25px Archivo';
      for (let t = 0; t <= 10; t++) {
        const z = MathUtils.lerp(SLOT[0], SLOT[1], t / 10), w = t % 5 ? 0.28 : 0.5;
        print.fillRect(px(x - 1.35 - w), pz(z) - 2, w * S, 4);
        if (t % 5 === 0) print.fillText(t, px(x - 2.09), pz(z) + 9);
      }
    });
    print.font = '600 38px Archivo';
    ['80', '400', '2k', '8k'].forEach((t, i) => print.fillText(t, px(KNOBS[i][0]), pz(KNOBS[i][1] + 2.42)));
    print.lineWidth = 4;
    for (const [x, z] of KNOBS) for (let a = -5; a <= 5; a++) {
      const r = (a / 5) * 2.4 - Math.PI / 2, c = Math.cos(r), s = Math.sin(r), far = a % 5 ? 1.76 : 1.86;
      print.beginPath();
      print.moveTo(px(x) + c * 1.58 * S, pz(z) + s * 1.58 * S);
      print.lineTo(px(x) + c * far * S, pz(z) + s * far * S);
      print.stroke();
    }
    // Logo: anillo y tres barras.
    const lx = px(-12.1), lz = pz(-8.35), k = 0.82;
    print.lineWidth = 6 * k;
    print.lineCap = 'round';
    print.beginPath();
    print.arc(lx, lz, 28 * k, 0, 7);
    for (const [x, h] of [[-11, 7], [0, 14], [11, 10]]) { print.moveTo(lx + x * k, lz - h * k); print.lineTo(lx + x * k, lz + h * k); }
    print.stroke();
    print.textAlign = 'left';
    print.font = '750 46px Archivo';
    print.fillText('Rust Sonar', lx + 40, lz + 16);
    printTex.needsUpdate = true;
  };

  // --- Canales --------------------------------------------------------------------------------------
  // Perfil del fader: costados con estrías para el dedo, cuna arriba y una ranura para la línea blanca.
  const half = [[1.22, 0], [1.22, 0.1]];
  for (let i = 0; i < 4; i++) { const y = 0.2 + i * 0.24, z = 1.2 - y * 0.2; half.push([z, y], [z, y + 0.13], [z - 0.075, y + 0.155], [z - 0.075, y + 0.215]); }
  half.push([0.93, 1.2], [0.87, 1.28], [0.76, 1.3]);
  for (let i = 1; i <= 7; i++) half.push([0.76 - 0.62 * (i / 7), 1.3 - 0.34 * Math.sin((i / 7) * Math.PI / 2)]);
  half.push([0.11, 0.96], [0.11, 0.9]);
  const capShape = new Shape([...half, ...half.map(([z, y]) => [-z, y]).reverse()].map(([z, y]) => new Vector2(z, y)));
  const capGeo = toCreasedNormals(new ExtrudeGeometry(capShape, { depth: 2.16, bevelSize: 0.035, bevelThickness: 0.05, bevelOffset: -0.035, bevelSegments: 2 }), 0.9);
  capGeo.translate(0, 0, -1.08).rotateY(Math.PI / 2);
  const white = make({ color: '#ffffff', roughness: 0.4 });
  const blob = soft(128, 128, (g) => smudge(g, 64, 64, 66, 62, 12, 34, 0.85));
  blob.opacity = 0.7;
  const keyGeo = loft(2.98, 2.28, 0.42, [[0.12, -0.4], [0, -0.34], [0, 0.22], [0.025, 0.32], [0.08, 0.385], [0.17, 0.41], [0.3, 0.405], [0.55, 0.38], [0.85, 0.36], [1.05, 0.355]], { seg: 8, fit: true });
  // Un dibujo por tecla: mando, globo de chat, nota y campana.
  const icons = {
    game: (g) => { g.beginPath(); g.roundRect(-46, -26, 92, 54, 27); g.stroke(); g.beginPath(); g.moveTo(-24, -10); g.lineTo(-24, 12); g.moveTo(-35, 1); g.lineTo(-13, 1); g.stroke(); g.beginPath(); g.arc(18, 8, 5, 0, 7); g.arc(32, -7, 5, 0, 7); g.fill(); },
    chat: (g) => { g.beginPath(); g.roundRect(-42, -34, 84, 56, 16); g.stroke(); g.beginPath(); g.moveTo(-20, 22); g.lineTo(-20, 40); g.lineTo(0, 22); g.fill(); g.stroke(); },
    media: (g) => { g.beginPath(); g.moveTo(-14, 24); g.lineTo(-14, -30); g.lineTo(28, -38); g.lineTo(28, 14); g.stroke(); g.beginPath(); g.ellipse(-25, 26, 13, 10, -0.3, 0, 7); g.ellipse(17, 17, 13, 10, -0.3, 0, 7); g.fill(); },
    aux: (g) => { g.beginPath(); g.moveTo(-32, 20); g.quadraticCurveTo(-22, 10, -22, -8); g.bezierCurveTo(-22, -42, 22, -42, 22, -8); g.quadraticCurveTo(22, 10, 32, 20); g.closePath(); g.stroke(); g.beginPath(); g.arc(0, 30, 9, 0, Math.PI); g.fill(); },
  };
  const faders = {}, keys = {}, lamps = {};
  STRIP_X.forEach((x, i) => {
    const ch = CH[i], cap = new Group();
    cap.position.set(x, TOP + 0.22, 0);
    solid(capGeo, tint(COLORS[ch]), 0, 0, 0, cap);
    solid(new BoxGeometry(2.24, 0.06, 0.2), white, 0, 0.925, 0, cap);
    solid(new BoxGeometry(0.2, 0.7, 1), metal, 0, -0.3, 0, cap);
    const drop = new Mesh(new PlaneGeometry(4, 4).rotateX(-Math.PI / 2), blob);
    drop.position.y = -0.205;
    cap.add(drop);
    scene.add(cap);
    faders[ch] = cap;

    const [kc, kg] = textCanvas(300, 230);
    kg.fillStyle = COLORS[ch];
    kg.fillRect(0, 0, 300, 230);
    kg.translate(150, 115);
    kg.fillStyle = kg.strokeStyle = '#fff';
    kg.lineWidth = 7;
    kg.lineJoin = kg.lineCap = 'round';
    icons[ch](kg);
    const key = (keys[ch] = solid(keyGeo, make({ map: picture(kc), roughness: 0.38 }), x + 0.3, TOP, -5.6));
    key.userData.go = ch;

    lamps[ch] = { uLamp: { value: new Color(COLORS[ch]) }, uLevel: { value: 0 } };
    flat(new PlaneGeometry(0.74, 10.1), finish(new MeshStandardMaterial({ color: '#070708', roughness: 0.2 }), lamps[ch]), x + LED, TOP - 0.05, midZ).receiveShadow = true;
  });

  // --- Pantalla y perillas --------------------------------------------------------------------------
  solid(loft(7.8, 5.6, 0.55, [[0, -0.1], [0, 0.16], [0.03, 0.23], [0.1, 0.27], [0.1, 0.27], [0.19, 0.27], [0.19, 0.27], [0.21, 0.235], [0.21, 0.235]]), ink, 9.5, TOP, -5.6);
  const [screenC, g] = textCanvas(720, 480);
  const screenTex = picture(screenC);
  screenTex.generateMipmaps = false;
  screenTex.minFilter = LinearFilter;
  flat(new PlaneGeometry(7.2, 4.8), finish(new MeshStandardMaterial({ color: '#040405', roughness: 0.09, emissive: '#ffffff', emissiveMap: screenTex })), 9.5, TOP + 0.245, -5.6);

  const knobBody = knurl(lathe([
    [0, 0], [1.34, 0], [1.38, 0.05], [1.36, 0.16], [1.26, 0.22], [1.26, 0.22], [1.2, 0.24], [1.2, 0.24], [1.2, 1.16], [1.2, 1.16],
    [1.16, 1.27], [1.08, 1.33], [1.08, 1.33], [1.03, 1.33], [1.03, 1.33], [1.03, 1.2],
  ], 288), 0.24, 1.16, 48, 0.06);
  const knobTop = lathe([[1, 1.2], [1, 1.28], [0.96, 1.325], [0.96, 1.325], [0, 1.29]], 72);
  const knobMark = mergeGeometries([new BoxGeometry(0.13, 0.05, 0.5).translate(0, 1.305, -0.64), new BoxGeometry(0.12, 0.06, 0.16).translate(0, 0.19, -1.29)]);
  const amber = tint(COLORS.media);
  const knobs = KNOBS.map(([x, z]) => {
    const k = new Group();
    k.position.set(x, TOP + 0.03, z);
    solid(knobBody, ink, 0, 0, 0, k);
    solid(knobTop, turned, 0, 0, 0, k);
    solid(knobMark, amber, 0, 0, 0, k);
    scene.add(k);
    return k;
  });

  // --- Micrófono ------------------------------------------------------------------------------------
  const neck = new CatmullRomCurve3([[4.4, 2.9, -8.4], [4.4, 7, -8.9], [4.7, 10.6, -8.6], [5.7, 12.4, -6.6], [6.4, 12.2, -4.9]].map((p) => new Vector3(...p)));
  solid(knurl(lathe([
    [0, 0], [0.96, 0], [0.96, 0.12], [0.9, 0.2], [0.9, 0.2], [0.58, 0.22], [0.58, 0.22], [0.58, 0.34], [0.55, 0.37], [0.55, 0.37], [0.55, 0.8], [0.55, 0.8], [0.5, 0.88], [0.3, 0.88],
  ], 144), 0.37, 0.8, 24, 0.08), metal, 4.4, TOP, -8.4);
  // Cuello flexible: un alambre enrollado, no un tubo liso.
  const neckGeo = new TubeGeometry(neck, 440, 0.29, 14);
  const np = neckGeo.attributes.position, nn = neckGeo.attributes.normal;
  for (let i = 0; i < np.count; i++) {
    const w = 0.035 * Math.cos((Math.floor(i / 15) / 440) * Math.PI * 2 * 66 + ((i % 15) / 14) * Math.PI * 2);
    np.setXYZ(i, np.getX(i) + nn.getX(i) * w, np.getY(i) + nn.getY(i) * w, np.getZ(i) + nn.getZ(i) * w);
  }
  neckGeo.computeVertexNormals();
  solid(neckGeo, make({ color: '#4a4a4f', roughness: 0.36, metalness: 1 }));
  const head = new Group();
  head.position.copy(neck.getPointAt(1));
  head.quaternion.setFromUnitVectors(new Vector3(0, 1, 0), neck.getTangentAt(1));
  scene.add(head);
  solid(lathe([
    [0.3, -0.55], [0.48, -0.55], [0.53, -0.5], [0.53, 0], [0.48, 0.05], [0.48, 0.05], [0.3, 0.06],
  ], 48), metal, 0, 0, 0, head);
  solid(lathe([[0.3, 0.04], [0.6, 0.06], [0.7, 0.14], [0.78, 0.3], [1.1, 1.02], [1.16, 1.2], [1.16, 1.2], [1.1, 1.24]], 64), ink, 0, 0, 0, head);
  const band = (r, y, h) => lathe([[r - 0.1, y], [r - 0.03, y + 0.01], [r, y + 0.05], [r, y + h - 0.05], [r - 0.03, y + h - 0.01], [r - 0.1, y + h]], 72);
  solid(mergeGeometries([band(1.27, 1.2, 0.2), band(1.27, 1.6, 0.18), band(1.5, 2.62, 0.24)]), metal, 0, 0, 0, head);
  solid(band(1.23, 1.38, 0.24), finish(new MeshStandardMaterial({ color: COLORS.mic, roughness: 0.4, emissive: COLORS.mic, emissiveIntensity: 0.35 })), 0, 0, 0, head);
  // Rejilla: atrás la malla da la vuelta; adelante sale desde el centro, así no se amontona en la punta.
  const R = 1.43, CELL = 0.34, arc = (a0, a1, n) => lathe(Array.from({ length: n + 1 }, (_, i) => { const a = a0 + (a1 - a0) * (i / n); return [R * Math.cos(a), 2.74 + R * Math.sin(a)]; }), 72);
  const back = arc(-0.72, 0, 8), front = arc(0, Math.PI / 2, 16);
  const bu = back.attributes.uv, fu = front.attributes.uv;
  for (let i = 0; i < bu.count; i++) bu.setXY(i, bu.getX(i) * 26, (bu.getY(i) * 0.72 * R) / CELL);
  for (let i = 0; i < fu.count; i++) { const r = ((1 - fu.getY(i)) * (Math.PI / 2) * R) / CELL, a = fu.getX(i) * Math.PI * 2; fu.setXY(i, Math.cos(a) * r, Math.sin(a) * r); }
  solid(mergeGeometries([back, front]), make({ ...wire(), roughness: 0.32, metalness: 1 }), 0, 0, 0, head);
  const mouth = head.localToWorld(new Vector3(0, 2.7, 0));

  // Salida de auriculares, al frente.
  solid(lathe([[0.44, -0.1], [0.44, 0.05], [0.4, 0.09], [0.4, 0.09], [0.27, 0.09], [0.24, 0.06], [0.24, 0]], 40).rotateX(Math.PI / 2), metal, -10.8, 2.22, 10.5);
  solid(new CylinderGeometry(0.24, 0.24, 0.02, 24).rotateX(Math.PI / 2), hole, -10.8, 2.22, 10.5);

  // El ruido: motas que giran alrededor del micro y se van al limpiarlo.
  const DUST = 2600;
  const seeds = new Float32Array(DUST * 4);
  for (let i = 0; i < seeds.length; i++) seeds[i] = Math.random();
  const dustGeo = new BufferGeometry();
  dustGeo.setAttribute('position', new BufferAttribute(new Float32Array(DUST * 3), 3));
  dustGeo.setAttribute('seed', new BufferAttribute(seeds, 4));
  const dustMat = new ShaderMaterial({
    transparent: true,
    depthWrite: false,
    uniforms: { t: { value: 0 }, clean: { value: 0 }, show: { value: 0 }, size: { value: 1 }, center: { value: mouth } },
    vertexShader: /* glsl */ `
      attribute vec4 seed; uniform float t, clean, show, size; uniform vec3 center; varying float a;
      void main() {
        float sp = mix(.25, .9, seed.w), an = seed.x * 6.2832 + t * sp;
        float r = 2.2 + 5. * seed.y * seed.y;
        float y = (seed.z - .5) * 9. * (.35 + seed.y);
        r += .5 * sin(t * 2.1 * sp + seed.z * 40.); y += .6 * sin(t * 1.7 * sp + seed.x * 30.);
        // Cada mota sale a su hora: el borde de la nube se rompe, no se apaga parejo.
        float k = smoothstep(seed.z * .5, seed.z * .5 + .5, clean);
        r += k * k * 16.; y += k * k * 7. * (seed.x - .3);
        vec4 mv = viewMatrix * vec4(center + vec3(cos(an) * r, y, sin(an) * r), 1.);
        a = show * (1. - k) * (.35 + .65 * seed.w);
        gl_Position = projectionMatrix * mv;
        gl_PointSize = size * (1.2 + 3.2 * seed.y * seed.w) / -mv.z;
      }`,
    fragmentShader: /* glsl */ `
      varying float a;
      void main() { float d = length(gl_PointCoord - .5); gl_FragColor = vec4(.06, .03, .05, a * smoothstep(.5, .34, d)); }`,
  });
  const dust = new Points(dustGeo, dustMat);
  dust.frustumCulled = false;
  scene.add(dust);

  // --- Un cubo, un megabyte -------------------------------------------------------------------------
  const cubeGeo = new RoundedBoxGeometry(CUBE * 0.94, CUBE * 0.94, CUBE * 0.94, 2, 0.13);
  const pile = new InstancedMesh(cubeGeo, ink, PILE);
  const ours = new InstancedMesh(cubeGeo, white, OURS);
  for (const c of [pile, ours]) {
    c.castShadow = c.receiveShadow = true;
    c.frustumCulled = false;
    c.instanceMatrix.setUsage(DynamicDrawUsage);
    c.visible = false;
    scene.add(c);
  }
  const pileAt = (i) => [22 + (i % 5) * CUBE, CUBE / 2 + Math.floor(i / 25) * CUBE, -9 + (Math.floor(i / 5) % 5) * CUBE];
  const oursAt = (i) => [19 + i * CUBE, CUBE / 2, 7.6];
  let pileShown = -1;
  function drawPile(p) {
    if (Math.abs(p - pileShown) < 1e-4) return;
    pileShown = p;
    const put = (mesh, n, at, k0, k1) => {
      for (let i = 0; i < n; i++) {
        const k = clamp((p - k0 - (i / n) * (k1 - k0)) / 0.16, 0, 1), fall = 1 - k * k;
        const [x, y, z] = at(i);
        const s = k > 0 ? 1 : 0.0001;
        mesh.setMatrixAt(i, m4.compose(new Vector3(x, y + fall * 34, z), q.setFromAxisAngle(zAxis, fall * (((i * 37) % 11) / 11 - 0.5) * 2), new Vector3(s, s, s)));
      }
      mesh.instanceMatrix.needsUpdate = true;
      mesh.visible = p > k0;
    };
    put(ours, OURS, oursAt, 0, 0.08);
    put(pile, PILE, pileAt, 0.1, 0.8);
  }

  // --- Panel trasero y cables -----------------------------------------------------------------------
  solid(new RoundedBoxGeometry(26.6, 2, 0.4, 3, 0.12), ink, 0, 1.68, -10.46);
  const [backC, bg] = textCanvas(2080, 160);
  bg.fillStyle = '#d9d9d6';
  bg.font = '650 36px Archivo';
  const drawBack = () => {
    [['VB-CABLE', 9], ['Hi-Fi Cable', 0], ['Voicemeeter', -9]].forEach(([t, x]) => bg.fillText(t, (x + 13 + 1.4) * 80, 92));
    backTex.needsUpdate = true;
  };
  const backTex = picture(backC);
  const backPrint = new Mesh(new PlaneGeometry(26, 2), new MeshBasicMaterial({ map: backTex, transparent: true, polygonOffset: true, polygonOffsetFactor: -2 }));
  backPrint.rotation.y = Math.PI;
  backPrint.position.set(0, 1.68, -10.665);
  scene.add(backPrint);
  const outward = -Math.PI / 2; // y de la pieza torneada → −z
  const collar = lathe([[1.1, 0], [1.1, 0.1], [1.04, 0.16], [0.96, 0.17], [0.96, 0.17], [0.96, 0.42], [0.92, 0.46], [0.92, 0.46], [0.82, 0.46], [0.79, 0.43], [0.79, 0]], 56).rotateX(outward);
  const pit = new CylinderGeometry(0.8, 0.8, 0.02, 32).rotateX(outward), pin = new CylinderGeometry(0.08, 0.08, 0.34, 12).rotateX(outward);
  // Conector: funda de goma con anillos, aro del color del canal y cañón de metal.
  const ribs = [];
  for (let k = 0; k < 5; k++) { const y = -3.5 + k * 0.26, r = 0.5 + k * 0.022; ribs.push([r, y], [r, y + 0.13], [r - 0.07, y + 0.155], [r - 0.07, y + 0.235]); }
  const boot = lathe([[0.36, -3.72], [0.45, -3.7], [0.49, -3.6], ...ribs, [0.64, -2.16], [0.82, -1.98], [0.9, -1.72], [0.9, -0.86], [0.9, -0.86], [0.8, -0.82]], 48).rotateX(Math.PI / 2);
  const collarRing = lathe([[0.8, -0.86], [0.92, -0.85], [0.95, -0.81], [0.95, -0.6], [0.92, -0.56], [0.8, -0.55]], 48).rotateX(Math.PI / 2);
  const barrel = lathe([[0.7, -0.58], [0.83, -0.55], [0.85, -0.52], [0.85, -0.42], [0.82, -0.38], [0.76, -0.36], [0.76, -0.36], [0.76, 1.1], [0.72, 1.16], [0.4, 1.16]], 56).rotateX(Math.PI / 2);
  const weave = braid();
  weave.repeat.set(170, 5);
  const cables = [[-9, 'mic', 0], [0, 'game', 1], [9, 'chat', 2]].map(([x, color, i]) => {
    solid(collar, metal, x, 1.68, -10.66);
    solid(pit, hole, x, 1.68, -10.66);
    for (const [a, b] of [[-0.3, 0.2], [0.3, 0.2], [0, -0.32]]) solid(pin, metal, x + a, 1.68 + b, -10.84);
    const c = new Group();
    const sleeve = make({ color: COLORS[color], roughness: 0.62, normalMap: weave, normalScale: new Vector2(0.9, 0.9) });
    solid(barrel, metal, 0, 0, 0, c);
    solid(boot, rubber, 0, 0, 0, c);
    solid(collarRing, tint(COLORS[color]), 0, 0, 0, c);
    // Dos tendidos: se van hacia el lado contrario al texto, visto de frente o visto de atrás.
    const lay = (side, n) => solid(new TubeGeometry(new CatmullRomCurve3([[0, 0, -3.4], [0, 0, -4.7], [side * 0.5, -1.3, -8 - n * 3], [side > 0 ? 5 : -2.2, -1.32, -12 - n * 5], [side > 0 ? 18 : -11, -1.32, -13 - n * 6.5 - (side < 0 ? 5 : 0)], [side * 75, -1.32, -22 - n * 8]].map((p) => new Vector3(...p))), 160, 0.36, 16), sleeve, 0, 0, 0, c);
    const front = lay(1, 2 - i), back = lay(-1, i);
    c.position.set(x, 1.68, -10.7);
    scene.add(c);
    return { group: c, front, back, k: 0 }; // arranca desenchufado
  });

  // Une lo que no se mueve, por material: menos llamadas de dibujo en cada cuadro.
  const still = new Map();
  for (const o of [...scene.children]) {
    if (!o.isMesh || o.isInstancedMesh || !o.castShadow || o.userData.go) continue;
    if (!still.has(o.material)) still.set(o.material, []);
    still.get(o.material).push(o);
  }
  for (const [material, meshes] of still) {
    const parts = meshes.map((o) => {
      o.updateMatrix();
      const g = (o.geometry.index ? o.geometry.toNonIndexed() : o.geometry.clone()).applyMatrix4(o.matrix);
      scene.remove(o);
      return g;
    });
    solid(mergeGeometries(parts), material);
  }

  // --- Cámara ---------------------------------------------------------------------------------------
  const stops = ORDER.map((id) => ({ from: new Vector3(...STOPS[id].from), to: new Vector3(...STOPS[id].to), wide: [...STOPS[id].shift, STOPS[id].zoom], low: STOPS[id].low, tall: STOPS[id].tall }));
  const eye = new Vector3(), look = new Vector3(), arm = new Vector3(), side = new Vector2(), other = new Vector3();
  const seen = { eye: new Vector3(), look: new Vector3(), shift: new Vector2(), ready: false };
  const tilt = new Vector2(), tiltNow = new Vector2();
  let w = 1, h = 1, dpr = 1, quality = 1, slow = 0, last = 0, was = [];
  function fit() {
    renderer.setPixelRatio(Math.min(dpr, 1.75) * quality);
    renderer.setSize(w, h, false);
    dustMat.uniforms.size.value = h * renderer.getPixelRatio() * 0.075;
  }
  function resize(size) {
    ({ w, h, dpr } = size);
    camera.aspect = w / h;
    fit();
    seen.ready = false;
  }

  /** El encuadre de una parada: cuánto se aleja y a dónde se corre para no pisar el texto. */
  function frame(stop, room, low) {
    if (!room) {
      const [x, y, zoom] = (low && stop.low) || stop.wide, pull = Math.max(1, 1.55 / (w / h));
      return { x, y, far: pull / zoom, pull };
    }
    const [x, y, zoom, deep] = stop.tall, pull = h / (398 * Math.min(room.w / 390, room.h / deep));
    return { x: (room.x + room.w * (0.5 + x)) / w - 0.5, y: 0.5 - (room.y + room.h * y) / h, far: pull / zoom, pull };
  }
  /**
   * `at`: posición en el recorrido (0 = Juego, 1 = Chat…). `drift`: giro lento que acumula el recorrido.
   * Devuelve si la cámara todavía está llegando.
   */
  function moveCamera({ at, drift, still, rooms, low }, dt) {
    const i = clamp(Math.floor(at), 0, stops.length - 1), j = Math.min(i + 1, stops.length - 1), k = smooth(at - i);
    const a = stops[i], b = stops[j];
    const fa = frame(a, rooms?.[i], low), fb = frame(b, rooms?.[j], low);
    look.lerpVectors(a.to, b.to, k);
    // La cámara gira alrededor de la consola en vez de atravesarla.
    arm.copy(a.from).sub(a.to);
    other.copy(b.from).sub(b.to);
    const far = MathUtils.lerp(arm.length() * fa.far, other.length() * fb.far, k) + Math.sin(k * Math.PI) * 9 * MathUtils.lerp(fa.pull, fb.pull, k);
    const yawA = Math.atan2(arm.x, arm.z), yawB = Math.atan2(other.x, other.z);
    const pitch = MathUtils.lerp(Math.asin(arm.y / arm.length()), Math.asin(other.y / other.length()), k) - tiltNow.y * 0.05;
    const yaw = yawA + (((yawB - yawA + Math.PI * 3) % (Math.PI * 2)) - Math.PI) * k + (still ? 0 : drift * 0.05) + tiltNow.x * 0.07;
    eye.set(Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)).multiplyScalar(far).add(look);
    side.set(MathUtils.lerp(fa.x, fb.x, k), MathUtils.lerp(fa.y, fb.y, k));
    if (!seen.ready || still) {
      seen.eye.copy(eye);
      seen.look.copy(look);
      seen.shift.copy(side);
      seen.ready = true;
    } else {
      const e = 1 - Math.exp(-6 * dt);
      seen.eye.lerp(eye, e);
      seen.look.lerp(look, e);
      seen.shift.lerp(side, e);
    }
    camera.position.copy(seen.eye);
    camera.lookAt(seen.look);
    camera.setViewOffset(w, h, -seen.shift.x * w, seen.shift.y * h, w, h);
    return seen.eye.distanceTo(eye) + seen.look.distanceTo(look) > 0.006 || seen.shift.distanceTo(side) > 1e-4;
  }

  return {
    resize,
    light,
    point(x, y) { tilt.set((x / w) * 2 - 1, (y / h) * 2 - 1); },
    /** La cámara del último cuadro: de la consola a la pantalla, y de vuelta. */
    view() {
      m4.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
      return { to: m4.toArray(), from: m4.invert().toArray() };
    },
    paint(how) {
      how(g, screenC.width, screenC.height);
      screenTex.needsUpdate = true;
    },
    /** Otro idioma: se reimprimen en la carcasa solo los nombres que cambian. */
    rename(next) {
      const was = names;
      names = next;
      CH.forEach((ch, i) => {
        if (was[ch] === next[ch]) return;
        drawName(i);
        // A la placa va solo ese pedazo: subir la tapa entera se nota como un tirón.
        const [x, y] = nameAt(i), [c, g] = textCanvas(...NAME), patch = picture(c);
        g.drawImage(printC, x, y, ...NAME, 0, 0, ...NAME);
        renderer.copyTextureToTexture(patch, printTex, null, new Vector2(x, 1536 - y - NAME[1]));
        patch.dispose();
      });
    },
    async ready() {
      drawPrint();
      drawBack();
      drawPile(0.5); // compila también los materiales de los cubos
      moveCamera({ at: 0, drift: 0, still: true }, 0);
      step();
      await renderer.compileAsync(scene, camera);
      drawPile(0);
    },
    /** Dibuja un cuadro. Devuelve si hace falta otro aunque no llegue nada nuevo: algo sigue en camino. */
    draw(s, now, moving) {
      const gap = now - last, dt = Math.min(0.05, gap / 1000);
      last = now;
      // Si la placa no llega, baja la nitidez antes que la fluidez. Solo cuentan los cuadros seguidos.
      slow = moving && gap > 26 && gap < 200 ? slow + 1 : Math.max(0, slow - 1);
      if (slow > 45 && quality > 0.55) {
        quality -= 0.15;
        slow = 0;
        fit();
      }
      const moved = [s.pile, ...s.knobs];
      const goal = s.still ? { x: 0, y: 0 } : tilt;
      tiltNow.set(damp(tiltNow.x, goal.x, 4, dt), damp(tiltNow.y, goal.y, 4, dt));
      let more = !s.still && tiltNow.distanceTo(goal) > 2e-3;
      more = moveCamera(s, dt) || more;
      sky.value.setRGB(...s.sky.map((v) => v / 255), SRGBColorSpace);
      floor.material.color.copy(sky.value).multiplyScalar(0.12);
      CH.forEach((ch) => {
        faders[ch].position.z = MathUtils.lerp(SLOT[0], SLOT[1], s.faders[ch]);
        keys[ch].position.y = TOP - s.press[ch] * 0.26;
        lamps[ch].uLevel.value = s.levels[ch];
      });
      knobs.forEach((k, i) => { k.rotation.y = -s.knobs[i] * 2.4; });
      dustMat.uniforms.t.value = s.t;
      dustMat.uniforms.clean.value = s.clean;
      dustMat.uniforms.show.value = s.dust;
      dust.visible = s.dust > 0.01 && s.clean < 0.99;
      drawPile(s.pile);
      cables.forEach((c, i) => {
        c.k = s.still ? +s.cables[i] : damp(c.k, +s.cables[i], 5, dt);
        if (Math.abs(c.k - s.cables[i]) > 5e-4) more = true;
        c.group.position.z = -10.7 - (1 - c.k) * 8;
        c.front.visible = s.at < 4.5;
        c.back.visible = !c.front.visible;
        moved.push(c.k, +c.front.visible);
      });
      for (const ch of CH) moved.push(faders[ch].position.z, keys[ch].position.y);
      if (moved.some((v, i) => !(Math.abs(v - was[i]) < 5e-4))) {
        was = moved;
        renderer.shadowMap.needsUpdate = true;
      }
      renderer.render(scene, camera);
      return more;
    },
  };
}
