// Cada toma: dónde está la cámara, qué enfoca y con qué luz. Centímetros, como en la consola.
/** Resplandor en la pared, detrás del monitor. */
const glow = (power, color, x = 0, y = 24, w = 40) => ({ power, color, size: [w, 14], at: [x, y, -31], to: [x, y, -100] });
/** Caja de luz grande, alta: no llega a verse reflejada ni en el vidrio ni en la mesa. */
const top = (power, color = '#fff4e6', x = -24) => ({ power, color, size: [50, 24], at: [x, 76, -8], to: [x, 0, -8.1] });
/** Contraluz: dibuja el borde de las piezas. Mira de frente para no rozar la pared. */
const rim = (power, color, x) => ({ power, color, size: [10, 40], at: [x, 58, -40], to: [x, 58, 100] });

export const SHOTS = {
  mix: {
    ratio: 2.1, fov: 35.5, from: [-16, 31, 68], to: [2, 18, -8], focus: [2, 22, -19], blur: 0.9,
    monitor: { at: [0, 0, -22], lift: 4 }, console: { at: [2, 0, 7] }, wall: -46,
    lights: [glow(30, '#9fb4ff'), top(9), rim(20, '#dfe8ff', 58)],
  },
  eq: {
    ratio: 2.1, fov: 31, from: [-27, 20, 28], to: [13, 15.5, -24], focus: [0, 20, -24], blur: 1,
    monitor: { at: [0, 0, -24], lift: 6 }, console: { at: [8, 0, -3] }, wall: -46,
    lights: [glow(30, '#ff9d14', 10), top(8), rim(20, '#ffd9a0', 58)],
  },
  mic: {
    ratio: 2.1, fov: 30, from: [21, 10, 35], to: [-5, 22.5, -24], focus: [5, 27, -24], blur: 0.6,
    monitor: { at: [0, 0, -24], lift: 3 }, console: { at: [1, 0, 6], turn: 1.05 }, wall: -46,
    lights: [glow(40, '#ff3d9a', -12), top(8, '#fff4e6', -34), rim(20, '#ffd0e6', -62)],
  },
};
