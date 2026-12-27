//! Instalador de Rust Sonar con la misma estética que la app: ventana sin marco, panel de marca con
//! los pasos, bienvenida, opciones con interruptores, progreso en vivo y pantalla final.
//!
//! El fondo reacciona al ratón: una rejilla de puntos que se ilumina y se aparta del cursor, un foco
//! de luz que lo sigue, ondas de sonar en cada clic (y solas desde el logo) y ondas de colores con
//! resplandor abajo, como las líneas de una gráfica, que crecen al pasar el ratón por encima.
//!
//! El trabajo lo hace el instalador de Inno Setup que va incrustado (`RUST_SONAR_PAYLOAD`): se
//! extrae a la carpeta temporal y se ejecuta como administrador en modo invisible
//! (`/VERYSILENT`). Su registro (`/LOG`) se va leyendo para saber por qué paso va.

#![windows_subsystem = "windows"]

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Layout, Margin, Pos2, Rect, RichText, Sense,
    Shape, Stroke, StrokeKind, Ui, Vec2, emath::TSTransform, pos2, vec2,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Idioma del instalador: el de Windows (español si Windows está en español, si no inglés).
/// Para probar: RUST_SONAR_LANG=en|es.
fn en() -> bool {
    static EN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *EN.get_or_init(|| match std::env::var("RUST_SONAR_LANG").as_deref() {
        Ok("en") => true,
        Ok("es") => false,
        _ => (unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff) != 0x0a,
    })
}

/// Texto en español e inglés.
macro_rules! tr {
    ($es:expr, $en:expr $(,)?) => {
        if crate::en() { $en } else { $es }
    };
}

/// `format!` en español e inglés.
macro_rules! trf {
    ($es:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if crate::en() { format!($en $(, $arg)*) } else { format!($es $(, $arg)*) }
    };
}

/// Nombre visible de las constantes que están escritas en español.
fn label(es: &'static str) -> &'static str {
    if !en() {
        return es;
    }
    match es {
        "Juego" => "Game",
        "Micro" => "Mic",
        "Bienvenida" => "Welcome",
        "Aspecto" => "Look",
        "Opciones" => "Options",
        "Instalación" => "Install",
        "Listo" => "Done",
        other => other,
    }
}

/// Geometría del logotipo, la misma que usa la app.
#[path = "../../../src/ui/logo_shape.rs"]
mod logo_shape;
/// Temas (colores y miniaturas), también los de la app.
#[allow(dead_code)] // el instalador no usa todos los colores
#[path = "../../../src/ui/palette.rs"]
mod palette;
use palette::{Theme, pal};

const PAYLOAD: &[u8] = include_bytes!(env!("RUST_SONAR_PAYLOAD"));
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// AppId del script de Inno + "_is1": clave de desinstalación si ya está instalado.
const UNINSTALL_KEY: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{6E0B5A43-2C1D-4C59-9C1E-5B7A3F0D8E21}_is1";

// ---------------------------------------------------------------------------------------------
// Estética (los mismos temas que la app)
// ---------------------------------------------------------------------------------------------

/// Nombre, icono y color de cada canal en el tema puesto.
fn channels() -> [(&'static str, &'static str, Color32); 5] {
    let [game, chat, media, aux] = pal().channels;
    [
        ("Juego", icons::GAME, game),
        ("Chat", icons::CHAT, chat),
        ("Media", icons::MEDIA, media),
        ("Aux", icons::AUX, aux),
        ("Micro", icons::MICROPHONE, pal().mic),
    ]
}

mod icons {
    pub const GAME: &str = "\u{e26e}";
    pub const CHAT: &str = "\u{e17c}";
    pub const MEDIA: &str = "\u{e340}";
    pub const AUX: &str = "\u{e464}";
    pub const MICROPHONE: &str = "\u{e326}";
    pub const SLIDERS: &str = "\u{e434}";
    pub const SPARKLE: &str = "\u{e6a2}";
    pub const EQUALIZER: &str = "\u{ebbc}";
    pub const PLUGS: &str = "\u{eb5a}";
    pub const POWER: &str = "\u{e3da}";
    pub const DESKTOP: &str = "\u{e560}";
    pub const FOLDER: &str = "\u{e24a}";
    pub const ROCKET: &str = "\u{e3fe}";
    pub const ARROW_RIGHT: &str = "\u{e06c}";
    pub const ARROW_LEFT: &str = "\u{e058}";
    pub const SHIELD: &str = "\u{e40c}";
    pub const CHECK: &str = "\u{e182}";
    pub const SEAL: &str = "\u{e606}";
    pub const WARNING: &str = "\u{e4e0}";
    pub const FILE: &str = "\u{e23a}";
    pub const RETRY: &str = "\u{e036}";
    pub const CLOSE: &str = "\u{e4f6}";
    pub const MINIMIZE: &str = "\u{e32a}";
}

fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}
fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}
fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}
fn icon(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        ("inter", &include_bytes!("../../../assets/fonts/latin-400-normal.ttf")[..]),
        ("inter-medium", &include_bytes!("../../../assets/fonts/latin-500-normal.ttf")[..]),
        ("inter-semibold", &include_bytes!("../../../assets/fonts/latin-600-normal.ttf")[..]),
        ("phosphor", &include_bytes!("../../../assets/fonts/Phosphor.ttf")[..]),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let defaults = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let family = |main: &str| {
        let mut v = vec![main.to_string(), "phosphor".to_string()];
        v.extend(defaults.iter().cloned());
        v
    };
    fonts.families.insert(FontFamily::Proportional, family("inter"));
    fonts.families.insert(FontFamily::Name("medium".into()), family("inter-medium"));
    fonts.families.insert(FontFamily::Name("semibold".into()), family("inter-semibold"));
    fonts.families.insert(FontFamily::Name("icons".into()), vec!["phosphor".into()]);
    ctx.set_fonts(fonts);
}

/// Pone los colores de `theme` en toda la ventana.
fn apply_theme(ctx: &egui::Context, theme: Theme) {
    palette::set(theme);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(10.0, 10.0);
        let v = &mut style.visuals;
        *v = if pal().light { egui::Visuals::light() } else { egui::Visuals::dark() };
        v.panel_fill = pal().bg;
        v.extreme_bg_color = if pal().glass { pal().well } else { pal().surface };
        v.selection.bg_fill = pal().selection;
        v.selection.stroke = Stroke::new(1.0, pal().accent);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, pal().border);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, pal().border_strong);
        v.widgets.active.bg_stroke = Stroke::new(1.0, pal().accent);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive] {
            w.corner_radius = CornerRadius::same(10);
        }
        v.text_cursor.stroke = Stroke::new(2.0, pal().accent);
    });
}

// ---------------------------------------------------------------------------------------------
// Sistema: drivers instalados, instalación previa, elevación
// ---------------------------------------------------------------------------------------------

mod sys {
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Registry::{HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, RRF_RT_REG_SZ, RegCloseKey, RegGetValueW, RegOpenKeyExW};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{HSTRING, PCWSTR};

    pub fn key_exists(path: &str) -> bool {
        let mut key = HKEY::default();
        let path = HSTRING::from(path);
        unsafe {
            let ok = RegOpenKeyExW(HKEY_LOCAL_MACHINE, &path, None, KEY_READ | KEY_WOW64_64KEY, &mut key).is_ok();
            if ok {
                let _ = RegCloseKey(key);
            }
            ok
        }
    }

    pub fn read_string(path: &str, value: &str) -> Option<String> {
        let mut buf = [0u16; 1024];
        let mut size = std::mem::size_of_val(&buf) as u32;
        let (path, value) = (HSTRING::from(path), HSTRING::from(value));
        unsafe {
            RegGetValueW(HKEY_LOCAL_MACHINE, &path, &value, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)).ok().ok()?;
        }
        let len = (size as usize / 2).saturating_sub(1).min(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }

    /// Proceso lanzado como administrador.
    pub struct Elevated(HANDLE);

    impl Elevated {
        /// Lanza `exe` como administrador (aviso de UAC). Error si se cancela.
        pub fn spawn(exe: &std::path::Path, params: &str) -> Result<Self, String> {
            let (verb, file, params) = (HSTRING::from("runas"), HSTRING::from(exe.as_os_str()), HSTRING::from(params));
            let mut info = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOCLOSEPROCESS,
                lpVerb: PCWSTR(verb.as_ptr()),
                lpFile: PCWSTR(file.as_ptr()),
                lpParameters: PCWSTR(params.as_ptr()),
                nShow: SW_HIDE.0,
                ..Default::default()
            };
            unsafe { ShellExecuteExW(&mut info) }.map_err(|_| tr!("Hace falta aceptar el aviso de administrador de Windows para instalar.", "You need to accept the Windows administrator prompt to install.").to_string())?;
            if info.hProcess.is_invalid() {
                return Err(tr!("No se pudo lanzar el instalador.", "Couldn't start the installer.").into());
            }
            Ok(Self(info.hProcess))
        }

        /// Espera hasta `ms` milisegundos; Some(código de salida) si ha terminado.
        pub fn wait(&self, ms: u32) -> Option<u32> {
            unsafe {
                if WaitForSingleObject(self.0, ms) != WAIT_OBJECT_0 {
                    return None;
                }
                let mut code = 1u32;
                let _ = GetExitCodeProcess(self.0, &mut code);
                Some(code)
            }
        }
    }

    impl Drop for Elevated {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct Driver {
    name: &'static str,
    purpose: &'static str,
    service: &'static str,
    /// Nombre del instalador de VB-Audio, tal como aparece en el registro de Inno.
    setup: &'static str,
    /// Paquete que se descarga de vb-audio.com (también aparece en el registro de Inno).
    download: &'static str,
    /// Su casilla en el instalador de Inno ([Tasks]).
    task: &'static str,
    installed: bool,
    /// Elegido para instalar (solo cuenta si falta).
    wanted: bool,
}

fn detect_drivers() -> Vec<Driver> {
    [
        ("VB-CABLE", tr!("Micrófono virtual (lo que oye Discord)", "Virtual microphone (what Discord hears)"), "VBAudioVACMME", "vbmmecable64", "VBCABLE_Setup_x64.exe", "VBCABLE_Driver_Pack46.zip", "cable"),
        ("Hi-Fi Cable", tr!("Salida del canal Juego", "Game channel output"), "VBAudioHFVAIOMME", "vbhfvaio64", "HiFiCableAsioBridgeSetup.exe", "HiFiCableAsioBridgeSetup_v1007.zip", "hifi"),
        ("Voicemeeter", tr!("Salidas de Chat, Media y Aux", "Chat, Media and Aux outputs"), "VBVoicemeeterVAIOMME", "vbvoicemeetervaio64", "Voicemeeter8Setup.exe", "Voicemeeter8Setup_v3134.zip", "voicemeeter"),
    ]
    .into_iter()
    .map(|(name, purpose, service, package, setup, download, task)| Driver {
        name,
        purpose,
        service,
        setup,
        download,
        task,
        installed: driver_installed(service, package),
        wanted: true,
    })
    .collect()
}

/// Un driver está instalado si tiene su servicio en el registro Y su paquete en el almacén de drivers
/// de Windows. Solo con el servicio no basta: al borrar los drivers a mano (pnputil, el desinstalador
/// de VB-Audio) la clave del servicio se queda huérfana y parecería instalado sin estarlo.
fn driver_installed(service: &str, package_prefix: &str) -> bool {
    sys::key_exists(&format!("SYSTEM\\CurrentControlSet\\Services\\{service}")) && in_driver_store(package_prefix)
}

/// ¿Hay en `%SystemRoot%\System32\DriverStore\FileRepository` una carpeta que empiece por `prefix`?
fn in_driver_store(prefix: &str) -> bool {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let repo = std::path::Path::new(&root).join("System32").join("DriverStore").join("FileRepository");
    std::fs::read_dir(repo)
        .map(|dir| dir.flatten().any(|e| e.file_name().to_string_lossy().to_ascii_lowercase().starts_with(prefix)))
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------------------------
// Progreso de la instalación (lo actualiza el hilo que lee el registro de Inno)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum ItemState {
    Pending,
    Running,
    Done,
}

#[derive(Clone)]
struct Item {
    label: String,
    detail: String,
    state: ItemState,
    /// Instalador de driver al que corresponde (para reconocerlo en el registro).
    setup: Option<&'static str>,
    /// Paquete del driver en vb-audio.com (para reconocer su descarga en el registro).
    download: Option<&'static str>,
    /// Se está descargando (antes de copiar archivos; Inno baja los paquetes al preparar).
    downloading: bool,
    /// Detalle original, para volver a él al acabar la descarga.
    base_detail: String,
}

#[derive(Default)]
struct Progress {
    items: Vec<Item>,
    files: usize,
    /// Paquete cuya descarga falló (Inno aborta toda la instalación).
    failed_download: Option<&'static str>,
    result: Option<Result<bool, String>>,
    log: Option<PathBuf>,
}

const ITEM_ADMIN: usize = 0;
const ITEM_FILES: usize = 1;
const ITEM_SHORTCUTS: usize = 2;

impl Progress {
    fn new(drivers: &[&Driver]) -> Self {
        let item = |label: &str, detail: &str, setup, download| Item { label: label.into(), detail: detail.into(), state: ItemState::Pending, setup, download, downloading: false, base_detail: detail.into() };
        let mut items = vec![
            item(tr!("Permisos de administrador", "Administrator rights"), tr!("Acepta el aviso de Windows", "Accept the Windows prompt"), None, None),
            item(tr!("Copiando Rust Sonar", "Copying Rust Sonar"), tr!("Archivos de programa", "Program Files"), None, None),
            item(tr!("Menú Inicio y desinstalador", "Start menu and uninstaller"), tr!("Accesos directos", "Shortcuts"), None, None),
        ];
        for d in drivers {
            items.push(item(&trf!("Instalando {}", "Installing {}", d.name), d.purpose, Some(d.setup), Some(d.download)));
        }
        items[ITEM_ADMIN].state = ItemState::Running;
        Self { items, ..Default::default() }
    }

    /// Marca `i` como en curso y todo lo anterior como hecho.
    fn start(&mut self, i: usize) {
        for (j, item) in self.items.iter_mut().enumerate() {
            if j < i {
                item.state = ItemState::Done;
            } else if j == i && item.state == ItemState::Pending {
                item.state = ItemState::Running;
            }
        }
    }

    fn finish_all(&mut self) {
        for item in &mut self.items {
            item.state = ItemState::Done;
        }
    }

    /// Termina el paso de descarga: los drivers vuelven a "pendiente" hasta que se ejecute su instalador.
    fn end_downloads(&mut self) {
        for item in self.items.iter_mut().filter(|it| it.downloading) {
            item.downloading = false;
            item.state = ItemState::Pending;
            item.detail = item.base_detail.clone();
        }
    }

    /// Interpreta una línea del registro de Inno Setup.
    fn on_log_line(&mut self, line: &str) {
        if line.contains("Downloading temporary file from") {
            self.end_downloads();
            if let Some(item) = self.items.iter_mut().find(|it| it.download.is_some_and(|z| line.contains(z))) {
                item.downloading = true;
                item.state = ItemState::Running;
                item.detail = tr!("Descargando de vb-audio.com…", "Downloading from vb-audio.com…").into();
            }
            return;
        }
        // Texto fijo de Inno (no se traduce con /LANG): sin red, o el paquete ya no es el esperado.
        if line.contains("PrepareToInstall failed:") {
            self.failed_download = self.items.iter().find(|it| it.downloading).and_then(|it| it.download);
            return;
        }
        if line.contains("Dest filename:") || line.contains("Start extracting archive") {
            self.end_downloads();
        }
        if line.contains("Dest filename:") {
            if line.to_ascii_lowercase().ends_with(".lnk") {
                self.start(ITEM_SHORTCUTS);
            } else {
                self.files += 1;
                self.start(ITEM_FILES);
            }
        } else if line.contains("Filename:") {
            let found = self.items.iter().position(|it| it.setup.is_some_and(|s| line.contains(s)));
            if let Some(i) = found {
                self.start(i);
                if self.items[i].setup == Some("Voicemeeter8Setup.exe") {
                    self.items[i].detail = tr!("Pulsa «Install» en su ventana y después OK", "Press “Install” in its window, then OK").into();
                }
            }
        } else if line.contains("Process exit code:") {
            if let Some(item) = self.items.iter_mut().find(|it| it.setup.is_some() && it.state == ItemState::Running) {
                item.state = ItemState::Done;
            }
        }
    }

    /// Fracción completada (0..1) para la barra.
    fn fraction(&self) -> f32 {
        if self.result.as_ref().is_some_and(|r| r.is_ok()) {
            return 1.0;
        }
        let n = self.items.len() as f32;
        let mut done = 0.0;
        for (i, item) in self.items.iter().enumerate() {
            done += match item.state {
                ItemState::Done => 1.0,
                // Copiando: avanza con cada archivo; el resto, medio paso mientras está en curso.
                ItemState::Running if i == ITEM_FILES => (self.files as f32 / 40.0).min(0.9),
                ItemState::Running => 0.45,
                ItemState::Pending => 0.0,
            };
        }
        (done / n).clamp(0.02, 0.98)
    }

    fn current(&self) -> Option<&Item> {
        self.items.iter().rev().find(|it| it.state == ItemState::Running)
    }
}

fn exit_message(code: u32) -> String {
    match code {
        2 | 5 => tr!("Se canceló la instalación.", "The installation was cancelled.").into(),
        7 => tr!("No se pudo preparar la instalación. Cierra Rust Sonar si está abierto y vuelve a intentarlo.", "Couldn't prepare the installation. Close Rust Sonar if it's open and try again.").into(),
        3 | 4 => tr!("Hubo un error durante la instalación. El registro tiene los detalles.", "Something went wrong during the installation. The log has the details.").into(),
        c => trf!("El instalador terminó con el código {c}. El registro tiene los detalles.", "The installer exited with code {c}. The log has the details."),
    }
}

fn download_message(package: &str) -> String {
    trf!(
        "No se pudo descargar {package} de vb-audio.com, o el archivo no es el esperado. Comprueba tu conexión y busca una versión más nueva de Rust Sonar. También puedes desmarcar ese cable e instalar el resto.",
        "Couldn't download {package} from vb-audio.com, or the file isn't the expected one. Check your connection and look for a newer version of Rust Sonar. You can also untick that cable and install the rest."
    )
}

/// Tema guardado en la configuración del usuario, si ya tenía Rust Sonar.
fn saved_theme() -> Option<Theme> {
    let path = Path::new(&std::env::var_os("APPDATA")?).join("RustSonar").join("config.json");
    theme_in(&std::fs::read_to_string(path).ok()?)
}

/// Busca `"theme": "…"` (dentro de un texto las comillas irían escapadas). Sigue buscando si no es un
/// tema: también podría ser una app llamada «theme» en la lista de canales.
fn theme_in(config: &str) -> Option<Theme> {
    config.split("\"theme\"").skip(1).find_map(|rest| {
        let value = rest.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
        Theme::from_id(value.split('"').next()?)
    })
}

/// Guarda el tema elegido con la app recién instalada, que es quien sabe escribir su configuración.
/// Se hace al final: al actualizar, la versión que estaba abierta guarda la suya al cerrarse. Si
/// falla no se estropea nada: el tema se puede elegir en Ajustes.
fn save_theme(dir: &str, theme: Theme) {
    if saved_theme() != Some(theme) {
        let _ = std::process::Command::new(Path::new(dir).join("rust_sonar.exe")).args(["--set-theme", theme.id()]).status();
    }
}

/// Hilo de instalación: extrae el instalador interno, lo lanza elevado y sigue su registro.
fn run_install(tasks: String, dir: String, theme: Theme, progress: Arc<Mutex<Progress>>) {
    let result = (|| -> Result<bool, String> {
        let tmp = std::env::temp_dir();
        let exe = tmp.join(format!("RustSonar-Setup-{}.exe", std::process::id()));
        let log = tmp.join(format!("RustSonar-Instalacion-{}.log", std::process::id()));
        std::fs::write(&exe, PAYLOAD).map_err(|e| trf!("No se pudo preparar el instalador: {e}", "Couldn't prepare the installer: {e}"))?;
        progress.lock().unwrap().log = Some(log.clone());
        let params = format!("/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS=\"{tasks}\" /DIR=\"{dir}\" /LOG=\"{}\" /LANG={}", log.display(), if en() { "en" } else { "es" });
        let proc = sys::Elevated::spawn(&exe, &params);
        let proc = match proc {
            Ok(p) => p,
            Err(e) => {
                let _ = std::fs::remove_file(&exe);
                return Err(e);
            }
        };
        progress.lock().unwrap().start(ITEM_FILES);

        let mut seen = 0usize;
        let code = loop {
            let finished = proc.wait(150);
            if let Ok(bytes) = std::fs::read(&log) {
                let text = String::from_utf8_lossy(&bytes);
                let lines: Vec<&str> = text.lines().collect();
                // La última línea puede estar a medias: solo se leen las completas (salvo al terminar).
                let complete = if finished.is_some() { lines.len() } else { lines.len().saturating_sub(1) };
                if complete > seen {
                    let mut p = progress.lock().unwrap();
                    for line in &lines[seen..complete] {
                        p.on_log_line(line);
                    }
                    seen = complete;
                }
            }
            if let Some(code) = finished {
                break code;
            }
        };
        let _ = std::fs::remove_file(&exe);
        if code != 0 {
            let failed = progress.lock().unwrap().failed_download;
            return Err(failed.map_or_else(|| exit_message(code), download_message));
        }
        save_theme(&dir, theme);
        let restart = std::fs::read(&log).map(|b| String::from_utf8_lossy(&b).contains("Need to restart Windows? Yes")).unwrap_or(false);
        Ok(restart)
    })();
    let mut p = progress.lock().unwrap();
    if result.is_ok() {
        p.finish_all();
    }
    p.result = Some(result);
}

// ---------------------------------------------------------------------------------------------
// Asistente
// ---------------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------------
// Fondo interactivo: foco que sigue al ratón, rejilla de puntos, ondas de sonar y partículas
// ---------------------------------------------------------------------------------------------

/// Velocidad (px/s) y vida (s) de una onda de sonar.
const RIPPLE_SPEED: f32 = 430.0;
const RIPPLE_LIFE: f32 = 1.9;
/// Separación de la rejilla de puntos del fondo.
const DOT_GAP: f32 = 22.0;
/// Radio de influencia del cursor sobre los puntos.
const CURSOR_REACH: f32 = 150.0;

struct Ripple {
    pos: Pos2,
    start: f64,
    color: Color32,
    strength: f32,
}

struct Particle {
    pos: Pos2,
    vel: Vec2,
    color: Color32,
    born: f64,
    life: f32,
    size: f32,
    angle: f32,
    spin: f32,
}

/// Estado de los efectos del fondo, compartido por el panel de marca y el de contenido para que una
/// onda cruce toda la ventana.
#[derive(Default)]
struct Fx {
    /// Foco suavizado (persigue al cursor) y su intensidad (0 con el ratón fuera de la ventana).
    spot: Option<Pos2>,
    spot_a: f32,
    ripples: Vec<Ripple>,
    particles: Vec<Particle>,
    /// Próxima onda automática desde el logo.
    next_ping: f64,
    /// Centro del logo (lo apunta el panel de marca al dibujarlo).
    logo: Option<Pos2>,
    seed: u32,
    /// Ya salió el confeti de la pantalla final.
    burst_done: bool,
}

impl Fx {
    fn rand(&mut self) -> f32 {
        // xorshift: basta para repartir partículas.
        let mut x = if self.seed == 0 { 0x9e37_79b9 } else { self.seed };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    fn ping(&mut self, pos: Pos2, time: f64, color: Color32, strength: f32) {
        self.ripples.push(Ripple { pos, start: time, color, strength });
    }

    /// Explosión de confeti con los colores de los canales.
    fn burst(&mut self, pos: Pos2, time: f64, n: usize, speed: f32) {
        for _ in 0..n {
            let a = self.rand() * std::f32::consts::TAU;
            let v = speed * (0.35 + 0.65 * self.rand());
            let color = channels()[(self.rand() * channels().len() as f32) as usize % channels().len()].2;
            let p = Particle {
                pos,
                vel: vec2(a.cos(), a.sin() * 0.8 - 0.55) * v,
                color,
                born: time,
                life: 1.4 + self.rand() * 1.1,
                size: 3.0 + self.rand() * 4.0,
                angle: self.rand() * 6.0,
                spin: (self.rand() - 0.5) * 14.0,
            };
            self.particles.push(p);
        }
    }

    /// Un paso de la simulación: cursor, clics, ondas automáticas y partículas.
    fn update(&mut self, ctx: &egui::Context) {
        let (time, dt, hover, pressed, press_pos) = ctx.input(|i| (i.time, i.stable_dt.min(0.05), i.pointer.hover_pos(), i.pointer.primary_pressed(), i.pointer.interact_pos()));
        // Solo para revisar los efectos en capturas: `RUST_SONAR_SETUP_POINTER=x,y` hace de ratón
        // quieto en ese punto y lanza una onda desde él cada 1,2 s.
        let fake = demo_pointer();
        let hover = hover.or(fake);
        if let Some(f) = fake {
            if self.ripples.last().is_none_or(|r| time - r.start > 1.2) {
                self.ping(f, time, pal().accent, 1.0);
            }
        }
        match hover {
            Some(h) => {
                let s = self.spot.get_or_insert(h);
                *s += (h - *s) * (dt * 10.0).min(1.0);
                self.spot_a += (1.0 - self.spot_a) * (dt * 6.0).min(1.0);
            }
            None => self.spot_a -= self.spot_a * (dt * 4.0).min(1.0),
        }
        if pressed {
            if let Some(p) = press_pos {
                self.ping(p, time, pal().accent, 1.0);
            }
        }
        if time >= self.next_ping {
            if let Some(logo) = self.logo {
                if self.next_ping > 0.0 {
                    self.ping(logo, time, pal().accent, 0.55);
                }
            }
            self.next_ping = time + 4.5;
        }
        self.ripples.retain(|r| ((time - r.start) as f32) < RIPPLE_LIFE);
        for p in &mut self.particles {
            p.vel.y += 620.0 * dt;
            p.vel *= 1.0 - 0.9 * dt;
            p.pos += p.vel * dt;
            p.angle += p.spin * dt;
        }
        self.particles.retain(|p| ((time - p.born) as f32) < p.life);
    }

    /// Cuánto brilla y hacia dónde se desplaza un punto en `pos` (cursor + ondas).
    fn field(&self, pos: Pos2, time: f64) -> (f32, Vec2) {
        let mut glow = 0.0;
        let mut push = Vec2::ZERO;
        if let Some(s) = self.spot {
            let d = pos - s;
            let dist = d.length();
            let f = (1.0 - dist / CURSOR_REACH).max(0.0);
            let f = f * f * self.spot_a;
            glow += f;
            if dist > 0.5 {
                push += d / dist * 8.0 * f;
            }
        }
        for r in &self.ripples {
            let age = (time - r.start) as f32;
            let d = pos - r.pos;
            let dist = d.length();
            let band = (1.0 - (dist - age * RIPPLE_SPEED).abs() / 28.0).max(0.0) * (1.0 - age / RIPPLE_LIFE).max(0.0) * r.strength;
            glow += band;
            if dist > 0.5 {
                push += d / dist * 6.0 * band;
            }
        }
        (glow.min(1.0), push)
    }
}

fn demo_pointer() -> Option<Pos2> {
    static P: std::sync::OnceLock<Option<Pos2>> = std::sync::OnceLock::new();
    *P.get_or_init(|| {
        let v = std::env::var("RUST_SONAR_SETUP_POINTER").ok()?;
        let (x, y) = v.split_once(',')?;
        Some(pos2(x.trim().parse().ok()?, y.trim().parse().ok()?))
    })
}

/// Fondo de un panel: color base, foco del cursor, rejilla de puntos y ondas de sonar.
fn paint_background(p: &egui::Painter, rect: Rect, fx: &Fx, time: f64, base: Color32, dots: f32) {
    p.rect_filled(rect, CornerRadius::ZERO, pal().bg);
    if pal().glass {
        // Las luces son de toda la ventana: cada panel pinta el trozo que le toca.
        let screen = p.ctx().content_rect();
        let side = screen.width().max(screen.height());
        let clipped = p.with_clip_rect(rect);
        for ((x, y, radius, alpha), color) in palette::LIGHTS.into_iter().zip(pal().channels) {
            clipped.add(palette::light(screen.min + screen.size() * vec2(x, y), side * radius, color, alpha));
        }
    }
    if base != pal().bg {
        p.rect_filled(rect, CornerRadius::ZERO, base);
    }
    if let Some(s) = fx.spot {
        // Foco: círculos concéntricos casi transparentes = degradado radial.
        for k in 0..16 {
            let f = k as f32 / 16.0;
            p.circle_filled(s, 12.0 + 300.0 * (1.0 - f), pal().ink((3.0 * fx.spot_a) as u8));
        }
    }
    // Rejilla alineada a la ventana (no al panel) para que los puntos sigan de un panel al otro.
    let (x0, y0) = ((rect.left() / DOT_GAP).ceil() * DOT_GAP, (rect.top() / DOT_GAP).ceil() * DOT_GAP);
    let mut y = y0;
    while y < rect.bottom() {
        let mut x = x0;
        while x < rect.right() {
            let (glow, push) = fx.field(pos2(x, y), time);
            let a = dots * (0.07 + 0.6 * glow);
            p.circle_filled(pos2(x, y) + push, 0.9 + 1.0 * glow, pal().ink((a * 255.0) as u8));
            x += DOT_GAP;
        }
        y += DOT_GAP;
    }
    for r in &fx.ripples {
        let age = (time - r.start) as f32;
        let k = (1.0 - age / RIPPLE_LIFE).max(0.0).powi(2) * r.strength;
        let rad = age * RIPPLE_SPEED;
        p.circle_stroke(r.pos, rad, Stroke::new(1.5, r.color.gamma_multiply(0.30 * k)));
        p.circle_stroke(r.pos, rad * 0.72, Stroke::new(1.0, r.color.gamma_multiply(0.14 * k)));
    }
}

/// Ondas de colores con resplandor (una por canal). Crecen donde está el cursor.
fn paint_waves(p: &egui::Painter, band: Rect, fx: &Fx, time: f64) {
    let t = time as f32;
    let near = fx.spot.filter(|s| band.expand(90.0).contains(*s));
    for (i, (_, _, color)) in channels().iter().enumerate() {
        let fi = i as f32;
        let pts: Vec<Pos2> = (0..=90)
            .map(|k| {
                let u = k as f32 / 90.0;
                let x = band.left() + band.width() * u;
                let bump = near.map_or(0.0, |s| (-((x - s.x) / 110.0).powi(2)).exp() * fx.spot_a);
                // Se apagan hacia los bordes para no cortar en seco.
                let env = (u * std::f32::consts::PI).sin().max(0.0).powf(0.7);
                let amp = (8.0 + fi * 3.0 + 30.0 * bump) * env;
                let y = band.center().y + (fi - 2.0) * 5.0 + amp * (x * 0.011 * (1.0 + fi * 0.13) + t * (0.55 + fi * 0.17) + fi * 1.3).sin();
                pos2(x, y)
            })
            .collect();
        for (w, a) in [(9.0, 0.035), (5.0, 0.07), (2.6, 0.14)] {
            p.add(Shape::line(pts.clone(), Stroke::new(w, color.gamma_multiply(a))));
        }
        p.add(Shape::line(pts, Stroke::new(1.4, color.gamma_multiply(0.55))));
    }
}

/// Confeti (rectangulitos que giran) por encima de todo.
fn paint_particles(ctx: &egui::Context, fx: &Fx, time: f64) {
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("confeti")));
    for q in &fx.particles {
        let age = ((time - q.born) as f32 / q.life).clamp(0.0, 1.0);
        let fade = 1.0 - age.powi(3);
        let (s, c) = q.angle.sin_cos();
        let half = vec2(q.size, q.size * 0.45);
        // Se ve girar en 3D: el ancho aparente oscila.
        let w = half.x * (q.angle * 1.7).cos().abs().max(0.25);
        let corners = [vec2(-w, -half.y), vec2(w, -half.y), vec2(w, half.y), vec2(-w, half.y)];
        let pts: Vec<Pos2> = corners.iter().map(|v| q.pos + vec2(v.x * c - v.y * s, v.x * s + v.y * c)).collect();
        p.add(Shape::convex_polygon(pts, q.color.gamma_multiply(fade), Stroke::NONE));
    }
}

/// Entrada escalonada: 0→1 para el elemento `idx` de una página que empezó en `since`.
fn stagger(since: Instant, idx: usize) -> f32 {
    let t = ((since.elapsed().as_secs_f32() - 0.06 - idx as f32 * 0.055) / 0.42).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Dibuja `add` con la entrada `e` (0..1): aparece y sube unos píxeles.
fn reveal<R>(ui: &mut Ui, e: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.multiply_opacity(e);
        ui.with_visual_transform(TSTransform::from_translation(vec2(0.0, (1.0 - e) * 14.0)), add).inner
    })
    .inner
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Page {
    Welcome,
    Look,
    Options,
    Installing,
    Done,
}

const STEPS: [(Page, &str); 5] = [(Page::Welcome, "Bienvenida"), (Page::Look, "Aspecto"), (Page::Options, "Opciones"), (Page::Installing, "Instalación"), (Page::Done, "Listo")];

struct Setup {
    page: Page,
    page_since: Instant,
    drivers: Vec<Driver>,
    /// Tema elegido para la app (el instalador también se pinta con él).
    theme: Theme,
    autostart: bool,
    desktop: bool,
    dir: String,
    upgrade: bool,
    progress: Arc<Mutex<Progress>>,
    /// Valor mostrado de la barra (persigue al real con suavidad).
    shown: f32,
    /// Efectos del fondo (ratón, ondas, confeti).
    fx: Fx,
    /// Sentido de la última transición: 1 = adelante (entra por la derecha), -1 = atrás.
    nav_dir: f32,
}

impl Setup {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        let theme = Theme::forced().or_else(saved_theme).unwrap_or_default();
        apply_theme(&cc.egui_ctx, theme);
        let upgrade = sys::key_exists(UNINSTALL_KEY);
        let default_dir = std::env::var("ProgramW6432").or_else(|_| std::env::var("ProgramFiles")).unwrap_or_else(|_| "C:\\Program Files".into());
        let dir = sys::read_string(UNINSTALL_KEY, "InstallLocation")
            .map(|d| d.trim_end_matches('\\').to_string())
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| format!("{default_dir}\\Rust Sonar"));
        let mut setup = Self {
            page: Page::Welcome,
            page_since: Instant::now(),
            drivers: detect_drivers(),
            theme,
            autostart: true,
            desktop: false,
            dir,
            upgrade,
            progress: Arc::new(Mutex::new(Progress::default())),
            shown: 0.0,
            fx: Fx::default(),
            nav_dir: 1.0,
        };
        // Al actualizar, lo que falta es lo que no se quiso instalar: no se añade sin pedirlo.
        if upgrade && setup.drivers.iter().any(|d| d.installed) {
            setup.drivers.iter_mut().for_each(|d| d.wanted = false);
        }
        setup.demo();
        // Prueba de extremo a extremo sin pulsar nada (instala de verdad con las opciones por defecto).
        if std::env::var("RUST_SONAR_SETUP_AUTO").as_deref() == Ok("1") {
            setup.start_install();
        }
        setup
    }

    /// Solo para revisar el diseño sin instalar nada:
    /// `RUST_SONAR_SETUP_DEMO=bienvenida|aspecto|opciones|solo-micro|instalando|listo|reinicio|error`.
    fn demo(&mut self) {
        let Ok(page) = std::env::var("RUST_SONAR_SETUP_DEMO") else { return };
        // Simula un PC sin drivers para ver todos los estados.
        for d in &mut self.drivers {
            d.installed = d.name == "VB-CABLE" && page != "solo-micro";
            d.wanted = page != "solo-micro" || d.task == "cable";
        }
        let drivers: Vec<&Driver> = self.drivers.iter().filter(|d| !d.installed).collect();
        let mut p = Progress::new(&drivers);
        match page.as_str() {
            "aspecto" => self.page = Page::Look,
            "opciones" | "solo-micro" => self.page = Page::Options,
            "instalando" => {
                p.files = 40;
                p.start(4);
                p.items[4].detail = tr!("Pulsa «Install» en su ventana y después OK", "Press “Install” in its window, then OK").into();
                self.page = Page::Installing;
                self.shown = p.fraction();
            }
            "listo" | "reinicio" => {
                p.finish_all();
                p.result = Some(Ok(page == "reinicio"));
                self.page = Page::Done;
            }
            "error" => {
                p.result = Some(Err(exit_message(7)));
                self.page = Page::Done;
            }
            _ => {}
        }
        self.progress = Arc::new(Mutex::new(p));
    }

    fn go(&mut self, page: Page) {
        self.nav_dir = if page >= self.page { 1.0 } else { -1.0 };
        self.page = page;
        self.page_since = Instant::now();
    }

    fn missing_drivers(&self) -> Vec<&Driver> {
        self.drivers.iter().filter(|d| !d.installed).collect()
    }

    fn start_install(&mut self) {
        let drivers: Vec<&Driver> = self.missing_drivers().into_iter().filter(|d| d.wanted).collect();
        let mut tasks: Vec<&str> = drivers.iter().map(|d| d.task).collect();
        if self.autostart {
            tasks.push("autostart");
        }
        if self.desktop {
            tasks.push("desktopicon");
        }
        self.progress = Arc::new(Mutex::new(Progress::new(&drivers)));
        self.shown = 0.0;
        let (progress, tasks, dir) = (self.progress.clone(), tasks.join(","), self.dir.trim().trim_end_matches('\\').to_string());
        let theme = self.theme;
        std::thread::spawn(move || run_install(tasks, dir, theme, progress));
        self.go(Page::Installing);
    }
}

impl eframe::App for Setup {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        if self.page == Page::Installing && self.progress.lock().unwrap().result.is_some() {
            self.go(Page::Done);
        }
        self.fx.update(ui.ctx());
        let time = ui.input(|i| i.time);

        egui::Panel::left("brand")
            .exact_size(260.0)
            .resizable(false)
            .frame(egui::Frame::new().inner_margin(Margin { left: 28, right: 24, top: 30, bottom: 24 }))
            .show(ui, |ui| {
                paint_background(ui.painter(), ui.clip_rect(), &self.fx, time, pal().sidebar, 0.75);
                let r = ui.clip_rect();
                ui.painter().vline(r.right() - 0.5, r.y_range(), Stroke::new(1.0, pal().border));
                self.brand(ui)
            });

        egui::CentralPanel::no_frame().show(ui, |ui| {
            let full = ui.max_rect();
            paint_background(ui.painter(), full, &self.fx, time, pal().bg, 1.0);
            paint_waves(ui.painter(), Rect::from_min_max(pos2(full.left(), full.bottom() - 150.0), pos2(full.right(), full.bottom() - 40.0)), &self.fx, time);
            self.title_bar(ui, full);
            let content = Rect::from_min_max(pos2(full.left() + 44.0, full.top() + 52.0), pos2(full.right() - 44.0, full.bottom() - 32.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(content).layout(Layout::top_down(Align::Min)));
            // Transición de página: entra deslizándose desde el lado hacia el que se avanza.
            let t = (self.page_since.elapsed().as_secs_f32() / 0.45).min(1.0);
            let ease = 1.0 - (1.0 - t).powi(4);
            child.multiply_opacity(ease);
            let shift = TSTransform::from_translation(vec2(self.nav_dir * (1.0 - ease) * 42.0, 0.0));
            child.with_visual_transform(shift, |ui| match self.page {
                Page::Welcome => self.welcome(ui),
                Page::Look => self.look(ui),
                Page::Options => self.options(ui),
                Page::Installing => self.installing(ui),
                Page::Done => self.done(ui),
            });
        });

        paint_particles(ui.ctx(), &self.fx, time);

        // Borde fino de la ventana.
        let screen = ui.ctx().content_rect();
        ui.ctx()
            .layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("border")))
            .rect_stroke(screen, CornerRadius::ZERO, Stroke::new(1.0, pal().border_strong), StrokeKind::Inside);
    }
}

impl Setup {
    // ----- Panel de marca --------------------------------------------------------------------

    fn brand(&mut self, ui: &mut Ui) {
        // Arrastrar la ventana desde el panel.
        let r = ui.max_rect().expand2(vec2(28.0, 30.0));
        if ui.interact(r, ui.scope_id().with("drag_brand"), Sense::drag()).drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        // Logo: «suena» (barras que se mueven y ondas de sonar); al pasar el ratón se anima más y al
        // hacer clic lanza una onda grande con confeti.
        let (rect, resp) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::click());
        let energy = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.35);
        let time = ui.input(|i| i.time);
        self.fx.logo = Some(rect.center());
        paint_logo(ui.painter(), rect.center(), 28.0 * (1.0 + 0.06 * energy), time as f32, energy);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            self.fx.ping(rect.center(), time, pal().accent, 1.4);
            self.fx.burst(rect.center(), time, 26, 320.0);
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Rust Sonar").font(semibold(24.0)).color(pal().text));
        ui.label(RichText::new(format!("{} · v{VERSION}", if self.upgrade { tr!("Actualización", "Update") } else { tr!("Instalador", "Installer") })).font(mono(12.0)).color(pal().text_3));
        ui.add_space(34.0);

        // Pasos. La línea entre ellos se rellena con una animación al avanzar.
        let current = self.page;
        let index = STEPS.iter().position(|(p, _)| *p == current).unwrap_or(0) as f32;
        let fill = ui.ctx().animate_value_with_time(ui.make_persistent_id("steps"), index, 0.6);
        let mut idx = 0usize;
        let failed = self.page == Page::Done && self.progress.lock().unwrap().result.as_ref().is_some_and(|r| r.is_err());
        let mut prev: Option<Pos2> = None;
        for (page, step) in STEPS {
            let label = self::label(step);
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
            let c = pos2(row.left() + 13.0, row.center().y);
            let p = ui.painter();
            if let Some(pc) = prev {
                let (a, b) = (pos2(pc.x, pc.y + 14.0), pos2(c.x, c.y - 14.0));
                p.line_segment([a, b], Stroke::new(2.0, pal().border_strong));
                let k = (fill - (idx as f32 - 1.0)).clamp(0.0, 1.0);
                if k > 0.0 {
                    let end = a + (b - a) * k;
                    p.line_segment([a, end], Stroke::new(5.0, pal().accent.gamma_multiply(0.12)));
                    p.line_segment([a, end], Stroke::new(2.0, pal().accent));
                }
            }
            idx += 1;
            let (text_color, font) = if page == current { (pal().text, semibold(14.5)) } else if page < current { (pal().text_2, medium(14.0)) } else { (pal().text_3, medium(14.0)) };
            if page < current || (page == Page::Done && current == Page::Done && !failed) {
                p.circle_filled(c, 12.0, pal().accent);
                p.text(c, Align2::CENTER_CENTER, icons::CHECK, icon(13.0), pal().on_accent);
            } else if page == current {
                let color = if failed { pal().danger } else { pal().accent };
                let t = ui.input(|i| i.time) as f32;
                let pulse = (t * 2.4).sin() * 0.5 + 0.5;
                p.circle_filled(c, 12.0 + 4.0 * pulse, color.gamma_multiply(0.10));
                // Onda que sale del paso actual.
                let ph = (t * 0.7).fract();
                p.circle_stroke(c, 11.0 + 14.0 * ph, Stroke::new(1.2, color.gamma_multiply(0.5 * (1.0 - ph).powi(2))));
                p.circle_stroke(c, 11.0, Stroke::new(2.0, color));
                p.circle_filled(c, 4.5, color);
            } else {
                p.circle_stroke(c, 11.0, Stroke::new(1.5, pal().border_strong));
            }
            p.text(pos2(row.left() + 38.0, c.y), Align2::LEFT_CENTER, label, font, text_color);
            prev = Some(c);
        }

        // Abajo: franja de canales y firma.
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(icons::SEAL).font(icon(14.0)).color(pal().text_2));
                ui.label(RichText::new(tr!("Firmado por kilorito", "Signed by kilorito")).font(mono(11.5)).color(pal().text_3));
            });
            ui.add_space(14.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
            let t = ui.input(|i| i.time) as f32;
            let hover_x = resp.hover_pos().map(|p| p.x);
            let boost = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.3);
            for (i, (_, _, color)) in channels().iter().enumerate() {
                // Barras que "suenan" como un vúmetro; con el ratón encima suben las más cercanas.
                let x = rect.left() + i as f32 * 22.0;
                let near = hover_x.map_or(0.0, |hx| (-((hx - x - 7.0) / 30.0).powi(2)).exp());
                let speed = 1.0 + boost * 1.4;
                let h = 12.0 + (24.0 + 14.0 * near * boost) * (0.5 + 0.5 * (t * speed * (1.3 + i as f32 * 0.37) + i as f32 * 1.7).sin()).powf(1.5);
                let bar = Rect::from_min_max(pos2(x, rect.bottom() - h), pos2(x + 14.0, rect.bottom()));
                ui.painter().rect_filled(bar.expand(3.0), CornerRadius::same(6), color.gamma_multiply(0.10 + 0.10 * boost));
                ui.painter().rect_filled(bar, CornerRadius::same(4), *color);
            }
        });
    }

    // ----- Barra de título -------------------------------------------------------------------

    fn title_bar(&mut self, ui: &mut Ui, full: Rect) {
        let bar = Rect::from_min_size(full.min, vec2(full.width(), 40.0));
        if ui.interact(bar, ui.scope_id().with("drag_title"), Sense::drag()).drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let installing = self.page == Page::Installing;
        let close = Rect::from_min_size(pos2(full.right() - 46.0, full.top()), vec2(46.0, 36.0));
        let min = close.translate(vec2(-46.0, 0.0));
        if window_button(ui, min, icons::MINIMIZE, false, true).clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        let r = window_button(ui, close, icons::CLOSE, true, !installing);
        if r.clicked() && !installing {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if installing {
            r.on_hover_text(tr!("Espera a que termine la instalación", "Wait for the installation to finish"));
        }
    }

    // ----- Páginas ---------------------------------------------------------------------------

    fn welcome(&mut self, ui: &mut Ui) {
        let since = self.page_since;
        reveal(ui, stagger(since, 0), |ui| pill(ui, &trf!("v{VERSION} · Windows 10 y 11", "v{VERSION} · Windows 10 and 11"), pal().accent));
        ui.add_space(6.0);
        let title = if self.upgrade { tr!("Actualizar Rust Sonar", "Update Rust Sonar") } else { tr!("Bienvenido a Rust Sonar", "Welcome to Rust Sonar") };
        reveal(ui, stagger(since, 1), |ui| ui.label(RichText::new(title).font(semibold(30.0)).color(pal().text)));
        let text = if self.upgrade {
            tr!("Ya tienes Rust Sonar instalado. Se actualizará a esta versión conservando tu configuración, tus presets y tus dispositivos.", "Rust Sonar is already installed. It will be updated to this version, keeping your settings, presets and devices.")
        } else {
            tr!("Mezcla el juego, el chat, la música y tu micro por separado, con ecualizador, ChatMix y limpieza de voz con IA. Todo en tu PC, sin cuentas.", "Mix your game, chat, music and mic separately, with EQ, ChatMix and AI voice cleanup. All on your PC, no accounts.")
        };
        reveal(ui, stagger(since, 2), |ui| ui.label(RichText::new(text).font(regular(14.5)).color(pal().text_2)));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for (i, (name, ic, color)) in channels().into_iter().enumerate() {
                reveal(ui, stagger(since, 3 + i), |ui| channel_chip(ui, ic, label(name), color));
            }
        });
        ui.add_space(14.0);
        for (i, (ic, title, sub)) in [
            (icons::SLIDERS, tr!("Cada app en su canal", "Every app on its own channel"), tr!("Windows enruta solo cada programa al canal que elijas, y lo recuerda.", "Windows routes each program to the channel you pick, and remembers it.")),
            (icons::SPARKLE, tr!("Micrófono con IA", "AI microphone"), tr!("Quita el ruido del teclado y los ventiladores antes de que llegue a Discord.", "Removes keyboard and fan noise before it reaches Discord.")),
            (icons::EQUALIZER, tr!("Ecualizador y audio espacial", "Equalizer and spatial audio"), tr!("Presets, curva en vivo y sonido 7.1 alrededor de tu cabeza.", "Presets, a live curve and 7.1 sound around your head.")),
        ]
        .into_iter()
        .enumerate()
        {
            reveal(ui, stagger(since, 8 + i), |ui| feature_row(ui, ic, title, sub));
        }

        footer(ui, |ui| {
            if primary_button(ui, Some(icons::ARROW_RIGHT), tr!("Empezar", "Get started")).clicked() {
                self.go(Page::Look);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(RichText::new(tr!("Descarga los drivers de VB-Audio (donationware) de vb-audio.com", "Downloads the VB-Audio drivers (donationware) from vb-audio.com")).font(regular(11.5)).color(pal().text_3));
            });
        });
    }

    fn look(&mut self, ui: &mut Ui) {
        let since = self.page_since;
        reveal(ui, stagger(since, 0), |ui| ui.label(RichText::new(tr!("Elige el aspecto", "Choose the look")).font(semibold(26.0)).color(pal().text)));
        reveal(ui, stagger(since, 1), |ui| ui.label(RichText::new(tr!("Así se verá Rust Sonar. Puedes cambiarlo cuando quieras en Ajustes › Apariencia.", "This is how Rust Sonar will look. Change it any time in Settings › Appearance.")).font(regular(13.5)).color(pal().text_2)));
        ui.add_space(18.0);
        let mut picked = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let width = (ui.available_width() - 28.0) / 3.0;
            for (i, t) in Theme::ALL.into_iter().enumerate() {
                if reveal(ui, stagger(since, 2 + i), |ui| palette::tile(ui, t, self.theme == t, width)).clicked() {
                    picked = Some(t);
                }
            }
        });
        ui.add_space(14.0);
        let about = match self.theme {
            Theme::Glass => tr!("Paneles translúcidos sobre luces de los colores de tus canales.", "Translucent panels over lights in your channels' colors."),
            Theme::Dark => tr!("Negro liso y sin adornos: el diseño de las versiones anteriores.", "Plain black, no frills: the design from earlier versions."),
            Theme::Light => tr!("Fondo blanco, para habitaciones con mucha luz.", "White background, for bright rooms."),
        };
        reveal(ui, stagger(since, 5), |ui| ui.label(RichText::new(about).font(regular(13.5)).color(pal().text_2)));

        footer(ui, |ui| {
            if primary_button(ui, Some(icons::ARROW_RIGHT), tr!("Continuar", "Continue")).clicked() {
                self.go(Page::Options);
            }
            if secondary_button(ui, Some(icons::ARROW_LEFT), tr!("Atrás", "Back")).clicked() {
                self.go(Page::Welcome);
            }
        });
        if let Some(t) = picked {
            self.theme = t;
            apply_theme(ui.ctx(), t);
        }
    }

    fn options(&mut self, ui: &mut Ui) {
        let since = self.page_since;
        reveal(ui, stagger(since, 0), |ui| ui.label(RichText::new(tr!("Elige cómo instalarlo", "Choose how to install it")).font(semibold(26.0)).color(pal().text)));
        reveal(ui, stagger(since, 1), |ui| ui.label(RichText::new(tr!("Puedes cambiar todo esto más tarde desde Ajustes.", "You can change all of this later in Settings.")).font(regular(13.5)).color(pal().text_2)));
        ui.add_space(2.0);

        let missing = self.missing_drivers().len();
        reveal(ui, stagger(since, 2), |ui| card(ui, |ui| {
            ui.horizontal(|ui| {
                badge(ui, icons::PLUGS, pal().accent);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(tr!("Cables virtuales", "Virtual cables")).font(semibold(15.0)).color(pal().text));
                    let sub = if missing == 0 { tr!("Ya tienes todos los que hacen falta", "You already have everything you need") } else { tr!("Elige los que vas a usar", "Pick the ones you'll use") };
                    ui.label(RichText::new(sub).font(regular(12.5)).color(pal().text_3));
                });
                if missing > 0 {
                    // Atajos: todo o solo el micro. Para elegir cable a cable, los de cada fila.
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let mic_only = self.drivers.iter().all(|d| d.installed || d.wanted == (d.task == "cable"));
                        let all = self.drivers.iter().all(|d| d.installed || d.wanted);
                        if choice(ui, tr!("Solo micrófono", "Mic only"), mic_only && !all).clicked() {
                            self.drivers.iter_mut().for_each(|d| d.wanted = d.task == "cable");
                        }
                        if choice(ui, tr!("Completo", "Full"), all).clicked() {
                            self.drivers.iter_mut().for_each(|d| d.wanted = true);
                        }
                    });
                }
            });
            ui.spacing_mut().item_spacing.y = 6.0;
            for d in &mut self.drivers {
                ui.horizontal(|ui| {
                    ui.add_space(46.0);
                    ui.label(RichText::new(d.name).font(medium(13.5)).color(pal().text));
                    ui.label(RichText::new(d.purpose).font(regular(12.5)).color(pal().text_3));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if d.installed {
                            pill(ui, tr!("Instalado", "Installed"), pal().ok);
                        } else {
                            toggle(ui, &mut d.wanted);
                        }
                    });
                });
            }
            if self.drivers.iter().any(|d| !d.installed && d.wanted && d.service == "VBVoicemeeterVAIOMME") {
                ui.horizontal(|ui| {
                    ui.add_space(46.0);
                    ui.label(RichText::new(tr!("Voicemeeter abrirá su propia ventana: pulsa «Install».", "Voicemeeter opens its own window: press “Install”.")).font(regular(12.0)).color(pal().text_2));
                });
            }
        }));
        ui.add_space(4.0);
        reveal(ui, stagger(since, 3), |ui| card(ui, |ui| {
            toggle_row(ui, icons::POWER, tr!("Iniciar con Windows", "Start with Windows"), tr!("Arranca en la bandeja, sin abrir la ventana", "Starts in the tray, without opening the window"), &mut self.autostart);
            ui.add_space(6.0);
            toggle_row(ui, icons::DESKTOP, tr!("Acceso directo en el escritorio", "Desktop shortcut"), tr!("Además del menú Inicio", "In addition to the Start menu"), &mut self.desktop);
        }));
        ui.add_space(4.0);
        reveal(ui, stagger(since, 4), |ui| ui.horizontal(|ui| {
            ui.label(RichText::new(icons::FOLDER).font(icon(17.0)).color(pal().text_2));
            ui.label(RichText::new(tr!("Carpeta", "Folder")).font(medium(13.5)).color(pal().text_2));
            ui.add(egui::TextEdit::singleline(&mut self.dir).desired_width(ui.available_width()).margin(vec2(10.0, 7.0)).font(regular(13.5)));
        }));
        // Si se borra la carpeta, al salir del campo vuelve la de siempre (si no, «Instalar» se queda
        // desactivado sin que se vea por qué).
        if self.dir.trim().is_empty() && !ui.ctx().memory(|m| m.focused().is_some()) {
            let base = std::env::var("ProgramW6432").or_else(|_| std::env::var("ProgramFiles")).unwrap_or_else(|_| r"C:\Program Files".into());
            self.dir = format!(r"{base}\Rust Sonar");
        }

        footer(ui, |ui| {
            let label = if self.upgrade { tr!("Actualizar", "Update") } else { tr!("Instalar", "Install") };
            let ok = !self.dir.trim().is_empty();
            if primary_button_enabled(ui, Some(icons::SHIELD), label, ok).on_hover_text(tr!("Windows pedirá permisos de administrador (editor: kilorito)", "Windows will ask for administrator rights (publisher: kilorito)")).clicked() {
                self.start_install();
            }
            if secondary_button(ui, Some(icons::ARROW_LEFT), tr!("Atrás", "Back")).clicked() {
                self.go(Page::Look);
            }
        });
    }

    fn installing(&mut self, ui: &mut Ui) {
        let p = self.progress.lock().unwrap();
        let target = p.fraction();
        let items = p.items.clone();
        let current = p.current().cloned();
        drop(p);
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        self.shown += (target - self.shown) * (dt * 4.0).min(1.0);

        ui.label(RichText::new(if self.upgrade { tr!("Actualizando Rust Sonar", "Updating Rust Sonar") } else { tr!("Instalando Rust Sonar", "Installing Rust Sonar") }).font(semibold(26.0)).color(pal().text));
        let sub = current.as_ref().map(|c| format!("{} · {}", c.label, c.detail)).unwrap_or_else(|| tr!("Preparando…", "Preparing…").into());
        ui.label(RichText::new(sub).font(regular(13.5)).color(pal().text_2));
        ui.add_space(10.0);
        progress_bar(ui, self.shown);
        ui.add_space(14.0);

        let since = self.page_since;
        for (n, item) in items.iter().enumerate() {
            reveal(ui, stagger(since, 2 + n), |ui| ui.horizontal(|ui| {
                ui.set_min_height(30.0);
                let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                match item.state {
                    ItemState::Done => {
                        // Aparece con un pequeño rebote.
                        let t = ui.ctx().animate_bool_with_time(ui.make_persistent_id(("done", n)), true, 0.35);
                        let pop = 1.0 + 0.35 * (t * std::f32::consts::PI).sin();
                        ui.painter().circle_filled(r.center(), 10.0 * t * pop + 4.0 * (1.0 - t), pal().accent.gamma_multiply(0.15 + 0.85 * t));
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, icons::CHECK, icon(12.0 * t.max(0.3)), pal().on_accent);
                    }
                    ItemState::Running => {
                        // Arco que gira.
                        let t = ui.input(|i| i.time) as f32 * 5.0;
                        ui.painter().circle_stroke(r.center(), 9.0, Stroke::new(2.0, pal().accent.gamma_multiply(0.18)));
                        let pts: Vec<Pos2> = (0..=20).map(|k| {
                            let a = t + k as f32 / 20.0 * 4.0;
                            r.center() + vec2(a.cos(), a.sin()) * 9.0
                        }).collect();
                        ui.painter().add(egui::Shape::line(pts, Stroke::new(2.2, pal().accent)));
                    }
                    ItemState::Pending => {
                        ui.painter().circle_stroke(r.center(), 9.0, Stroke::new(1.5, pal().border_strong));
                    }
                }
                let color = match item.state {
                    ItemState::Pending => pal().text_3,
                    _ => pal().text,
                };
                ui.label(RichText::new(&item.label).font(medium(14.0)).color(color));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(&item.detail).font(mono(11.5)).color(pal().text_3));
                });
            }));
        }

        if current.as_ref().is_some_and(|c| c.setup.is_some() && !c.downloading) {
            ui.add_space(10.0);
            notice(ui, icons::SHIELD, pal().accent, tr!("Si Windows pregunta si quieres instalar el software de dispositivo de VB-Audio, pulsa Instalar.", "If Windows asks whether to install VB-Audio's device software, press Install."));
        }
    }

    fn done(&mut self, ui: &mut Ui) {
        let result = self.progress.lock().unwrap().result.clone();
        let log = self.progress.lock().unwrap().log.clone();
        let t = (self.page_since.elapsed().as_secs_f32() / 0.5).min(1.0);
        // Rebote al aparecer.
        let pop = 1.0 + 0.12 * (t * std::f32::consts::PI).sin() * (1.0 - t);
        let ease = 1.0 - (1.0 - t).powi(3);

        let (rect, resp) = ui.allocate_exact_size(vec2(84.0, 84.0), Sense::click());
        let c = rect.center();
        let time = ui.input(|i| i.time);
        if matches!(result, Some(Ok(_))) {
            // Al llegar: confeti con los colores de los canales y una onda de sonar. Clic = otra vez.
            if !self.fx.burst_done && t > 0.25 {
                self.fx.burst_done = true;
                self.fx.burst(c, time, 90, 560.0);
                self.fx.ping(c, time, pal().accent, 1.3);
            }
            if resp.clicked() {
                self.fx.burst(c, time, 50, 480.0);
                self.fx.ping(c, time, pal().accent, 1.0);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            // Anillos que laten alrededor del check.
            for k in 0..2 {
                let ph = ((time as f32) * 0.6 + k as f32 * 0.5).fract();
                ui.painter().circle_stroke(c, 30.0 + 30.0 * ph, Stroke::new(1.5, pal().accent.gamma_multiply(0.35 * (1.0 - ph).powi(2) * ease)));
            }
        }
        match &result {
            Some(Ok(_)) => {
                ui.painter().circle_filled(c, 40.0 * ease * pop, pal().accent.gamma_multiply(0.14));
                ui.painter().circle_filled(c, 28.0 * ease * pop, pal().accent);
                ui.painter().text(c, Align2::CENTER_CENTER, icons::CHECK, icon(30.0 * ease), pal().on_accent);
            }
            _ => {
                ui.painter().circle_filled(c, 40.0 * ease * pop, pal().danger.gamma_multiply(0.14));
                ui.painter().text(c, Align2::CENTER_CENTER, icons::WARNING, icon(40.0 * ease), pal().danger);
            }
        }
        ui.add_space(6.0);

        match result {
            Some(Ok(restart)) => {
                let (title, text) = if restart {
                    (
                        tr!("Falta un reinicio", "Restart needed"),
                        tr!("Rust Sonar está instalado. Los cables virtuales nuevos se activan al reiniciar el PC; al volver, Rust Sonar se configurará solo.", "Rust Sonar is installed. The new virtual cables become active after a restart; when you're back, Rust Sonar sets itself up."),
                    )
                } else {
                    (
                        if self.upgrade { tr!("¡Actualizado!", "Updated!") } else { tr!("¡Listo!", "All set!") },
                        tr!("Rust Sonar está instalado. Lo tienes en el menú Inicio y, si lo elegiste, arrancará con Windows en la bandeja.", "Rust Sonar is installed. You'll find it in the Start menu and, if you chose so, it starts with Windows in the tray."),
                    )
                };
                ui.label(RichText::new(title).font(semibold(30.0)).color(pal().text));
                ui.label(RichText::new(text).font(regular(14.5)).color(pal().text_2));
                ui.add_space(8.0);
                notice(ui, icons::SLIDERS, pal().accent, tr!("Consejo: en Ajustes, «Ordenar dispositivos de Windows» deja en Discord solo tus dispositivos y los de Rust Sonar.", "Tip: in Settings, “Tidy up Windows devices” leaves only your devices and Rust Sonar's in Discord."));
                footer(ui, |ui| {
                    if restart {
                        if primary_button(ui, Some(icons::POWER), tr!("Reiniciar ahora", "Restart now")).on_hover_text(tr!("Guarda lo que tengas abierto: el PC se reinicia en 5 segundos", "Save your work: the PC restarts in 5 seconds")).clicked() {
                            let _ = std::process::Command::new("shutdown").args(["/r", "/t", "5"]).spawn();
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if secondary_button(ui, None, tr!("Más tarde", "Later")).clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    } else {
                        if primary_button(ui, Some(icons::ROCKET), tr!("Abrir Rust Sonar", "Open Rust Sonar")).clicked() {
                            let exe = Path::new(self.dir.trim()).join("rust_sonar.exe");
                            let _ = std::process::Command::new(exe).spawn();
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if secondary_button(ui, None, tr!("Cerrar", "Close")).clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                });
            }
            Some(Err(msg)) => {
                ui.label(RichText::new(tr!("No se pudo instalar", "Installation failed")).font(semibold(30.0)).color(pal().text));
                ui.label(RichText::new(msg).font(regular(14.5)).color(pal().text_2));
                footer(ui, |ui| {
                    if primary_button(ui, Some(icons::RETRY), tr!("Volver a intentarlo", "Try again")).clicked() {
                        self.fx.burst_done = false;
                        self.drivers = detect_drivers();
                        self.go(Page::Options);
                    }
                    if let Some(log) = log.filter(|l| l.exists()) {
                        if secondary_button(ui, Some(icons::FILE), tr!("Ver registro", "View log")).clicked() {
                            let _ = std::process::Command::new("notepad.exe").arg(log).spawn();
                        }
                    }
                });
            }
            None => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Componentes
// ---------------------------------------------------------------------------------------------

/// Logo (anillo con tres barras, del color del texto) que «suena»: las barras se mueven como un vúmetro y del
/// anillo salen ondas de sonar. `energy` (0..1, al pasar el ratón) lo anima más y le da brillo.
fn paint_logo(p: &egui::Painter, c: Pos2, r: f32, t: f32, energy: f32) {
    use logo_shape::{LOGO_BARS, LOGO_HW, LOGO_RING};
    let k = r / LOGO_RING;
    for n in 0..2 {
        let ph = (t * (0.45 + 0.35 * energy) + n as f32 * 0.5).fract();
        let alpha = (1.0 - ph).powi(2) * (0.25 + 0.35 * energy);
        p.circle_stroke(c, r * (1.0 + ph * 1.25), Stroke::new(1.4, pal().accent.gamma_multiply(alpha)));
    }
    for (rad, a) in [(r * 1.5, 0.03), (r * 1.25, 0.05)] {
        p.circle_filled(c, rad, pal().accent.gamma_multiply(a * energy));
    }
    let w = 2.0 * LOGO_HW * k;
    p.circle_stroke(c, r, Stroke::new(w, pal().text));
    for (i, (x, h)) in LOGO_BARS.into_iter().enumerate() {
        let fi = i as f32;
        let wobble = 0.78 + 0.32 * (t * (2.1 + fi * 0.7) * (1.0 + 1.2 * energy) + fi * 1.9).sin();
        let half = h * k * wobble;
        let x = c.x + x * k;
        let (top, bottom) = (pos2(x, c.y - half), pos2(x, c.y + half));
        p.line_segment([top, bottom], Stroke::new(w, pal().text));
        p.circle_filled(top, w / 2.0, pal().text);
        p.circle_filled(bottom, w / 2.0, pal().text);
    }
}

/// Pie de página con los botones, alineados a la derecha y pegados abajo.
fn footer(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
        // Fila de alto fijo: si no, los botones se centrarían en todo el hueco que sobra.
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 48.0), Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            add(ui);
        });
    });
}

/// Botón: sube el brillo al pasar el ratón (con un destello que lo cruza si es el principal) y se
/// hunde un poco al pulsarlo.
fn button(ui: &mut Ui, ic: Option<&str>, label: &str, primary: bool, enabled: bool) -> egui::Response {
    let font = semibold(14.0);
    let text_w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), pal().text).size().x;
    let w = text_w + 40.0 + if ic.is_some() { 24.0 } else { 0.0 };
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (full, resp) = ui.allocate_exact_size(vec2(w, 42.0), sense);
    let hovered = resp.hovered() && enabled;
    let lift = ui.ctx().animate_bool_with_time(resp.id.with("hover"), hovered, 0.22);
    let press = ui.ctx().animate_bool_with_time(resp.id.with("press"), resp.is_pointer_button_down_on() && enabled, 0.08);
    let rect = full.shrink(1.5 * press).translate(vec2(0.0, -1.5 * lift + 1.0 * press));
    let p = ui.painter();
    let (fill, fg, stroke) = if primary {
        let fill = if enabled { lerp(pal().accent, pal().accent_hover, lift) } else { pal().surface_3 };
        (fill, if enabled { pal().on_accent } else { pal().text_3 }, Stroke::NONE)
    } else {
        (lerp(pal().surface_2, pal().surface_3, lift), pal().text, Stroke::new(1.0, lerp(pal().border_strong, pal().text_3, lift)))
    };
    if primary && enabled {
        for (grow, a) in [(10.0, 0.03), (6.0, 0.05), (3.0, 0.07)] {
            p.rect_filled(rect.expand(grow * (0.6 + 0.4 * lift)), CornerRadius::same((11.0 + grow) as u8), pal().accent.gamma_multiply(a * (0.5 + lift)));
        }
    }
    p.rect_filled(rect.translate(vec2(0.0, 2.0)), CornerRadius::same(11), pal().shadow.gamma_multiply(1.0 - press));
    p.rect_filled(rect, CornerRadius::same(11), fill);
    if stroke != Stroke::NONE {
        p.rect_stroke(rect, CornerRadius::same(11), stroke, StrokeKind::Inside);
        p.line_segment([pos2(rect.left() + 11.0, rect.top() + 0.5), pos2(rect.right() - 11.0, rect.top() + 0.5)], Stroke::new(1.0, pal().highlight));
    }
    // Destello diagonal que cruza el botón principal al entrar el ratón.
    if primary && enabled && lift > 0.0 && lift < 1.0 {
        let x = rect.left() - 30.0 + (rect.width() + 60.0) * lift;
        let band = [pos2(x - 10.0, rect.bottom()), pos2(x + 8.0, rect.top()), pos2(x + 26.0, rect.top()), pos2(x + 8.0, rect.bottom())];
        p.with_clip_rect(rect.shrink(1.0)).add(Shape::convex_polygon(band.to_vec(), Color32::from_white_alpha((90.0 * (lift * std::f32::consts::PI).sin()) as u8), Stroke::NONE));
    }
    // El icono va después del texto si es una flecha a la derecha, antes en el resto.
    let after = ic == Some(icons::ARROW_RIGHT);
    let mut x = rect.left() + 20.0;
    if let (Some(ic), false) = (ic, after) {
        p.text(pos2(x + 8.0, rect.center().y), Align2::CENTER_CENTER, ic, icon(16.0), fg);
        x += 24.0;
    }
    p.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, label, font, fg);
    if let (Some(ic), true) = (ic, after) {
        // La flecha empuja hacia delante, con un vaivén mientras el ratón está encima.
        let nudge = 3.0 * lift + 2.0 * lift * ((ui.input(|i| i.time) as f32 * 6.0).sin() * 0.5 + 0.5);
        p.text(pos2(x + text_w + 14.0 + nudge, rect.center().y), Align2::CENTER_CENTER, ic, icon(16.0), fg);
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn primary_button(ui: &mut Ui, ic: Option<&str>, label: &str) -> egui::Response {
    button(ui, ic, label, true, true)
}
fn primary_button_enabled(ui: &mut Ui, ic: Option<&str>, label: &str, enabled: bool) -> egui::Response {
    button(ui, ic, label, true, enabled)
}
fn secondary_button(ui: &mut Ui, ic: Option<&str>, label: &str) -> egui::Response {
    button(ui, ic, label, false, true)
}

fn window_button(ui: &mut Ui, rect: Rect, ic: &str, close: bool, enabled: bool) -> egui::Response {
    let resp = ui.interact(rect, ui.scope_id().with(ic), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = resp.hovered() && enabled;
    let h = ui.ctx().animate_bool_with_time(resp.id, hovered, 0.15);
    if h > 0.0 {
        let fill = if close { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { pal().surface_3 };
        ui.painter().rect_filled(rect, CornerRadius::ZERO, fill.gamma_multiply(h));
    }
    let color = if !enabled { pal().border_strong } else if hovered && close { Color32::WHITE } else if hovered { pal().text } else { pal().text_2 };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, ic, icon(14.0), color);
    resp
}

/// Opción pequeña de un grupo: la elegida va con el color de acento.
fn choice(ui: &mut Ui, text: &str, on: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), medium(12.5), if on { pal().accent } else { pal().text_2 });
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 28.0), Sense::click());
    let fill = if on { pal().accent.gamma_multiply(0.14) } else if resp.hovered() { pal().surface_3 } else { Color32::TRANSPARENT };
    let border = if on { pal().accent.gamma_multiply(0.6) } else { pal().border_strong };
    ui.painter().rect(rect, CornerRadius::same(14), fill, Stroke::new(1.0, border), egui::StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Interruptor: el tirador se estira al moverse (como si se deslizara) y el carril brilla encendido.
fn toggle(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.22);
    let ease = t * t * (3.0 - 2.0 * t);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.15);
    let p = ui.painter();
    if ease > 0.0 {
        p.rect_filled(rect.expand(3.0), CornerRadius::same(15), pal().accent.gamma_multiply(0.06 * ease));
    }
    p.rect_filled(rect, CornerRadius::same(12), lerp(lerp(pal().surface_3, pal().border_strong, hov), pal().accent, ease));
    let stretch = 7.0 * (t * std::f32::consts::PI).sin();
    let x = rect.left() + 12.0 + ease * (rect.width() - 24.0);
    let knob = Rect::from_center_size(pos2(x, rect.center().y), vec2(17.0 + stretch + 1.5 * hov, 17.0 + 1.5 * hov));
    p.rect_filled(knob, CornerRadius::same(9), if *on { pal().on_accent } else { lerp(pal().text_2, pal().text, hov) });
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn toggle_row(ui: &mut Ui, ic: &str, title: &str, sub: &str, on: &mut bool) {
    ui.horizontal(|ui| {
        badge(ui, ic, pal().text_2);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).font(semibold(14.5)).color(pal().text));
            ui.label(RichText::new(sub).font(regular(12.5)).color(pal().text_3));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            toggle(ui, on);
        });
    });
}

/// Tarjeta: superficie con borde y brillo arriba. Con el ratón encima se enciende un foco suave
/// donde está el cursor (por detrás del contenido) y el borde se aclara.
fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let mut glow_idx = None;
    let resp = egui::Frame::new()
        .fill(pal().surface)
        .stroke(Stroke::new(1.0, pal().border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            glow_idx = Some(ui.painter().add(Shape::Noop));
            ui.set_width(ui.available_width());
            add(ui);
        });
    let r = resp.response.rect;
    let pointer = ui.ctx().pointer_hover_pos();
    let inside = pointer.is_some_and(|p| r.contains(p));
    let h = ui.ctx().animate_bool_with_time(resp.response.id.with("glow"), inside, 0.25);
    let p = ui.painter();
    if let (Some(idx), Some(pt), true) = (glow_idx, pointer, h > 0.0) {
        let pt = pos2(pt.x.clamp(r.left(), r.right()), pt.y.clamp(r.top(), r.bottom()));
        let circles: Vec<Shape> = (0..12).map(|k| Shape::circle_filled(pt, 14.0 + 200.0 * (1.0 - k as f32 / 12.0), pal().ink((2.0 * h) as u8))).collect();
        p.with_clip_rect(r.shrink(1.0)).set(idx, Shape::Vec(circles));
    }
    p.rect_stroke(r, CornerRadius::same(16), Stroke::new(1.0, pal().border_strong.gamma_multiply(h)), StrokeKind::Inside);
    p.line_segment([pos2(r.left() + 16.0, r.top() + 0.5), pos2(r.right() - 16.0, r.top() + 0.5)], Stroke::new(1.0, pal().highlight));
}

fn badge(ui: &mut Ui, ic: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(10), color.gamma_multiply(0.14));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, ic, icon(19.0), color);
}

fn pill(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), medium(11.5), color);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 26.0, 22.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(11), color.gamma_multiply(0.14));
    p.circle_filled(pos2(rect.left() + 11.0, rect.center().y), 3.0, color);
    p.galley(pos2(rect.left() + 19.0, rect.center().y - galley.size().y / 2.0), galley, color);
}

/// Chip de canal: al pasar el ratón sube, se ilumina y su icono «late».
fn channel_chip(ui: &mut Ui, ic: &str, name: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(name.to_owned(), semibold(13.0), color);
    let (full, resp) = ui.allocate_exact_size(vec2(galley.size().x + 44.0, 32.0), Sense::hover());
    let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.2);
    let rect = full.translate(vec2(0.0, -3.0 * h));
    let p = ui.painter();
    if h > 0.0 {
        for (grow, a) in [(8.0, 0.04), (4.0, 0.07)] {
            p.rect_filled(rect.expand(grow), CornerRadius::same(10 + grow as u8), color.gamma_multiply(a * h));
        }
    }
    p.rect_filled(rect, CornerRadius::same(10), color.gamma_multiply(0.12 + 0.10 * h));
    p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, color.gamma_multiply(0.35 + 0.4 * h)), StrokeKind::Inside);
    let beat = 1.0 + 0.18 * h * ((ui.input(|i| i.time) as f32 * 9.0).sin() * 0.5 + 0.5);
    p.text(pos2(rect.left() + 18.0, rect.center().y), Align2::CENTER_CENTER, ic, icon(15.0 * beat), color);
    p.galley(pos2(rect.left() + 32.0, rect.center().y - galley.size().y / 2.0), galley, color);
}

/// Fila de característica: con el ratón encima se resalta la fila y el icono gira hacia el cursor.
fn feature_row(ui: &mut Ui, ic: &str, title: &str, sub: &str) {
    let bg = ui.painter().add(Shape::Noop);
    let resp = ui.horizontal(|ui| {
        badge(ui, ic, pal().accent);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).font(semibold(14.5)).color(pal().text));
            ui.label(RichText::new(sub).font(regular(12.5)).color(pal().text_3));
        });
    });
    let r = resp.response.rect.expand2(vec2(10.0, 5.0));
    let r = Rect::from_min_max(r.min, pos2(r.left() + ui.available_width().max(r.width()) + 10.0, r.max.y));
    let inside = ui.ctx().pointer_hover_pos().is_some_and(|p| r.contains(p));
    let h = ui.ctx().animate_bool_with_time(resp.response.id.with("row"), inside, 0.2);
    if h > 0.0 {
        ui.painter().set(bg, Shape::rect_filled(r, CornerRadius::same(12), pal().surface.gamma_multiply(h)));
    }
    ui.add_space(2.0);
}

fn notice(ui: &mut Ui, ic: &str, color: Color32, text: &str) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.08))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.30)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(ic).font(icon(16.0)).color(color));
                ui.add(egui::Label::new(RichText::new(text).font(regular(12.5)).color(pal().text)).wrap());
            });
        });
}

/// Barra de progreso con los colores de los canales, resplandor y un brillo que la recorre.
fn progress_bar(ui: &mut Ui, frac: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let bar = Rect::from_min_size(pos2(rect.left(), rect.top() + 4.0), vec2(rect.width() - 56.0, 10.0));
    let p = ui.painter();
    p.rect_filled(bar, CornerRadius::same(5), pal().surface_3);
    let fill = Rect::from_min_size(bar.min, vec2(bar.width() * frac.clamp(0.0, 1.0), bar.height()));
    if fill.width() > 1.0 {
        let t = ui.input(|i| i.time) as f32;
        // Degradado por los colores de los canales a lo largo de toda la barra.
        let color_at = |x: f32| {
            let u = ((x - bar.left()) / bar.width()).clamp(0.0, 1.0) * (channels().len() - 1) as f32;
            let i = (u as usize).min(channels().len() - 2);
            lerp(channels()[i].2, channels()[i + 1].2, u - i as f32)
        };
        for (grow, a) in [(7.0, 0.05), (3.5, 0.10)] {
            p.rect_filled(fill.expand(grow), CornerRadius::same((5.0 + grow) as u8), color_at(fill.right()).gamma_multiply(a));
        }
        let mut mesh = egui::Mesh::default();
        let steps = 24;
        for k in 0..=steps {
            let x = fill.left() + fill.width() * k as f32 / steps as f32;
            let c = color_at(x);
            mesh.colored_vertex(pos2(x, fill.top()), c);
            mesh.colored_vertex(pos2(x, fill.bottom()), c);
            if k > 0 {
                let i = (k * 2) as u32;
                mesh.add_triangle(i - 2, i - 1, i);
                mesh.add_triangle(i - 1, i, i + 1);
            }
        }
        p.with_clip_rect(fill.expand2(vec2(0.0, 1.0))).add(mesh);
        // Puntas redondeadas.
        p.circle_filled(pos2(fill.left() + 5.0, fill.center().y), 5.0, color_at(fill.left()));
        // Brillo móvil.
        let x = fill.left() + (fill.width() + 80.0) * (t * 0.6).fract() - 40.0;
        let shine = Rect::from_center_size(pos2(x, fill.center().y), vec2(60.0, fill.height())).intersect(fill);
        if shine.width() > 0.0 {
            p.rect_filled(shine, CornerRadius::same(5), Color32::from_white_alpha(50));
        }
        // Cabeza que late, como un pulso de sonar.
        let head = pos2(fill.right(), fill.center().y);
        let ph = (t * 1.2).fract();
        p.circle_stroke(head, 6.0 + 12.0 * ph, Stroke::new(1.2, color_at(fill.right()).gamma_multiply(0.6 * (1.0 - ph))));
        p.circle_filled(head, 6.0, color_at(fill.right()));
        p.circle_filled(head, 2.5, Color32::WHITE);
    }
    p.text(pos2(rect.right(), bar.center().y), Align2::RIGHT_CENTER, format!("{:.0}%", frac * 100.0), mono(15.0), pal().text);
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// Icono de la ventana (el mismo dibujo que el de la app).
fn window_icon() -> egui::IconData {
    const N: usize = 64;
    egui::IconData { rgba: logo_shape::icon_rgba(N), width: N as u32, height: N as u32 }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(tr!("Instalar Rust Sonar", "Install Rust Sonar"))
            .with_inner_size([880.0, 600.0])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_decorations(false)
            .with_icon(window_icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("Instalar Rust Sonar", options, Box::new(|cc| Ok(Box::new(Setup::new(cc)))))
}

#[cfg(test)]
mod tests {
    use super::Theme;

    #[test]
    fn saved_theme_is_read_from_the_config() {
        assert_eq!(super::theme_in("{\n  \"language\": \"Auto\",\n  \"theme\": \"light\",\n"), Some(Theme::Light));
        assert_eq!(super::theme_in("{\n  \"language\": \"Auto\"\n}"), None);
        assert_eq!(super::theme_in(r#"{"app_routes":{"theme":"Game"},"name":"theme","theme":"dark"}"#), Some(Theme::Dark));
        assert_eq!(super::theme_in(r#"{"theme":"#), None);
        assert_eq!(super::theme_in(r#"{"presets": [{"name": "\"theme\": \"dark"}]}"#), None);
    }

    /// Registro de la #14: el tercer paquete ya no era el esperado.
    #[test]
    fn failed_download_names_the_package() {
        let drivers = super::detect_drivers();
        let mut p = super::Progress::new(&drivers.iter().collect::<Vec<_>>());
        let url = "Downloading temporary file from https://download.vb-audio.com/Download_CABLE/";
        for d in &drivers {
            p.on_log_line(&format!("{url}{}: C:\\tmp\\{}", d.download, d.download));
        }
        p.on_log_line("Verification error: File hash is incorrect.");
        assert_eq!(p.failed_download, None);
        p.on_log_line("PrepareToInstall failed: Verification of the source file failed: The hash of the file is incorrect.");
        assert_eq!(p.failed_download, Some(drivers[2].download));
        assert!(super::download_message(drivers[2].download).contains("Voicemeeter8Setup"));

        // Si las descargas ya habían acabado, el fallo es otro.
        let mut p = super::Progress::new(&drivers.iter().collect::<Vec<_>>());
        p.on_log_line(&format!("{url}{}", drivers[0].download));
        p.on_log_line("Start extracting archive");
        p.on_log_line("PrepareToInstall failed: x");
        assert_eq!(p.failed_download, None);
    }

    #[test]
    fn driver_store_is_readable_and_prefixes_match() {
        // Prefijo vacío: cualquier carpeta vale, así que solo comprueba que el almacén se puede leer.
        assert!(super::in_driver_store(""));
        assert!(!super::in_driver_store("rust-sonar-no-existe"));
    }
}
