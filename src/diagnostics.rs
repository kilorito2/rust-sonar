//! «Copiar diagnóstico» (Ajustes → General): lo que hace falta saber para entender un fallo del
//! micrófono, en un texto listo para pegar en un issue de GitHub.
//!
//! Siempre en inglés, porque acaba en el repositorio. Solo lleva la versión, los nombres y las
//! frecuencias de los dispositivos en uso, los ajustes del micro y los fallos contados: ni el token
//! del control remoto, ni las apps, ni identificadores de dispositivos.

use crate::audio::wasapi;
use crate::config::SAMPLE_RATE;
use crate::state::{DeviceInfo, Shared, unix_ms};
use parking_lot::Mutex;
use std::fmt::Write;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Media::Audio::{EDataFlow, eCapture, eRender};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, REG_VALUE_TYPE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::{HSTRING, PCWSTR, w};

/// Cuántas veces ha pasado algo y cuándo fue la última. Se toca desde los hilos de audio: sin locks.
#[derive(Default)]
pub struct Counter {
    count: AtomicU32,
    last_ms: AtomicU64,
}

impl Counter {
    pub fn add(&self, n: u32) {
        if n > 0 {
            self.count.fetch_add(n, Relaxed);
            self.last_ms.store(unix_ms(), Relaxed);
        }
    }

    fn describe(&self, now: u64) -> String {
        match self.count.load(Relaxed) {
            0 => "0".into(),
            n => format!("{n} (last one {} ago)", duration(now.saturating_sub(self.last_ms.load(Relaxed)))),
        }
    }
}

/// Lo que le ha pasado al micro desde que arrancó el motor.
pub struct MicHealth {
    since: u64,
    pub opened: Counter,
    /// Audio que Windows perdió antes de dárnoslo.
    pub lost: Counter,
    /// Veces que nuestra cola hacia el cable se quedó vacía.
    pub gaps: Counter,
    /// Paquetes con muestras imposibles (ver `dsp::sanitize`).
    pub invalid: Counter,
    errors: Counter,
    last_error: Mutex<String>,
}

impl MicHealth {
    pub fn new() -> Self {
        Self {
            since: unix_ms(),
            opened: Counter::default(),
            lost: Counter::default(),
            gaps: Counter::default(),
            invalid: Counter::default(),
            errors: Counter::default(),
            last_error: Mutex::default(),
        }
    }

    pub fn error(&self, e: &anyhow::Error) {
        self.errors.add(1);
        *self.last_error.lock() = format!("{e:#}");
    }
}

fn duration(ms: u64) -> String {
    let s = ms / 1000;
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min", s / 60),
        _ => format!("{} h {} min", s / 3600, s / 60 % 60),
    }
}

/// Nombre y frecuencia de un dispositivo. Todo el audio va a 48 kHz: se señala lo que no.
fn device(list: &[DeviceInfo], id: Option<&str>, flow: EDataFlow) -> String {
    let Some(id) = id else { return "none".into() };
    let Some(d) = list.iter().find(|d| d.id == id) else { return "not connected".into() };
    match wasapi::mix_rate(id, flow) {
        Some(SAMPLE_RATE) => format!("{} - {SAMPLE_RATE} Hz", d.name),
        Some(rate) => format!("{} - {rate} Hz (not {SAMPLE_RATE} Hz)", d.name),
        None => format!("{} - unknown rate", d.name),
    }
}

/// «Windows 11 25H2 (build 26200.1234)».
fn windows_version() -> String {
    const KEY: PCWSTR = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let text = |name: &str| {
        let mut buf = [0u16; 64];
        let mut size = std::mem::size_of_val(&buf) as u32;
        let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, KEY, &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)) };
        let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..len]))
    };
    let mut revision = 0u32;
    let mut size = size_of::<u32>() as u32;
    let mut kind = REG_VALUE_TYPE::default();
    unsafe {
        let _ = RegGetValueW(HKEY_LOCAL_MACHINE, KEY, w!("UBR"), RRF_RT_REG_DWORD, Some(&mut kind), Some((&raw mut revision).cast()), Some(&mut size));
    }
    let build = text("CurrentBuildNumber").unwrap_or_default();
    // El registro de Windows 11 sigue diciendo «Windows 10»: solo los distingue la compilación.
    let name = if build.parse::<u32>().is_ok_and(|b| b >= 22000) { "11" } else { "10" };
    format!("Windows {name} {} (build {build}.{revision})", text("DisplayVersion").unwrap_or_default())
}

/// El texto que se copia. Pregunta a Windows por los dispositivos: necesita COM en este hilo.
pub fn report(sh: &Shared) -> String {
    let devices = sh.devices.read().clone();
    let settings = sh.settings.read().clone();
    let (mic, h, now) = (&settings.mic, &sh.mic_health, unix_ms());
    let on = |b: bool| if b { "on" } else { "off" };
    let cable = crate::virtual_devices::virtual_mic_input(&settings, &devices.outputs, &devices.inputs);
    let active_mic = sh.active_mic.read().clone();
    let active_output = sh.active_output.read().clone();

    let mut t = String::new();
    // En bloque de código, para que GitHub respete los saltos de línea.
    let _ = writeln!(t, "```text");
    let _ = writeln!(t, "Rust Sonar {} - {}", crate::updates::CURRENT, windows_version());
    let _ = writeln!(t, "Running for {}", duration(now.saturating_sub(h.since)));
    let _ = writeln!(t);
    let _ = writeln!(t, "Microphone:       {}", device(&devices.inputs, active_mic.as_deref(), eCapture));
    let _ = writeln!(t, "Virtual output:   {}", device(&devices.outputs, mic.output_device.as_deref(), eRender));
    let _ = writeln!(t, "Apps record from: {}", device(&devices.inputs, cable.as_deref(), eCapture));
    let _ = writeln!(t, "Main output:      {}", device(&devices.outputs, active_output.as_deref(), eRender));
    let _ = writeln!(t, "Mic status:       {}", sh.status.read().mic);
    let _ = writeln!(t);
    let _ = writeln!(t, "Mic processing {}, muted {}, gain {:.1} dB, volume {:.0} %", on(mic.enabled), on(mic.muted), mic.gain_db, mic.volume * 100.0);
    let _ = writeln!(
        t,
        "Noise suppression {} ({:?}), voice gate {}, noise gate {}, EQ {}, compressor {}, limiter {}, listen {}",
        on(mic.noise_suppression), mic.suppression, on(mic.vad_gate), on(mic.gate_enabled), on(mic.eq.enabled), on(mic.compressor), on(mic.limiter), on(mic.monitor)
    );
    let _ = writeln!(t);
    let _ = writeln!(t, "Mic opened:                    {}", h.opened.describe(now));
    let _ = writeln!(t, "Audio lost before Rust Sonar:  {}", h.lost.describe(now));
    let _ = writeln!(t, "Gaps in Rust Sonar's queue:    {}", h.gaps.describe(now));
    let _ = writeln!(t, "Invalid audio from the driver: {}", h.invalid.describe(now));
    let _ = writeln!(t, "Errors:                        {}", h.errors.describe(now));
    let error = h.last_error.lock();
    if !error.is_empty() {
        let _ = writeln!(t, "Last error: {error}");
    }
    let _ = writeln!(t, "```");
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Settings;

    #[test]
    fn report_counts_problems_and_leaves_secrets_out() {
        let sh = Shared::new(Settings { remote_token: Some("token-secreto".into()), ..Settings::default() });
        sh.apps.write().push(crate::state::AppInfo {
            pid: 1,
            name: "app-privada".into(),
            channel: crate::config::Channel::Game,
            peak: 0.0,
            error: None,
            via_device: false,
            direct: false,
            stuck: false,
        });
        sh.devices.write().inputs.push(DeviceInfo { id: "{id-interno}".into(), name: "Micro de prueba".into() });
        *sh.active_mic.write() = Some("{id-interno}".into());
        sh.mic_health.gaps.add(0);
        sh.mic_health.lost.add(3);
        sh.mic_health.error(&anyhow::anyhow!("se ha caído"));

        let t = report(&sh);
        assert!(t.contains(crate::updates::CURRENT) && t.contains("Micro de prueba"), "{t}");
        assert!(t.contains("before Rust Sonar:  3 (last one 0 s ago)"), "{t}");
        assert!(t.contains("queue:    0\n"), "{t}");
        assert!(t.contains("Last error: se ha caído"), "{t}");
        for private in ["token-secreto", "app-privada", "{id-interno}"] {
            assert!(!t.contains(private), "no debe salir {private}:\n{t}");
        }
    }

    #[test]
    fn durations_read_naturally() {
        assert_eq!([duration(900), duration(59_000), duration(61_000), duration(3_720_000)], ["0 s", "59 s", "1 min", "1 h 2 min"]);
    }

    /// El texto con los dispositivos de este PC (no abre el micro).
    /// `cargo test -- --ignored probe_report --nocapture`
    #[test]
    #[ignore]
    fn probe_report() {
        let _com = wasapi::ComGuard::init();
        let sh = Shared::new(Settings::default());
        *sh.devices.write() = crate::state::Devices { outputs: wasapi::list_devices(eRender).unwrap(), inputs: wasapi::list_devices(eCapture).unwrap() };
        *sh.active_mic.write() = wasapi::get_device(None, eCapture).ok().map(|d| d.2);
        *sh.active_output.write() = wasapi::get_device(None, eRender).ok().map(|d| d.2);
        let cable = sh.devices.read().outputs.iter().find(|d| crate::virtual_devices::is_virtual_cable(&d.name)).map(|d| d.id.clone());
        sh.settings.write().mic.output_device = cable;
        println!("{}", report(&sh));
    }
}
