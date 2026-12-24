//! Atenuación por voz («ducking»): baja otros canales mientras se oye a alguien por Chat.
//!
//! Baja rápido al empezar la voz, aguanta entre palabras para no subir y bajar en cada pausa, y
//! vuelve despacio cuando de verdad se callan.

use super::db_to_lin;

/// Nivel a partir del cual cuenta como voz (por debajo: ruido de fondo del micro de los demás).
const THRESHOLD_DB: f32 = -45.0;
const ENV_ATTACK_S: f32 = 0.005;
const ENV_RELEASE_S: f32 = 0.05;
/// Tiempo que sigue bajado desde la última palabra.
const HOLD_S: f32 = 0.6;
const DOWN_S: f32 = 0.06;
const UP_S: f32 = 0.35;

pub struct Ducker {
    env: f32,
    hold: u32,
    gain: f32,
    gains: Vec<f32>,
    env_attack: f32,
    env_release: f32,
    down: f32,
    up: f32,
    hold_frames: u32,
    threshold: f32,
}

impl Ducker {
    pub fn new(fs: f32) -> Self {
        let coef = |t: f32| 1.0 - (-1.0 / (t * fs)).exp();
        Self {
            env: 0.0,
            hold: 0,
            gain: 1.0,
            gains: Vec::new(),
            env_attack: coef(ENV_ATTACK_S),
            env_release: coef(ENV_RELEASE_S),
            down: coef(DOWN_S),
            up: coef(UP_S),
            hold_frames: (HOLD_S * fs) as u32,
            threshold: db_to_lin(THRESHOLD_DB),
        }
    }

    /// Escucha la voz (estéreo intercalado) y calcula la ganancia de cada instante para `apply`.
    /// `sensitivity` compensa una voz que llega ya atenuada (1.0 = llega entera). Con
    /// `enabled = false` vuelve suavemente a ganancia unidad.
    pub fn listen(&mut self, voice: &[f32], sensitivity: f32, amount_db: f32, enabled: bool) {
        self.gains.clear();
        if !enabled {
            (self.env, self.hold) = (0.0, 0);
            if self.gain > 0.9999 {
                self.gain = 1.0;
                return; // en reposo: `apply` no toca nada
            }
        }
        let low = db_to_lin(-amount_db.max(0.0));
        for frame in voice.chunks_exact(2) {
            if enabled {
                let level = frame[0].abs().max(frame[1].abs()) * sensitivity;
                self.env += (level - self.env) * if level > self.env { self.env_attack } else { self.env_release };
                self.hold = if self.env > self.threshold { self.hold_frames } else { self.hold.saturating_sub(1) };
            }
            let target = if self.hold > 0 { low } else { 1.0 };
            self.gain += (target - self.gain) * if target < self.gain { self.down } else { self.up };
            self.gains.push(self.gain);
        }
    }

    /// Aplica a un bus estéreo la ganancia calculada en `listen`.
    pub fn apply(&self, bus: &mut [f32]) {
        for (frame, g) in bus.chunks_exact_mut(2).zip(&self.gains) {
            frame[0] *= g;
            frame[1] *= g;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    /// Pasa `secs` de voz de amplitud `level` en bloques de 10 ms y devuelve la ganancia final.
    fn run(d: &mut Ducker, level: f32, secs: f32, enabled: bool) -> f32 {
        let voice: Vec<f32> = (0..480).flat_map(|i| [level * (i as f32 * 0.13).sin(); 2]).collect();
        let mut bus = vec![1.0; 960];
        for _ in 0..(secs * 100.0) as usize {
            bus.fill(1.0);
            d.listen(&voice, 1.0, 12.0, enabled);
            d.apply(&mut bus);
        }
        bus[959]
    }

    #[test]
    fn voice_lowers_and_silence_brings_it_back() {
        let mut d = Ducker::new(FS);
        assert_eq!(run(&mut d, 0.0, 0.5, true), 1.0);
        assert!((run(&mut d, 0.3, 0.5, true) - db_to_lin(-12.0)).abs() < 0.01);
        // Una pausa corta entre palabras no lo sube.
        assert!(run(&mut d, 0.0, 0.4, true) < 0.27);
        assert!(run(&mut d, 0.0, 3.0, true) > 0.99);
    }

    #[test]
    fn background_noise_does_not_trigger_it() {
        let mut d = Ducker::new(FS);
        assert_eq!(run(&mut d, db_to_lin(-55.0), 1.0, true), 1.0);
    }

    #[test]
    fn off_does_nothing_and_turning_it_off_returns_without_a_jump() {
        let mut d = Ducker::new(FS);
        assert_eq!(run(&mut d, 0.5, 0.5, false), 1.0);
        let low = run(&mut d, 0.5, 0.5, true);
        let after = run(&mut d, 0.5, 0.01, false);
        assert!(after > low && after < 0.35, "{after}");
        assert!(run(&mut d, 0.5, 5.0, false) > 0.999);
    }

    #[test]
    fn sensitivity_compensates_a_low_chat_volume() {
        let mut d = Ducker::new(FS);
        let quiet = vec![0.004; 9600];
        d.listen(&quiet, 1.0, 12.0, true);
        assert_eq!(d.gain, 1.0);
        d.listen(&quiet, 10.0, 12.0, true);
        assert!(d.gain < 0.6);
    }
}
