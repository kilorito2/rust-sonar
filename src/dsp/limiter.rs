//! Limitador con anticipación (*lookahead*): ninguna muestra pasa del nivel máximo elegido.
//!
//! El compresor iguala la voz, pero reacciona tarde a un grito o a una risa. Este mira 2 ms por
//! delante: la ganancia ya ha bajado cuando llega el pico, sin cortar la onda (nada de distorsión).
//!
//! ```text
//! muestra ─┬─► retardo de 2 ms ───────────────────────────────────────► × ─► salida
//!          └─► ganancia necesaria ─► mínimo de 2 ms ─► recuperación ─► media de 2 ms ─┘
//! ```
//!
//! La media de los últimos `n` mínimos nunca supera lo que necesita la muestra que sale, porque todos
//! esos mínimos ya la incluyen. Por eso el techo se cumple siempre, no solo «casi siempre».

use super::db_to_lin;
use std::collections::VecDeque;

pub const MIN_DB: f32 = -24.0;
pub const MAX_DB: f32 = 0.0;

pub struct Limiter {
    /// Muestras de anticipación.
    n: usize,
    delay: VecDeque<f32>,
    /// Mínimo móvil: (posición, ganancia) en orden creciente de ganancia.
    mins: VecDeque<(u64, f32)>,
    smooth: VecDeque<f32>,
    sum: f64,
    pos: u64,
    env: f32,
    release: f32,
}

impl Limiter {
    pub fn new(fs: f32) -> Self {
        let n = (fs * 0.002) as usize;
        Self {
            n,
            delay: std::iter::repeat_n(0.0, n - 1).collect(),
            mins: VecDeque::with_capacity(n + 1),
            smooth: std::iter::repeat_n(1.0, n).collect(),
            sum: n as f64,
            pos: 0,
            env: 1.0,
            release: 1.0 - (-1.0 / (0.08 * fs)).exp(),
        }
    }

    /// Procesa mono. Apagado deja pasar la señal tal cual, sin retardo, pero sigue llenando la cola
    /// para que encenderlo no meta un hueco. Devuelve cuánto ha bajado como mucho, en dB (positivo).
    pub fn process(&mut self, buf: &mut [f32], ceiling_db: f32, enabled: bool) -> f32 {
        // Un NaN en la configuración (o fuera de rango) no puede dejar el micro mudo ni sin techo.
        let ceiling = db_to_lin(if ceiling_db.is_finite() { ceiling_db.clamp(MIN_DB, MAX_DB) } else { MAX_DB });
        let mut lowest = 1.0f32;
        for x in buf {
            let input = if x.is_finite() { *x } else { 0.0 };
            let need = if input.abs() > ceiling { ceiling / input.abs() } else { 1.0 };
            while self.mins.back().is_some_and(|(_, g)| *g >= need) {
                self.mins.pop_back();
            }
            self.mins.push_back((self.pos, need));
            if self.mins.front().is_some_and(|(p, _)| p + self.n as u64 <= self.pos) {
                self.mins.pop_front();
            }
            self.pos += 1;
            let min = self.mins.front().map_or(1.0, |(_, g)| *g);
            self.env = if min < self.env { min } else { self.env + (min - self.env) * self.release };
            self.smooth.push_back(self.env);
            self.sum += self.env as f64 - self.smooth.pop_front().unwrap_or(1.0) as f64;
            self.delay.push_back(input);
            let delayed = self.delay.pop_front().unwrap_or(0.0);
            if enabled {
                let gain = (self.sum / self.n as f64) as f32;
                lowest = lowest.min(gain);
                // El recorte solo quita el redondeo (y el retardo aún sin limitar si se baja el techo).
                *x = (delayed * gain).clamp(-ceiling, ceiling);
            } else {
                *x = input;
            }
        }
        -super::lin_to_db(lowest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::{lin_to_db, peak};

    const FS: f32 = 48_000.0;

    fn sine(freq: f32, amp: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| amp * (i as f32 * freq * std::f32::consts::TAU / FS).sin()).collect()
    }

    /// Ruido, saltos, impulsos y tonos muy por encima del techo, en bloques de tamaños raros.
    #[test]
    fn nothing_ever_gets_past_the_ceiling() {
        let mut seed = 7u32;
        let mut wild: Vec<f32> = (0..96_000)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let r = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
                match (i / 4_800) % 4 {
                    0 => r * 3.0,
                    1 => if i % 997 == 0 { 20.0 } else { 0.01 * r },
                    2 => if (i / 50) % 2 == 0 { 1.5 } else { -1.5 },
                    _ => 0.0,
                }
            })
            .collect();
        wild.extend(sine(80.0, 4.0, 48_000));
        for ceiling in [-24.0, -6.0, -0.5, 0.0] {
            let mut l = Limiter::new(FS);
            let mut buf = wild.clone();
            for chunk in buf.chunks_mut(337) {
                l.process(chunk, ceiling, true);
            }
            assert!(peak(&buf) <= db_to_lin(ceiling), "{ceiling} dB: {}", lin_to_db(peak(&buf)));
        }
    }

    #[test]
    fn quiet_voice_passes_untouched_just_delayed() {
        let input = sine(300.0, 0.3, 4_800);
        let mut l = Limiter::new(FS);
        let mut out = input.clone();
        assert_eq!(l.process(&mut out, -6.0, true), 0.0);
        let d = l.n - 1;
        assert!(out[d..].iter().zip(&input).all(|(a, b)| (a - b).abs() < 1e-6));
    }

    /// Un tono pasado de nivel sale al nivel del techo y sigue siendo un tono: un recorte duro
    /// dejaría aquí un tercer armónico enorme.
    #[test]
    fn loud_tone_is_lowered_without_distortion() {
        let mut l = Limiter::new(FS);
        let mut buf = sine(1000.0, 1.0, 48_000);
        let reduced = l.process(&mut buf, -12.0, true);
        assert!((reduced - 12.0).abs() < 0.2, "{reduced}");
        let tail = &buf[24_000..];
        let bin = |f: f32| {
            let (s, c) = tail.iter().enumerate().fold((0.0f64, 0.0f64), |(s, c), (i, x)| {
                let w = (i as f64) * f as f64 * std::f64::consts::TAU / FS as f64;
                (s + *x as f64 * w.sin(), c + *x as f64 * w.cos())
            });
            (s.hypot(c) * 2.0 / tail.len() as f64) as f32
        };
        assert!((lin_to_db(bin(1000.0)) + 12.0).abs() < 0.3);
        assert!(lin_to_db(bin(3000.0)) < -60.0, "{}", lin_to_db(bin(3000.0)));
    }

    #[test]
    fn it_recovers_after_a_shout() {
        let mut l = Limiter::new(FS);
        l.process(&mut sine(200.0, 1.0, 9_600), -12.0, true);
        let mut quiet = sine(200.0, 0.1, 48_000);
        l.process(&mut quiet, -12.0, true);
        assert!((peak(&quiet[36_000..]) - 0.1).abs() < 0.001);
    }

    #[test]
    fn off_is_transparent_and_switching_on_has_no_gap() {
        let input = sine(500.0, 0.4, 2_000);
        let mut l = Limiter::new(FS);
        let mut buf = input.clone();
        l.process(&mut buf[..1_000], -6.0, false);
        assert_eq!(buf[..1_000], input[..1_000]);
        l.process(&mut buf[1_000..], -6.0, true);
        let d = l.n - 1;
        assert!((buf[1_000] - input[1_000 - d]).abs() < 1e-6, "sale audio, no silencio");
    }

    #[test]
    fn bad_numbers_do_not_break_it() {
        let mut l = Limiter::new(FS);
        let mut buf = vec![f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.5, 1e30];
        buf.extend(vec![0.2; 48_000]);
        l.process(&mut buf, f32::NAN, true);
        assert!(buf.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        assert!((buf.last().unwrap() - 0.2).abs() < 0.001, "se recupera");
    }
}
