// Medidas de la consola que comparten quien la dibuja (scene.js) y quien sabe dónde está el dedo (desk.js).
export const COLORS = { game: '#34d399', chat: '#60a5fa', media: '#fbbf24', aux: '#a78bfa', mic: '#f472b6' };
export const CH = ['game', 'chat', 'media', 'aux'];
export const STRIP_X = [-11.2, -6.8, -2.4, 2];
export const TOP = 3; // altura de la tapa
export const SLOT = [7.4, -2.2]; // z del fader a 0 y a 1
export const KNOBS = [[7.6, 1.2], [11.4, 1.2], [7.6, 5.8], [11.4, 5.8]];
export const CUBE = 1.7;
export const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const damp = (a, b, k, dt) => b + (a - b) * Math.exp(-k * dt);
export const smooth = (x) => { const t = clamp(x); return t * t * (3 - 2 * t); };
