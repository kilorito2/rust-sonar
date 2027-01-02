//! Configuración persistente (se guarda como JSON en %APPDATA%\RustSonar\config.json).

use crate::state::DeviceInfo;
use crate::ui::palette::Theme;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Todo el motor trabaja a 48 kHz en float32; WASAPI convierte si el dispositivo usa otro formato.
pub const SAMPLE_RATE: u32 = 48_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Channel {
    Game,
    Chat,
    Media,
    Aux,
}

impl Channel {
    pub const ALL: [Channel; 4] = [Channel::Game, Channel::Chat, Channel::Media, Channel::Aux];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> Channel {
        Self::ALL[i.min(3)]
    }

    pub fn label(self) -> &'static str {
        match self {
            Channel::Game => tr!("Juego", "Game"),
            Channel::Chat => "Chat",
            Channel::Media => "Media",
            Channel::Aux => "Aux",
        }
    }

    /// Acepta "game", "juego", "0"... (para la API REST).
    pub fn parse(s: &str) -> Option<Channel> {
        match s.to_ascii_lowercase().as_str() {
            "game" | "juego" | "0" => Some(Channel::Game),
            "chat" | "1" => Some(Channel::Chat),
            "media" | "2" => Some(Channel::Media),
            "aux" | "3" => Some(Channel::Aux),
            _ => None,
        }
    }

    /// Canal por defecto según el nombre del ejecutable (heurística).
    pub fn guess_for_app(exe: &str) -> Option<Channel> {
        const CHAT: &[&str] = &[
            "discord", "discordptb", "discordcanary", "teamspeak", "ts3client_win64", "mumble",
            "skype", "zoom", "slack", "teams", "ms-teams", "whatsapp", "telegram", "signal",
        ];
        const MEDIA: &[&str] = &[
            "spotify", "chrome", "msedge", "firefox", "opera", "brave", "vivaldi", "vlc",
            "wmplayer", "music.ui", "itunes", "foobar2000", "mpv", "deezer", "tidal", "mpc-hc64",
        ];
        let exe = exe.to_ascii_lowercase();
        if CHAT.contains(&exe.as_str()) {
            Some(Channel::Chat)
        } else if MEDIA.contains(&exe.as_str()) {
            Some(Channel::Media)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterKind {
    Peaking,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
    Notch,
}

impl FilterKind {
    pub const ALL: [FilterKind; 6] = [
        FilterKind::Peaking,
        FilterKind::LowShelf,
        FilterKind::HighShelf,
        FilterKind::LowPass,
        FilterKind::HighPass,
        FilterKind::Notch,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FilterKind::Peaking => tr!("Campana", "Bell"),
            FilterKind::LowShelf => tr!("Shelf graves", "Low shelf"),
            FilterKind::HighShelf => tr!("Shelf agudos", "High shelf"),
            FilterKind::LowPass => tr!("Paso bajo", "Low-pass"),
            FilterKind::HighPass => tr!("Paso alto", "High-pass"),
            FilterKind::Notch => "Notch",
        }
    }

    /// Los filtros de paso y el notch no usan ganancia.
    pub fn uses_gain(self) -> bool {
        matches!(self, FilterKind::Peaking | FilterKind::LowShelf | FilterKind::HighShelf)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqBand {
    pub enabled: bool,
    pub kind: FilterKind,
    pub freq: f32,
    pub gain_db: f32,
    pub q: f32,
}

/// Los tres controles rápidos de tono que van bajo la gráfica (−12 … +12 dB).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tone {
    pub bass_db: f32,
    pub voice_db: f32,
    pub treble_db: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqSettings {
    pub enabled: bool,
    pub preamp_db: f32,
    pub bands: Vec<EqBand>,
    #[serde(default)]
    pub tone: Tone,
}

pub const EQ_FREQS: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
pub const EQ_PRESETS: [&str; 6] = ["Plano", "Graves+", "Pasos (FPS)", "Voz clara", "Agudos+", "Nocturno"];

/// Nombre visible de un preset. Los integrados se guardan siempre con su nombre en español (es su
/// clave en la configuración y en la API); los del usuario se muestran tal cual.
pub fn preset_label(name: &str) -> &str {
    match name {
        "Plano" => tr!("Plano", "Flat"),
        "Graves+" => tr!("Graves+", "Bass+"),
        "Pasos (FPS)" => tr!("Pasos (FPS)", "Footsteps (FPS)"),
        "Voz clara" => tr!("Voz clara", "Clear voice"),
        "Agudos+" => tr!("Agudos+", "Treble+"),
        "Nocturno" => tr!("Nocturno", "Night"),
        other => other,
    }
}

impl EqSettings {
    /// 10 bandas en octavas: shelf en los extremos y campanas en medio.
    pub fn flat() -> Self {
        let bands = EQ_FREQS
            .iter()
            .enumerate()
            .map(|(i, &freq)| EqBand {
                enabled: true,
                kind: match i {
                    0 => FilterKind::LowShelf,
                    9 => FilterKind::HighShelf,
                    _ => FilterKind::Peaking,
                },
                freq,
                gain_db: 0.0,
                q: 1.41,
            })
            .collect();
        EqSettings { enabled: true, preamp_db: 0.0, bands, tone: Tone::default() }
    }

    /// Los controles Graves / Voz / Agudos como bandas de EQ (shelf grave, campana ancha en la zona
    /// de la voz y shelf agudo). Se suman a las bandas de la gráfica.
    pub fn tone_bands(&self) -> [EqBand; 3] {
        let band = |kind, freq, gain_db, q| EqBand { enabled: true, kind, freq, gain_db, q };
        [
            band(FilterKind::LowShelf, 110.0, self.tone.bass_db, 0.7),
            band(FilterKind::Peaking, 2200.0, self.tone.voice_db, 0.6),
            band(FilterKind::HighShelf, 7000.0, self.tone.treble_db, 0.7),
        ]
    }

    /// Todas las bandas que se procesan: las de la gráfica y las de tono.
    pub fn all_bands(&self) -> impl Iterator<Item = EqBand> + '_ {
        self.bands.iter().cloned().chain(self.tone_bands())
    }

    pub fn preset(name: &str) -> Option<Self> {
        // Ganancias en dB para las 10 bandas (31 Hz … 16 kHz).
        let gains: [f32; 10] = match name {
            "Plano" => [0.0; 10],
            "Graves+" => [6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            "Pasos (FPS)" => [-4.0, -3.0, -2.0, 0.0, 1.0, 2.0, 4.0, 5.0, 3.0, 0.0],
            "Voz clara" => [-6.0, -4.0, -2.0, 0.0, 1.0, 2.5, 3.5, 2.5, 0.0, -1.0],
            "Agudos+" => [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.5, 3.0, 4.5, 5.0],
            "Nocturno" => [-6.0, -4.0, -2.0, 0.0, 0.0, 0.0, 0.0, -1.0, -2.0, -3.0],
            _ => return None,
        };
        let mut eq = Self::flat();
        for (band, g) in eq.bands.iter_mut().zip(gains) {
            band.gain_db = g;
        }
        // Evita que el refuerzo sature: compensa con el preamp.
        let max_boost = gains.iter().cloned().fold(0.0f32, f32::max);
        eq.preamp_db = -max_boost * 0.5;
        Some(eq)
    }
}

/// A qué se aplica un EQ/preset: uno de los 4 canales o el micrófono.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EqTarget {
    Channel(Channel),
    Mic,
}

impl EqTarget {
    #[allow(dead_code)] // usado en tests y útil para la API
    pub const ALL: [EqTarget; 5] = [
        EqTarget::Channel(Channel::Game),
        EqTarget::Channel(Channel::Chat),
        EqTarget::Channel(Channel::Media),
        EqTarget::Channel(Channel::Aux),
        EqTarget::Mic,
    ];

    /// Clave estable para mapas JSON y para la API.
    pub fn key(self) -> &'static str {
        match self {
            EqTarget::Channel(Channel::Game) => "game",
            EqTarget::Channel(Channel::Chat) => "chat",
            EqTarget::Channel(Channel::Media) => "media",
            EqTarget::Channel(Channel::Aux) => "aux",
            EqTarget::Mic => "mic",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            EqTarget::Channel(ch) => ch.label(),
            EqTarget::Mic => tr!("Micro", "Mic"),
        }
    }

    pub fn parse(s: &str) -> Option<EqTarget> {
        match s.to_ascii_lowercase().as_str() {
            "mic" | "micro" => Some(EqTarget::Mic),
            other => Channel::parse(other).map(EqTarget::Channel),
        }
    }
}

/// Preset de EQ guardado por el usuario. Los favoritos aparecen como accesos rápidos en la tarjeta.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserPreset {
    pub name: String,
    pub target: EqTarget,
    pub favorite: bool,
    pub eq: EqSettings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChannelSettings {
    /// 0.0 … 1.0. Con dispositivo virtual es el volumen de ese dispositivo en Windows (así las
    /// teclas de volumen y el mezclador de Windows controlan el canal); sin él, ganancia lineal.
    pub volume: f32,
    pub muted: bool,
    pub eq: EqSettings,
    /// Dispositivo virtual del canal (ID WASAPI). None = captura por aplicación.
    pub device: Option<String>,
    /// Ganancia general del canal (−12 … +12 dB).
    pub boost_db: f32,
    /// Volumen inteligente: compresor que sube lo flojo y contiene lo fuerte.
    pub smart_volume: bool,
    /// Nivel extra del volumen inteligente (0 … 1).
    pub smart_level: f32,
    pub smart_loudness: Loudness,
    /// Audio espacial.
    pub surround: SpatialSettings,
    /// Salidas propias del canal, por orden de preferencia (IDs WASAPI). Vacío = la salida general.
    pub outputs: Vec<String>,
}

/// Carácter del volumen inteligente.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Loudness {
    /// Contiene mucho lo fuerte (para no molestar de noche).
    Quiet,
    #[default]
    Balanced,
    /// Lo sube todo.
    Loud,
}

impl Loudness {
    pub const ALL: [Loudness; 3] = [Loudness::Quiet, Loudness::Balanced, Loudness::Loud];
    pub fn label(self) -> &'static str {
        match self {
            Loudness::Quiet => tr!("Silencioso", "Quiet"),
            Loudness::Balanced => tr!("Equilibrado", "Balanced"),
            Loudness::Loud => tr!("Alto", "Loud"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpatialMode {
    /// Para auriculares: cada altavoz virtual llega a cada oído con su retardo y su filtrado.
    #[default]
    Headphones,
    /// Para altavoces de verdad: sin simular la cabeza (ya la pones tú), solo reparto y sala.
    Speakers,
}

/// Un altavoz virtual: dónde está y cuánto suena.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpeakerPos {
    /// Grados: 0 = delante, positivo = a la derecha, ±180 = detrás.
    pub azimuth: f32,
    pub gain_db: f32,
}

/// Orden de los altavoces en `SpatialSettings::speakers` (el de Windows para 7.1).
pub fn speaker_names() -> [&'static str; 8] {
    if crate::i18n::en() {
        ["Front left", "Front right", "Center", "Subwoofer", "Rear left", "Rear right", "Side left", "Side right"]
    } else {
        ["Frontal izq.", "Frontal der.", "Central", "Subwoofer", "Trasero izq.", "Trasero der.", "Lateral izq.", "Lateral der."]
    }
}
pub const DEFAULT_AZIMUTHS: [f32; 8] = [-30.0, 30.0, 0.0, 0.0, -150.0, 150.0, -90.0, 90.0];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpatialSettings {
    pub enabled: bool,
    pub mode: SpatialMode,
    /// 0 = Rendimiento (seco, máxima localización) … 1 = Inmersión (más sala).
    pub immersion: f32,
    /// 0 … 100: lo lejos que están los altavoces virtuales.
    pub distance: f32,
    pub speakers: [SpeakerPos; 8],
}

impl Default for SpatialSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: SpatialMode::Headphones,
            immersion: 0.5,
            distance: 100.0,
            speakers: DEFAULT_AZIMUTHS.map(|azimuth| SpeakerPos { azimuth, gain_db: 0.0 }),
        }
    }
}

impl SpatialSettings {
    /// Nivel de la reverberación en dB: −12 (Rendimiento) … 0 (Inmersión).
    pub fn reverb_gain_db(&self) -> f32 {
        -12.0 + 12.0 * self.immersion.clamp(0.0, 1.0)
    }
    pub fn set_reverb_gain_db(&mut self, db: f32) {
        self.immersion = ((db + 12.0) / 12.0).clamp(0.0, 1.0);
    }
}

impl Default for ChannelSettings {
    fn default() -> Self {
        Self {
            volume: 1.0,
            muted: false,
            eq: EqSettings::flat(),
            device: None,
            boost_db: 0.0,
            smart_volume: false,
            smart_level: 0.0,
            smart_loudness: Loudness::Balanced,
            surround: SpatialSettings::default(),
            outputs: Vec::new(),
        }
    }
}

/// Cuánto limpia la supresión de ruido. Más fuerte quita más restos entre palabras (tecleo,
/// respiración, clics), a cambio de sonar algo menos natural.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Suppression {
    /// Solo la red neuronal: la más natural.
    Soft,
    #[default]
    Normal,
    Strong,
    /// Dos pasadas de la red y casi silencio entre palabras.
    Max,
}

impl Suppression {
    pub const ALL: [Suppression; 4] = [Suppression::Soft, Suppression::Normal, Suppression::Strong, Suppression::Max];

    pub fn label(self) -> &'static str {
        match self {
            Suppression::Soft => tr!("Suave", "Soft"),
            Suppression::Normal => tr!("Normal", "Normal"),
            Suppression::Strong => tr!("Fuerte", "Strong"),
            Suppression::Max => tr!("Máxima", "Max"),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Suppression::Soft => tr!("La más natural: quita el ruido de fondo constante", "Most natural: removes steady background noise"),
            Suppression::Normal => tr!("Además baja los restos entre palabras", "Also lowers what's left between words"),
            Suppression::Strong => tr!("Casi no deja pasar tecleo ni respiración", "Lets almost no typing or breathing through"),
            Suppression::Max => tr!("Dos pasadas de la IA y silencio entre palabras; para sitios muy ruidosos", "Two AI passes and silence between words; for very noisy rooms"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Suppression::Soft => "soft",
            Suppression::Normal => "normal",
            Suppression::Strong => "strong",
            Suppression::Max => "max",
        }
    }

    pub fn parse(s: &str) -> Option<Suppression> {
        Self::ALL.into_iter().find(|l| l.key() == s.to_ascii_lowercase())
    }

    /// Nivel (dB) al que se bajan los restos cuando no se detecta voz. 0 = no se tocan.
    pub fn floor_db(self) -> f32 {
        match self {
            Suppression::Soft => 0.0,
            Suppression::Normal => -9.0,
            Suppression::Strong => -22.0,
            Suppression::Max => -40.0,
        }
    }

    /// Pasadas de la red neuronal.
    pub fn passes(self) -> usize {
        if self == Suppression::Max { 2 } else { 1 }
    }

    /// Cuánto sigue abierto el micro tras la última sílaba (segundos). Más corto limpia antes
    /// entre palabras; más largo protege mejor los finales de palabra.
    pub fn hold_s(self) -> f32 {
        match self {
            Suppression::Soft | Suppression::Normal => 0.28,
            Suppression::Strong => 0.20,
            Suppression::Max => 0.14,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MicSettings {
    pub enabled: bool,
    /// ID WASAPI del micrófono (None = predeterminado de Windows).
    pub input_device: Option<String>,
    /// Micros de reserva, por orden: se usa el primero conectado si falta `input_device`.
    pub input_fallbacks: Vec<String>,
    /// Dispositivo donde se envía el micro procesado (p. ej. "CABLE Input" de VB-Cable).
    pub output_device: Option<String>,
    pub gain_db: f32,
    pub volume: f32,
    pub muted: bool,
    /// Supresión de ruido con RNNoise (red neuronal recurrente).
    pub noise_suppression: bool,
    /// Intensidad de la supresión de ruido.
    pub suppression: Suppression,
    /// Silencia cuando la probabilidad de voz de RNNoise baja de `vad_threshold`.
    pub vad_gate: bool,
    pub vad_threshold: f32,
    /// Puerta de ruido clásica por nivel.
    pub gate_enabled: bool,
    pub gate_threshold_db: f32,
    pub gate_release_ms: f32,
    pub eq: EqSettings,
    /// Compresor de voz: iguala el nivel entre hablar bajo y alto.
    pub compressor: bool,
    /// Limitador: tu voz nunca pasa de `limiter_db` (gritos, risas, golpes al micro).
    pub limiter: bool,
    pub limiter_db: f32,
    /// Escucharte a ti mismo por los auriculares (para probar cómo suenas).
    pub monitor: bool,
    pub monitor_volume: f32,
}

impl Default for MicSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            input_device: None,
            input_fallbacks: Vec::new(),
            output_device: None,
            gain_db: 0.0,
            volume: 1.0,
            muted: false,
            noise_suppression: true,
            suppression: Suppression::Normal,
            vad_gate: false,
            vad_threshold: 0.6,
            gate_enabled: false,
            gate_threshold_db: -45.0,
            gate_release_ms: 150.0,
            eq: EqSettings::flat(),
            compressor: false,
            limiter: false,
            limiter_db: -6.0,
            monitor: false,
            monitor_volume: 0.7,
        }
    }
}

/// Bajar el juego mientras alguien habla por Chat (solo en la mezcla personal).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DuckingSettings {
    pub enabled: bool,
    /// Cuánto baja, en dB (positivo).
    pub amount_db: f32,
    /// Bajar también Media.
    pub media: bool,
}

impl DuckingSettings {
    pub const MIN_DB: f32 = 3.0;
    pub const MAX_DB: f32 = 24.0;
}

impl Default for DuckingSettings {
    fn default() -> Self {
        Self { enabled: false, amount_db: 10.0, media: false }
    }
}

/// Envío de un canal (o del micro) a la mezcla de retransmisión.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StreamSend {
    pub volume: f32,
    pub muted: bool,
}

impl Default for StreamSend {
    fn default() -> Self {
        Self { volume: 1.0, muted: false }
    }
}

/// Modo streamer: además de la mezcla personal (la de tus auriculares) hay una segunda mezcla, la
/// de retransmisión, con su propio volumen por canal. Sale por otro dispositivo (normalmente un
/// cable virtual) que OBS o el programa de directo captura como fuente de audio.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StreamerSettings {
    pub enabled: bool,
    /// Salida de la mezcla de retransmisión (ID WASAPI). None = sin mezcla de retransmisión.
    pub device: Option<String>,
    /// Volumen general de la mezcla de retransmisión.
    pub volume: f32,
    pub muted: bool,
    pub channels: [StreamSend; 4],
    /// El micro procesado en la retransmisión (lo que oye tu público de tu voz).
    pub mic: StreamSend,
}

impl Default for StreamerSettings {
    fn default() -> Self {
        Self { enabled: false, device: None, volume: 1.0, muted: false, channels: Default::default(), mic: StreamSend::default() }
    }
}

/// Lo que se puede silenciar con un atajo (y lo que anuncia el aviso en pantalla).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MuteTarget {
    Mic,
    /// Todas las salidas (el master).
    Master,
    Channel(Channel),
    /// La mezcla de retransmisión entera (modo streamer).
    Stream,
}

impl MuteTarget {
    pub const ALL: [MuteTarget; 7] = [
        MuteTarget::Mic,
        MuteTarget::Master,
        MuteTarget::Channel(Channel::Game),
        MuteTarget::Channel(Channel::Chat),
        MuteTarget::Channel(Channel::Media),
        MuteTarget::Channel(Channel::Aux),
        MuteTarget::Stream,
    ];

    pub fn index(self) -> usize {
        match self {
            MuteTarget::Mic => 0,
            MuteTarget::Master => 1,
            MuteTarget::Channel(ch) => 2 + ch.index(),
            MuteTarget::Stream => 6,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            MuteTarget::Mic => tr!("Micrófono", "Microphone"),
            MuteTarget::Master => tr!("Todas las salidas", "All outputs"),
            MuteTarget::Channel(ch) => ch.label(),
            MuteTarget::Stream => tr!("Mezcla de retransmisión", "Stream mix"),
        }
    }

    pub fn is_muted(self, s: &Settings) -> bool {
        match self {
            MuteTarget::Mic => s.mic.muted,
            MuteTarget::Master => s.master_muted,
            MuteTarget::Channel(ch) => s.channel(ch).muted,
            MuteTarget::Stream => s.streamer.muted,
        }
    }

    /// Volumen (0 … 1) que muestra el aviso.
    pub fn volume(self, s: &Settings) -> f32 {
        match self {
            MuteTarget::Mic => s.mic.volume,
            MuteTarget::Master => s.master_volume,
            MuteTarget::Channel(ch) => s.channel(ch).volume,
            MuteTarget::Stream => s.streamer.volume,
        }
    }

    pub fn toggle(self, s: &mut Settings) {
        let m = match self {
            MuteTarget::Mic => &mut s.mic.muted,
            MuteTarget::Master => &mut s.master_muted,
            MuteTarget::Channel(ch) => &mut s.channel_mut(ch).muted,
            MuteTarget::Stream => &mut s.streamer.muted,
        };
        *m = !*m;
    }
}

/// Todo lo que se puede hacer con un atajo: silenciar algo o subir/bajar el volumen general de una
/// mezcla (la personal es el Master; la de retransmisión, la del modo streamer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HotkeyAction {
    Mute(MuteTarget),
    Volume { stream: bool, up: bool },
}

impl HotkeyAction {
    /// Paso de volumen de los atajos (5 %).
    pub const VOLUME_STEP: f32 = 0.05;

    pub fn all() -> impl Iterator<Item = HotkeyAction> {
        MuteTarget::ALL.into_iter().map(HotkeyAction::Mute).chain(
            [(false, false), (false, true), (true, false), (true, true)].into_iter().map(|(stream, up)| HotkeyAction::Volume { stream, up }),
        )
    }

    /// Identificador para `RegisterHotKey` (1 … 11).
    pub fn id(self) -> i32 {
        match self {
            HotkeyAction::Mute(t) => t.index() as i32 + 1,
            HotkeyAction::Volume { stream, up } => 8 + 2 * stream as i32 + up as i32,
        }
    }

    pub fn from_id(id: i32) -> Option<HotkeyAction> {
        Self::all().find(|a| a.id() == id)
    }

    /// Solo tiene sentido con el modo streamer activado.
    pub fn streamer_only(self) -> bool {
        matches!(self, HotkeyAction::Mute(MuteTarget::Stream) | HotkeyAction::Volume { stream: true, .. })
    }

    /// Lo hace. Devuelve qué anunciar en pantalla si es un cambio de volumen (los silencios los
    /// anuncia solo el aviso al ver que han cambiado).
    pub fn run(self, s: &mut Settings) -> Option<MuteTarget> {
        match self {
            HotkeyAction::Mute(t) => {
                t.toggle(s);
                None
            }
            HotkeyAction::Volume { stream, up } => {
                let (v, m, t) = if stream {
                    (&mut s.streamer.volume, &mut s.streamer.muted, MuteTarget::Stream)
                } else {
                    (&mut s.master_volume, &mut s.master_muted, MuteTarget::Master)
                };
                // Al siguiente múltiplo del paso (73 % → 75 % al subir, → 70 % al bajar), para que
                // los valores queden redondos.
                let steps = *v / Self::VOLUME_STEP;
                let next = if up { (steps + 1e-3).floor() + 1.0 } else { (steps - 1e-3).ceil() - 1.0 };
                *v = (next * Self::VOLUME_STEP).clamp(0.0, 1.0);
                // Subir el volumen de algo silenciado lo vuelve a activar, como las teclas de Windows.
                if up {
                    *m = false;
                }
                Some(t)
            }
        }
    }
}

/// Una combinación de teclas. `key` es el nombre de la tecla («M», «F9», «Pausa»…, ver `hotkeys::KEYS`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub win: bool,
    pub key: String,
}

impl Hotkey {
    pub fn ctrl_alt(key: &str) -> Self {
        Self { ctrl: true, alt: true, shift: false, win: false, key: key.into() }
    }
}

/// Un atajo por cada acción (None = sin atajo).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub mic: Option<Hotkey>,
    pub master: Option<Hotkey>,
    pub channels: [Option<Hotkey>; 4],
    /// Silenciar la mezcla de retransmisión.
    pub stream: Option<Hotkey>,
    /// Volumen: personal bajar, personal subir, retransmisión bajar, retransmisión subir.
    pub volume: [Option<Hotkey>; 4],
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            mic: Some(Hotkey::ctrl_alt("M")),
            master: Some(Hotkey::ctrl_alt("S")),
            channels: Default::default(),
            stream: None,
            volume: Default::default(),
        }
    }
}

impl Hotkeys {
    pub fn get(&self, a: HotkeyAction) -> Option<&Hotkey> {
        self.slot(a).as_ref()
    }

    fn slot(&self, a: HotkeyAction) -> &Option<Hotkey> {
        match a {
            HotkeyAction::Mute(MuteTarget::Mic) => &self.mic,
            HotkeyAction::Mute(MuteTarget::Master) => &self.master,
            HotkeyAction::Mute(MuteTarget::Channel(ch)) => &self.channels[ch.index()],
            HotkeyAction::Mute(MuteTarget::Stream) => &self.stream,
            HotkeyAction::Volume { stream, up } => &self.volume[2 * stream as usize + up as usize],
        }
    }

    pub fn get_mut(&mut self, a: HotkeyAction) -> &mut Option<Hotkey> {
        match a {
            HotkeyAction::Mute(MuteTarget::Mic) => &mut self.mic,
            HotkeyAction::Mute(MuteTarget::Master) => &mut self.master,
            HotkeyAction::Mute(MuteTarget::Channel(ch)) => &mut self.channels[ch.index()],
            HotkeyAction::Mute(MuteTarget::Stream) => &mut self.stream,
            HotkeyAction::Volume { stream, up } => &mut self.volume[2 * stream as usize + up as usize],
        }
    }

    /// Asigna `key` a `a` y se lo quita a cualquier otra acción que lo tuviera (no puede haber dos
    /// acciones en la misma combinación).
    pub fn assign(&mut self, a: HotkeyAction, key: Option<Hotkey>) {
        if let Some(k) = &key {
            for other in HotkeyAction::all() {
                if other != a && self.get(other) == Some(k) {
                    *self.get_mut(other) = None;
                }
            }
        }
        *self.get_mut(a) = key;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayCorner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl OverlayCorner {
    pub const ALL: [OverlayCorner; 4] = [OverlayCorner::TopLeft, OverlayCorner::TopRight, OverlayCorner::BottomLeft, OverlayCorner::BottomRight];
    pub fn label(self) -> &'static str {
        match self {
            OverlayCorner::TopLeft => tr!("Arriba a la izquierda", "Top left"),
            OverlayCorner::TopRight => tr!("Arriba a la derecha", "Top right"),
            OverlayCorner::BottomLeft => tr!("Abajo a la izquierda", "Bottom left"),
            OverlayCorner::BottomRight => tr!("Abajo a la derecha", "Bottom right"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlaySettings {
    pub enabled: bool,
    pub corner: OverlayCorner,
    /// Segundos que se queda a la vista.
    pub seconds: f32,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self { enabled: true, corner: OverlayCorner::TopLeft, seconds: 2.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// ID WASAPI de los auriculares (None = predeterminado de comunicaciones/consola).
    pub output_device: Option<String>,
    /// Salidas de reserva, por orden: se usa la primera conectada si falta `output_device`.
    pub output_fallbacks: Vec<String>,
    /// Último nombre visto de cada dispositivo de las listas (id -> nombre): para enseñarlo cuando no
    /// está conectado y para reconocerlo si vuelve por otro puerto USB, que le cambia el ID.
    pub device_names: BTreeMap<String, String>,
    /// Cambiar solo: a otro dispositivo real si no queda ninguno de los elegidos, y de vuelta al
    /// reconectarlo aunque entretanto se eligiera otro a mano.
    pub auto_switch: bool,
    /// Lo que se conecta y no está en la lista pasa a ser el preferido (`priority::is_incidental` no).
    pub use_new_devices: bool,
    /// Nombres de los dispositivos reales conectados la última vez que se miró (None = nunca).
    pub connected_devices: Option<BTreeSet<String>>,
    /// Cada canal elige su salida por su cuenta. Apagado, todos van por la general (`outputs_linked`).
    pub outputs_split: bool,
    /// Salidas que tenía cada canal al unirlas, para devolvérselas al separarlas.
    pub split_memory: [Vec<String>; 4],
    pub master_volume: f32,
    pub master_muted: bool,
    pub chatmix_enabled: bool,
    /// -1.0 = todo juego, 0.0 = equilibrado, +1.0 = todo chat.
    pub chatmix: f32,
    pub channels: [ChannelSettings; 4],
    /// Nombre del ejecutable en minúsculas -> canal.
    pub app_routes: BTreeMap<String, Channel>,
    /// Ejecutables que nunca se capturan (en minúsculas). Incluye por defecto los que podrían
    /// crear un bucle de realimentación: el motor de audio de Windows y el propio Sonar de SteelSeries.
    pub ignored_apps: BTreeSet<String>,
    pub default_channel: Channel,
    pub mic: MicSettings,
    pub presets: Vec<UserPreset>,
    /// target.key() -> nombre del último preset aplicado en ese canal.
    pub active_presets: BTreeMap<String, String>,
    pub api_port: u16,
    /// Al arrancar pone Juego como salida predeterminada de Windows (y el micro virtual como
    /// entrada); al cerrar devuelve los predeterminados a los dispositivos reales.
    pub manage_defaults: bool,
    /// Al compartir pantalla, que Discord no devuelva a la llamada sus voces ni el micro (`audio::echo`).
    pub discord_no_echo: bool,
    /// La X de la ventana la esconde en la bandeja del sistema en vez de cerrar el programa.
    pub close_to_tray: bool,
    /// Salida silenciosa para el modo sin dispositivos virtuales: una salida real que no escuchas
    /// (p. ej. la de la placa sin nada enchufado). Se pone como predeterminada de Windows; las apps
    /// suenan ahí sin oírse y Rust Sonar las captura una a una y las mezcla en tus auriculares.
    pub sink_device: Option<String>,
    /// Dispositivos que «Ordenar dispositivos de Windows» ha ocultado (para poder volver a mostrarlos).
    pub hidden_devices: Vec<String>,
    /// Menú lateral plegado (solo iconos).
    pub sidebar_collapsed: bool,
    /// Ya se hizo (o no hacía falta) la configuración automática del primer arranque.
    pub auto_setup_done: bool,
    /// Nombre original de cada dispositivo que hemos renombrado (id -> nombre), para devolvérselo
    /// al desinstalar.
    pub renamed_devices: BTreeMap<String, String>,
    /// Idioma de la interfaz (Auto = el de Windows).
    pub language: crate::i18n::Language,
    /// Colores de la ventana y del aviso en pantalla.
    pub theme: Theme,
    /// Atajos de teclado globales para silenciar o activar el micro y las salidas.
    pub hotkeys: Hotkeys,
    /// Aviso en pantalla al silenciar o activar algo.
    pub overlay: OverlaySettings,
    /// Modo streamer: segunda mezcla para la retransmisión.
    pub streamer: StreamerSettings,
    /// Ya se ordenaron solos los dispositivos de Windows tras la primera configuración (se hace una vez).
    pub devices_tidied: bool,
    /// Alguna vez estuvieron asignadas las cinco funciones (4 canales y micro). Hasta entonces, la
    /// configuración se va completando sola con los cables que aparezcan.
    pub setup_complete: bool,
    /// Con solo el cable del micro, enseñar (y usar) igualmente los canales de audio.
    pub show_unused_channels: bool,
    /// Modo remoto: control desde el celular por la red local (apagado por defecto). Con él apagado
    /// no hay ni socket ni anuncio mDNS.
    pub remote_enabled: bool,
    /// Puerto TCP del listener remoto (0.0.0.0).
    pub remote_port: u16,
    /// Token de los celulares emparejados (32 bytes aleatorios en base64url). Lo genera el motor la
    /// primera vez que se prende el modo; «Regenerar token» lo cambia y desconecta a todos.
    pub remote_token: Option<String>,
    /// Adaptador de red elegido para el QR y el mDNS (None = automático).
    pub remote_iface: Option<String>,
    /// Bajar el juego cuando alguien habla.
    pub ducking: DuckingSettings,
    /// Preguntar a GitHub si hay una versión nueva.
    pub check_updates: bool,
    /// Última versión anunciada con una notificación de Windows (se anuncia una vez).
    pub update_notified: Option<String>,
    /// Versión cuyo aviso se ha cerrado en la ventana.
    pub update_dismissed: Option<String>,
}

// A mano porque `palette` se comparte con el instalador, que no usa serde. Un nombre desconocido (de una
// versión más nueva) no debe echar a perder el resto de la configuración.
impl Serialize for Theme {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

impl<'de> Deserialize<'de> for Theme {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Ok(v.as_str().and_then(Theme::from_id).unwrap_or_default())
    }
}

/// Una de las listas de prioridad de dispositivos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriorityList {
    /// Salida general (tus auriculares).
    Output,
    /// Micrófono físico.
    Mic,
    /// Salida propia de un canal.
    Channel(Channel),
}

impl PriorityList {
    pub const ALL: [Self; 6] =
        [Self::Output, Self::Mic, Self::Channel(Channel::Game), Self::Channel(Channel::Chat), Self::Channel(Channel::Media), Self::Channel(Channel::Aux)];

    /// Nombre en la API.
    pub fn key(self) -> &'static str {
        match self {
            Self::Output => "output",
            Self::Mic => "mic",
            Self::Channel(Channel::Game) => "game",
            Self::Channel(Channel::Chat) => "chat",
            Self::Channel(Channel::Media) => "media",
            Self::Channel(Channel::Aux) => "aux",
        }
    }
}

pub const DEFAULT_IGNORED: [&str; 4] = ["audiodg", "steelseriessonar", "steelseriesgg", "rust_sonar"];

impl Default for Settings {
    fn default() -> Self {
        Self {
            output_device: None,
            output_fallbacks: Vec::new(),
            device_names: BTreeMap::new(),
            auto_switch: true,
            use_new_devices: true,
            connected_devices: None,
            outputs_split: false,
            split_memory: Default::default(),
            master_volume: 1.0,
            master_muted: false,
            chatmix_enabled: true,
            chatmix: 0.0,
            channels: Default::default(),
            app_routes: BTreeMap::new(),
            ignored_apps: DEFAULT_IGNORED.iter().map(|s| s.to_string()).collect(),
            default_channel: Channel::Game,
            mic: MicSettings::default(),
            presets: Vec::new(),
            active_presets: BTreeMap::new(),
            api_port: 7878,
            manage_defaults: true,
            discord_no_echo: true,
            close_to_tray: true,
            sink_device: None,
            hidden_devices: Vec::new(),
            sidebar_collapsed: false,
            auto_setup_done: false,
            renamed_devices: BTreeMap::new(),
            language: crate::i18n::Language::Auto,
            theme: Theme::default(),
            hotkeys: Hotkeys::default(),
            overlay: OverlaySettings::default(),
            streamer: StreamerSettings::default(),
            devices_tidied: false,
            setup_complete: false,
            show_unused_channels: false,
            remote_enabled: false,
            remote_port: 7879,
            remote_token: None,
            remote_iface: None,
            ducking: DuckingSettings::default(),
            check_updates: true,
            update_notified: None,
            update_dismissed: None,
        }
    }
}

impl Settings {
    pub fn channel(&self, ch: Channel) -> &ChannelSettings {
        &self.channels[ch.index()]
    }

    pub fn channel_mut(&mut self, ch: Channel) -> &mut ChannelSettings {
        &mut self.channels[ch.index()]
    }

    pub fn eq_for(&self, t: EqTarget) -> &EqSettings {
        match t {
            EqTarget::Channel(ch) => &self.channel(ch).eq,
            EqTarget::Mic => &self.mic.eq,
        }
    }

    pub fn eq_for_mut(&mut self, t: EqTarget) -> &mut EqSettings {
        match t {
            EqTarget::Channel(ch) => &mut self.channel_mut(ch).eq,
            EqTarget::Mic => &mut self.mic.eq,
        }
    }

    pub fn presets_for(&self, t: EqTarget) -> impl Iterator<Item = &UserPreset> {
        self.presets.iter().filter(move |p| p.target == t)
    }

    fn user_preset(&self, t: EqTarget, name: &str) -> Option<&UserPreset> {
        self.presets_for(t).find(|p| p.name == name)
    }

    pub fn is_user_preset(&self, t: EqTarget, name: &str) -> bool {
        self.user_preset(t, name).is_some()
    }

    /// EQ guardado en un preset (primero los del usuario, luego los integrados).
    pub fn preset_eq(&self, t: EqTarget, name: &str) -> Option<EqSettings> {
        self.user_preset(t, name).map(|p| p.eq.clone()).or_else(|| EqSettings::preset(name))
    }

    pub fn active_preset(&self, t: EqTarget) -> Option<&str> {
        self.active_presets.get(t.key()).map(String::as_str)
    }

    /// true si el EQ actual ya no coincide con el preset que se aplicó.
    pub fn preset_modified(&self, t: EqTarget) -> bool {
        match self.active_preset(t).and_then(|n| self.preset_eq(t, n)) {
            Some(eq) => &eq != self.eq_for(t),
            None => false,
        }
    }

    pub fn apply_preset(&mut self, t: EqTarget, name: &str) -> bool {
        let Some(eq) = self.preset_eq(t, name) else { return false };
        *self.eq_for_mut(t) = eq;
        self.active_presets.insert(t.key().into(), name.into());
        true
    }

    /// Guarda el EQ actual con ese nombre (sobrescribe si ya existe) y lo marca como activo.
    pub fn save_preset(&mut self, t: EqTarget, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let eq = self.eq_for(t).clone();
        match self.presets.iter_mut().find(|p| p.target == t && p.name == name) {
            Some(p) => p.eq = eq,
            None => self.presets.push(UserPreset { name: name.into(), target: t, favorite: false, eq }),
        }
        self.active_presets.insert(t.key().into(), name.into());
    }

    pub fn delete_preset(&mut self, t: EqTarget, name: &str) {
        self.presets.retain(|p| !(p.target == t && p.name == name));
        if self.active_preset(t) == Some(name) {
            self.active_presets.remove(t.key());
        }
    }

    pub fn toggle_favorite(&mut self, t: EqTarget, name: &str) {
        if let Some(p) = self.presets.iter_mut().find(|p| p.target == t && p.name == name) {
            p.favorite = !p.favorite;
        }
    }

    /// IDs de todos los dispositivos que no son la salida real (canales, envío del micro, salida
    /// silenciosa y salida de la retransmisión). La de la retransmisión solo cuenta con el modo
    /// streamer activado: apagado no suena nada por ella y puede ser tu salida normal.
    pub fn virtual_device_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.channels.iter().filter_map(|c| c.device.clone()).collect();
        ids.extend(self.mic.output_device.clone());
        ids.extend(self.sink_device.clone());
        if self.streamer.enabled {
            ids.extend(self.streamer.device.clone());
        }
        ids
    }

    /// Solo está asignado el cable del micro: ni canales, ni salida silenciosa, ni retransmisión.
    pub fn only_mic_assigned(&self) -> bool {
        self.mic.output_device.is_some() && self.sink_device.is_none() && !self.streamer.enabled && self.channels.iter().all(|c| c.device.is_none())
    }

    /// Modo «solo micrófono»: Rust Sonar procesa el micro y no toca el sonido de las apps. Los
    /// canales se ocultan, salvo que se pida lo contrario en Ajustes.
    pub fn mic_only(&self) -> bool {
        self.only_mic_assigned() && !self.show_unused_channels
    }

    /// La lista en orden. `None` (solo en cabeza) es «Predeterminado de Windows»; la de un canal sin
    /// salida propia está vacía.
    pub fn priority(&self, list: PriorityList) -> Vec<Option<String>> {
        let with_first = |first: &Option<String>, rest: &[String]| std::iter::once(first.clone()).chain(rest.iter().cloned().map(Some)).collect();
        let mut l: Vec<Option<String>> = match list {
            PriorityList::Output => with_first(&self.output_device, &self.output_fallbacks),
            PriorityList::Mic => with_first(&self.mic.input_device, &self.mic.input_fallbacks),
            PriorityList::Channel(ch) => self.channel(ch).outputs.iter().cloned().map(Some).collect(),
        };
        crate::priority::normalize(&mut l);
        l
    }

    pub fn set_priority(&mut self, list: PriorityList, mut l: Vec<Option<String>>) {
        crate::priority::normalize(&mut l);
        let mut rest: Vec<String> = l.iter().skip(1).flatten().cloned().collect();
        let first = l.into_iter().next().flatten();
        match list {
            PriorityList::Output => (self.output_device, self.output_fallbacks) = (first, rest),
            PriorityList::Mic => (self.mic.input_device, self.mic.input_fallbacks) = (first, rest),
            PriorityList::Channel(ch) => {
                rest.splice(0..0, first);
                self.channel_mut(ch).outputs = rest;
            }
        }
    }

    /// Elegir en un desplegable: pasa a ser la primera opción. Con reservas, la que estaba baja un
    /// puesto en vez de perderse.
    pub fn prefer(&mut self, list: PriorityList, id: Option<String>) {
        let mut l = self.priority(list);
        if l.len() > 1 {
            l.insert(0, id);
        } else {
            l = vec![id];
        }
        self.set_priority(list, l);
    }

    /// Elegir en un desplegable sabiendo qué hay conectado (`devices`). Si el preferido está
    /// desenchufado, lo elegido hace de reserva: al volver a conectarlo se regresa a él.
    pub fn choose(&mut self, list: PriorityList, id: Option<String>, devices: &[DeviceInfo]) {
        let mut l = self.priority(list);
        let order: Vec<String> = l.iter().flatten().cloned().collect();
        let gone = |x: &&Option<String>| x.as_ref().is_some_and(|x| crate::priority::find(x, devices, &order, &self.device_names).is_none());
        let missing = l.iter().take_while(gone).count();
        if !self.auto_switch || missing == 0 || id.is_none() {
            return self.prefer(list, id);
        }
        l.retain(|x| *x != id);
        l.insert(missing, id);
        self.set_priority(list, l);
    }

    /// Dispositivos reales conectados, con su lista: los virtuales no cuentan nunca.
    fn real_devices<'a>(&self, devices: &'a crate::state::Devices) -> Vec<(PriorityList, &'a DeviceInfo)> {
        let ours = self.virtual_device_ids();
        let outputs = devices.outputs.iter().map(|d| (PriorityList::Output, d));
        outputs
            .chain(devices.inputs.iter().map(|d| (PriorityList::Mic, d)))
            .filter(|(_, d)| !ours.contains(&d.id) && !crate::virtual_devices::is_virtual_cable(&d.name))
            .collect()
    }

    fn connected_names(&self, devices: &crate::state::Devices) -> BTreeSet<String> {
        self.real_devices(devices).iter().map(|(_, d)| crate::priority::base_name(&d.name)).collect()
    }

    /// ¿Se ha conectado o desconectado algo real desde la última vez que se miró?
    pub fn connections_moved(&self, devices: &crate::state::Devices) -> bool {
        self.connected_devices.as_ref() != Some(&self.connected_names(devices))
    }

    /// Apunta lo conectado y pone el primero lo que se acaba de conectar, si el usuario lo quiere. Lo
    /// que ya está en la lista conserva el puesto que tenga: ese orden lo ha decidido él.
    pub fn note_connections(&mut self, devices: &crate::state::Devices) {
        let now = self.connected_names(devices);
        let Some(before) = self.connected_devices.replace(now) else { return };
        if !self.use_new_devices {
            return;
        }
        for (list, d) in self.real_devices(devices) {
            if before.contains(&crate::priority::base_name(&d.name)) || crate::priority::is_incidental(&d.name) {
                continue;
            }
            let mut l = self.priority(list);
            let order: Vec<String> = l.iter().flatten().cloned().collect();
            let listed = order.iter().any(|id| crate::priority::find(id, std::slice::from_ref(d), &order, &self.device_names).is_some());
            if !listed {
                l.insert(0, Some(d.id.clone()));
                self.set_priority(list, l);
            }
        }
    }

    /// ¿Van todos los canales juntos por la salida general? Uno con salida propia ya los separa, se
    /// haya puesto desde donde se haya puesto (su pestaña, la API o una versión anterior).
    pub fn outputs_linked(&self) -> bool {
        !self.outputs_split && self.channels.iter().all(|c| c.outputs.is_empty())
    }

    /// Unir o separar las salidas. Al unir se guardan las de cada canal y al separar se recuperan.
    pub fn link_outputs(&mut self, linked: bool) {
        if linked == self.outputs_linked() {
            return;
        }
        self.outputs_split = !linked;
        for (c, saved) in self.channels.iter_mut().zip(&mut self.split_memory) {
            if linked {
                *saved = std::mem::take(&mut c.outputs);
            } else {
                c.outputs = std::mem::take(saved);
            }
        }
    }

    /// Elegir la salida desde la tira de un canal: unidas, cambia la de todos; separadas, solo la suya
    /// (None = la general).
    pub fn choose_channel_output(&mut self, ch: Channel, id: Option<String>, devices: &[DeviceInfo]) {
        if self.outputs_linked() {
            self.choose(PriorityList::Output, id, devices);
            return;
        }
        // Al quitar la última salida propia no deben volver a unirse solas.
        self.outputs_split = true;
        match id {
            Some(id) => self.choose(PriorityList::Channel(ch), Some(id), devices),
            None => self.set_priority(PriorityList::Channel(ch), Vec::new()),
        }
    }

    /// Lo que el motor necesita para elegir dispositivo. `forbidden`: los que nunca valen.
    pub fn wish(&self, list: PriorityList, forbidden: Vec<String>) -> crate::priority::Wish {
        let l = self.priority(list);
        let auto = l.first().is_some_and(Option::is_none);
        let order: Vec<String> = l.into_iter().flatten().collect();
        let names = order.iter().filter_map(|id| Some((id.clone(), self.device_names.get(id)?.clone()))).collect();
        // Un canal sin su salida ya tiene a dónde ir: la general.
        let spare = self.auto_switch && !matches!(list, PriorityList::Channel(_));
        crate::priority::Wish { auto, spare, order, forbidden, names }
    }

    /// `device_names` al día: nombres actuales de lo conectado, los recordados del resto y nada que ya
    /// no esté en ninguna lista.
    pub fn known_names(&self, devices: &crate::state::Devices) -> BTreeMap<String, String> {
        PriorityList::ALL
            .iter()
            .flat_map(|l| self.priority(*l))
            .flatten()
            .chain(self.split_memory.iter().flatten().cloned())
            .filter_map(|id| {
                let now = devices.outputs.iter().chain(&devices.inputs).find(|d| d.id == id).map(|d| &d.name);
                let name = now.or_else(|| self.device_names.get(&id))?.clone();
                Some((id, name))
            })
            .collect()
    }

    /// Problemas de configuración de los dispositivos virtuales (para avisar en la UI).
    pub fn virtual_device_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let ids = self.virtual_device_ids();
        for (i, id) in ids.iter().enumerate() {
            if ids[..i].contains(id) {
                out.push(tr!("El mismo dispositivo virtual está asignado a dos funciones; cada una necesita el suyo.", "The same virtual device is assigned to two roles; each one needs its own.").into());
                break;
            }
        }
        {
            let own = self.channels.iter().flat_map(|c| &c.outputs);
            if self.output_device.iter().chain(&self.output_fallbacks).chain(own).any(|id| ids.contains(id)) {
                out.push(tr!("La salida (auriculares) no puede ser un dispositivo virtual, la salida silenciosa ni la de retransmisión.", "The output (headphones) can't be a virtual device, the silent output or the stream output.").into());
            }
        }
        out
    }

    /// El modo streamer está activado y su mezcla tiene por dónde salir.
    pub fn stream_active(&self) -> bool {
        self.streamer.enabled && self.streamer.device.is_some()
    }

    /// Ganancia de un canal en la mezcla de retransmisión. El ChatMix no cuenta (es para lo que oyes
    /// tú); la ganancia del canal sí, porque es parte del sonido del canal.
    pub fn stream_gain(&self, ch: Channel) -> f32 {
        let send = &self.streamer.channels[ch.index()];
        if !self.stream_active() || send.muted {
            return 0.0;
        }
        send.volume * crate::dsp::db_to_lin(self.channel(ch).boost_db.clamp(-12.0, 12.0))
    }

    /// Volumen general de la mezcla de retransmisión.
    pub fn stream_master_gain(&self) -> f32 {
        if !self.stream_active() || self.streamer.muted { 0.0 } else { self.streamer.volume }
    }

    /// Ganancia del micro en la retransmisión (va después de su volumen y su silencio: silenciar el
    /// micro lo silencia también en el directo).
    pub fn stream_mic_gain(&self) -> f32 {
        let send = &self.streamer.mic;
        if !self.stream_active() || !self.mic.enabled || send.muted { 0.0 } else { send.volume }
    }

    pub fn is_ignored(&self, exe: &str) -> bool {
        self.ignored_apps.contains(&exe.to_ascii_lowercase())
    }

    pub fn route_for(&self, exe: &str) -> Channel {
        self.app_routes
            .get(&exe.to_ascii_lowercase())
            .copied()
            .unwrap_or(self.default_channel)
    }

    /// Ganancia extra que aplica el ChatMix a cada canal (solo afecta a Juego y Chat).
    pub fn chatmix_gain(&self, ch: Channel) -> f32 {
        if !self.chatmix_enabled {
            return 1.0;
        }
        let m = self.chatmix.clamp(-1.0, 1.0);
        match ch {
            Channel::Game if m > 0.0 => 1.0 - m,
            Channel::Chat if m < 0.0 => 1.0 + m,
            _ => 1.0,
        }
    }

    pub fn path() -> PathBuf {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        base.join("RustSonar").join("config.json")
    }

    pub fn load() -> Settings {
        Self::load_from(&Self::path())
    }

    /// Si el archivo está dañado se empieza con los valores por defecto, pero antes se guarda una
    /// copia al lado: el siguiente guardado lo sobrescribiría.
    fn load_from(path: &std::path::Path) -> Settings {
        Self::try_load(path).unwrap_or_else(|e| {
            eprintln!("[config] {}: {e:#}", path.display());
            let _ = std::fs::copy(path, path.with_extension("json.bak"));
            Settings::default()
        })
    }

    /// Error si el archivo existe pero no se puede leer; sin archivo, los valores por defecto.
    fn try_load(path: &std::path::Path) -> anyhow::Result<Settings> {
        let text = match std::fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
            r => r?,
        };
        // Un editor de Windows (o PowerShell 5) puede guardarlo con BOM: no es motivo para perder la configuración.
        Ok(serde_json::from_str(text.trim_start_matches('\u{feff}'))?)
    }

    /// Cambia solo el tema en el archivo (con la app cerrada). No toca un archivo que no entiende.
    pub fn save_theme(theme: Theme) -> anyhow::Result<()> {
        Self::save_theme_to(&Self::path(), theme)
    }

    fn save_theme_to(path: &std::path::Path, theme: Theme) -> anyhow::Result<()> {
        Settings { theme, ..Self::try_load(path)? }.save_to(path)
    }

    pub fn save(&self) -> anyhow::Result<()> {
        self.save_to(&Self::path())
    }

    fn save_to(&self, path: &std::path::Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Escribe en un temporal y renombra para no dejar el JSON a medias si se cierra el programa.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_is_saved_by_name_and_tolerates_missing_or_unknown_ones() {
        for t in Theme::ALL {
            let json = serde_json::to_string_pretty(&Settings { theme: t, ..Default::default() }).unwrap();
            // El instalador busca este texto tal cual para saber qué tema hay puesto.
            assert!(json.contains(&format!("\"theme\": \"{}\"", t.id())));
            assert_eq!(serde_json::from_str::<Settings>(&json).unwrap().theme, t);
        }
        let read = |json| serde_json::from_str::<Settings>(json).unwrap();
        assert_eq!(read(r#"{"api_port":9000}"#).theme, Theme::Glass);
        let s = read(r#"{"api_port":9000,"theme":"neon"}"#);
        assert_eq!((s.theme, s.api_port), (Theme::Glass, 9000));
        assert_eq!(read(r#"{"api_port":9000,"theme":null}"#).api_port, 9000);
    }

    #[test]
    fn saving_the_theme_keeps_the_rest_and_a_damaged_file_is_not_lost() {
        let dir = std::env::temp_dir().join(format!("rust-sonar-test-{}", std::process::id()));
        let path = dir.join("config.json");
        // Recién instalado: ni archivo ni carpeta.
        Settings::save_theme_to(&path, Theme::Light).unwrap();
        assert_eq!(Settings::load_from(&path), Settings { theme: Theme::Light, ..Default::default() });
        // Actualización: solo cambia el tema.
        let mine = Settings { master_volume: 0.3, api_port: 9000, ..Default::default() };
        mine.save_to(&path).unwrap();
        Settings::save_theme_to(&path, Theme::Dark).unwrap();
        assert_eq!(Settings::load_from(&path), Settings { theme: Theme::Dark, ..mine });
        // Dañado: el instalador no lo pisa y la app deja una copia.
        std::fs::write(&path, "{ a medias").unwrap();
        assert!(Settings::save_theme_to(&path, Theme::Light).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ a medias");
        assert_eq!(Settings::load_from(&path), Settings::default());
        assert_eq!(std::fs::read_to_string(dir.join("config.json.bak")).unwrap(), "{ a medias");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn chatmix_center_keeps_both() {
        let s = Settings::default();
        assert_eq!(s.chatmix_gain(Channel::Game), 1.0);
        assert_eq!(s.chatmix_gain(Channel::Chat), 1.0);
    }

    #[test]
    fn chatmix_towards_chat_lowers_game() {
        let s = Settings { chatmix: 0.75, ..Default::default() };
        assert!((s.chatmix_gain(Channel::Game) - 0.25).abs() < 1e-6);
        assert_eq!(s.chatmix_gain(Channel::Chat), 1.0);
        assert_eq!(s.chatmix_gain(Channel::Media), 1.0);
    }

    #[test]
    fn settings_roundtrip_json() {
        let mut s = Settings::default();
        s.app_routes.insert("discord".into(), Channel::Chat);
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.route_for("Discord"), Channel::Chat);
        assert_eq!(back.route_for("game"), Channel::Game);
    }

    #[test]
    fn presets_save_apply_and_detect_changes() {
        let mut s = Settings::default();
        let t = EqTarget::Channel(Channel::Game);
        assert!(s.apply_preset(t, "Graves+"));
        assert_eq!(s.active_preset(t), Some("Graves+"));
        assert!(!s.preset_modified(t));

        s.eq_for_mut(t).bands[3].gain_db = 4.0;
        assert!(s.preset_modified(t));

        s.save_preset(t, "Mi FPS");
        assert!(s.is_user_preset(t, "Mi FPS"));
        assert!(!s.preset_modified(t));
        // Un preset de Juego no aparece en Chat.
        assert_eq!(s.presets_for(EqTarget::Channel(Channel::Chat)).count(), 0);

        s.toggle_favorite(t, "Mi FPS");
        assert!(s.presets_for(t).next().unwrap().favorite);

        s.delete_preset(t, "Mi FPS");
        assert_eq!(s.active_preset(t), None);
        assert!(!s.apply_preset(t, "Mi FPS"));
    }

    #[test]
    fn eq_target_keys_roundtrip() {
        for t in EqTarget::ALL {
            assert_eq!(EqTarget::parse(t.key()), Some(t));
        }
    }

    #[test]
    fn detects_virtual_device_conflicts() {
        let mut s = Settings::default();
        assert!(s.virtual_device_problems().is_empty());
        s.channel_mut(Channel::Game).device = Some("A".into());
        s.channel_mut(Channel::Chat).device = Some("A".into());
        assert_eq!(s.virtual_device_problems().len(), 1);
        s.channel_mut(Channel::Chat).device = Some("B".into());
        s.output_device = Some("B".into());
        assert_eq!(s.virtual_device_problems().len(), 1);
        assert_eq!(s.virtual_device_ids(), vec!["A".to_string(), "B".to_string()]);
    }

    #[test]
    fn mic_only_needs_the_mic_cable_and_nothing_else() {
        let mut s = Settings::default();
        assert!(!s.mic_only(), "sin nada asignado se capturan las apps, como siempre");
        s.mic.output_device = Some("cable".into());
        assert!(s.mic_only());
        s.show_unused_channels = true;
        assert!(!s.mic_only());
        s.show_unused_channels = false;
        s.streamer.enabled = true;
        assert!(!s.mic_only(), "la retransmisión necesita los canales");
        s.streamer.enabled = false;
        s.sink_device = Some("hd".into());
        assert!(!s.mic_only());
        s.sink_device = None;
        s.channel_mut(Channel::Aux).device = Some("vm".into());
        assert!(!s.mic_only());
    }

    #[test]
    fn stream_device_only_conflicts_with_streamer_mode_on() {
        let mut s = Settings { output_device: Some("hd".into()), ..Default::default() };
        s.streamer.device = Some("hd".into());
        assert!(s.virtual_device_problems().is_empty());
        assert!(s.virtual_device_ids().is_empty(), "el motor debe poder abrir la salida");
        s.streamer.enabled = true;
        assert_eq!(s.virtual_device_problems().len(), 1);
    }

    #[test]
    fn hotkey_assign_moves_combination() {
        let mut h = Hotkeys::default();
        let mic = h.mic.clone();
        let chat = HotkeyAction::Mute(MuteTarget::Channel(Channel::Chat));
        h.assign(chat, mic.clone());
        assert_eq!(h.mic, None);
        assert_eq!(h.get(chat), mic.as_ref());
        // También entre silencios y volumen.
        let up = HotkeyAction::Volume { stream: true, up: true };
        h.assign(up, mic.clone());
        assert_eq!(h.get(chat), None);
        assert_eq!(h.volume[3], mic);
        let mut s = Settings::default();
        MuteTarget::Channel(Channel::Aux).toggle(&mut s);
        assert!(MuteTarget::Channel(Channel::Aux).is_muted(&s));
        assert!(!MuteTarget::Mic.is_muted(&s));
    }

    #[test]
    fn hotkey_ids_are_unique_and_roundtrip() {
        let ids: Vec<i32> = HotkeyAction::all().map(HotkeyAction::id).collect();
        assert_eq!(ids.len(), 11);
        for (i, id) in ids.iter().enumerate() {
            assert!(!ids[..i].contains(id));
            assert_eq!(HotkeyAction::from_id(*id).map(HotkeyAction::id), Some(*id));
        }
    }

    #[test]
    fn volume_hotkeys_step_and_unmute() {
        let mut s = Settings { master_volume: 0.73, master_muted: true, ..Default::default() };
        let t = HotkeyAction::Volume { stream: false, up: true }.run(&mut s);
        assert_eq!(t, Some(MuteTarget::Master));
        assert!((s.master_volume - 0.75).abs() < 1e-6);
        assert!(!s.master_muted);
        s.streamer.volume = 0.02;
        HotkeyAction::Volume { stream: true, up: false }.run(&mut s);
        assert_eq!(s.streamer.volume, 0.0);
        assert!((s.master_volume - 0.75).abs() < 1e-6);
    }

    #[test]
    fn stream_gains_need_streamer_mode_and_device() {
        let mut s = Settings::default();
        s.streamer.channels[Channel::Media.index()].volume = 0.5;
        assert_eq!(s.stream_gain(Channel::Media), 0.0);
        s.streamer.enabled = true;
        assert_eq!(s.stream_gain(Channel::Media), 0.0, "sin dispositivo no hay retransmisión");
        s.streamer.device = Some("obs".into());
        assert_eq!(s.stream_gain(Channel::Media), 0.5);
        // El ChatMix no toca la retransmisión.
        s.chatmix = 1.0;
        assert_eq!(s.stream_gain(Channel::Game), 1.0);
        s.streamer.channels[Channel::Game.index()].muted = true;
        assert_eq!(s.stream_gain(Channel::Game), 0.0);
        assert_eq!(s.stream_mic_gain(), 0.0, "micro apagado");
        s.mic.enabled = true;
        assert_eq!(s.stream_mic_gain(), 1.0);
        // La salida de retransmisión cuenta como dispositivo no real.
        assert!(s.virtual_device_ids().contains(&"obs".to_string()));
    }

    #[test]
    fn old_config_without_streamer_loads() {
        let json = r#"{"master_volume":0.5,"hotkeys":{"mic":{"ctrl":true,"alt":true,"key":"M"}}}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert!(!s.streamer.enabled);
        assert_eq!(s.streamer.volume, 1.0);
        assert_eq!(s.hotkeys.volume, [None, None, None, None]);
    }

    #[test]
    fn old_config_without_remote_loads() {
        // Configuración de la 0.2.x: sin ningún campo del modo remoto.
        let json = r#"{"master_volume":0.4,"api_port":7878,"streamer":{"enabled":true}}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert!(!s.remote_enabled, "el modo remoto viene apagado");
        assert_eq!(s.remote_port, 7879);
        assert_eq!(s.remote_token, None);
        assert_eq!(s.remote_iface, None);
        assert_eq!(s.api_port, 7878);
        assert!(s.streamer.enabled);
    }

    #[test]
    fn old_config_without_priority_or_limiter_loads() {
        let json = r#"{"output_device":"hs","mic":{"input_device":"m","compressor":true},"channels":[{"volume":0.5},{},{},{}]}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.priority(PriorityList::Output), [Some("hs".to_string())]);
        assert_eq!(s.priority(PriorityList::Mic), [Some("m".to_string())]);
        assert!(PriorityList::ALL[2..].iter().all(|l| s.priority(*l).is_empty()), "cada canal sigue en la salida general");
        assert!(!s.mic.limiter && s.mic.limiter_db == -6.0);
        assert_eq!(Settings::default().priority(PriorityList::Output), [None]);
    }

    #[test]
    fn priority_lists_roundtrip_and_choosing_moves_to_the_top() {
        let l = |v: &[&str]| v.iter().map(|s| (!s.is_empty()).then(|| s.to_string())).collect::<Vec<_>>();
        for list in PriorityList::ALL {
            let mut s = Settings::default();
            s.set_priority(list, l(&["a", "b", "a", "c"]));
            assert_eq!(s.priority(list), l(&["a", "b", "c"]), "{list:?}");
            let s2: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
            assert_eq!(s, s2);
            assert!(PriorityList::ALL.iter().filter(|o| **o != list).all(|o| s.priority(*o).iter().all(Option::is_none)), "no toca las demás");
        }
        let mut s = Settings::default();
        s.prefer(PriorityList::Output, Some("a".into()));
        s.prefer(PriorityList::Output, Some("b".into()));
        assert_eq!(s.priority(PriorityList::Output), l(&["b"]), "sin reservas solo se cambia");
        s.output_fallbacks = vec!["c".into()];
        s.prefer(PriorityList::Output, Some("c".into()));
        assert_eq!(s.priority(PriorityList::Output), l(&["c", "b"]));
        s.prefer(PriorityList::Output, None);
        assert_eq!(s.priority(PriorityList::Output), l(&["", "c", "b"]));
        s.prefer(PriorityList::Output, Some("b".into()));
        assert_eq!(s.priority(PriorityList::Output), l(&["b", "c"]));
    }

    #[test]
    fn choosing_another_while_yours_is_unplugged_does_not_lose_it() {
        let l = |v: &[&str]| v.iter().map(|s| (!s.is_empty()).then(|| s.to_string())).collect::<Vec<_>>();
        let devs = |v: &[&str]| v.iter().map(|id| DeviceInfo { id: id.to_string(), name: format!("Altavoces ({id})") }).collect::<Vec<_>>();
        for list in PriorityList::ALL {
            let after = |order: &[&str], connected: &[&str], id: &str, auto: bool| {
                let mut s = Settings { auto_switch: auto, ..Default::default() };
                s.set_priority(list, l(order));
                s.choose(list, Some(id.into()), &devs(connected));
                s.priority(list)
            };
            assert_eq!(after(&["hs"], &["spk"], "spk", true), l(&["hs", "spk"]), "{list:?}: al volver, hs");
            assert_eq!(after(&["hs", "spk"], &["spk", "mon"], "mon", true), l(&["hs", "mon", "spk"]));
            assert_eq!(after(&["hs", "mon", "spk"], &["spk", "mon"], "spk", true), l(&["hs", "spk", "mon"]));
            assert_eq!(after(&["hs", "spk"], &["hs", "spk"], "spk", true), l(&["spk", "hs"]), "con hs conectado, cambia de verdad");
            assert_eq!(after(&["hs"], &["hs", "spk"], "spk", true), l(&["spk"]));
            assert_eq!(after(&["hs"], &["spk"], "spk", false), l(&["spk"]), "apagado, como siempre");
        }
        let mut s = Settings { output_device: Some("hs".into()), ..Default::default() };
        s.choose(PriorityList::Output, None, &devs(&["spk"]));
        assert_eq!(s.priority(PriorityList::Output), l(&[""]), "«Predeterminado de Windows» se respeta");
    }

    #[test]
    fn only_outputs_and_mics_fall_back_to_any_device() {
        let mut s = Settings::default();
        for list in PriorityList::ALL {
            assert_eq!(s.wish(list, vec![]).spare, !matches!(list, PriorityList::Channel(_)), "{list:?}");
        }
        s.auto_switch = false;
        assert!(!s.wish(PriorityList::Output, vec![]).spare);
        let old: Settings = serde_json::from_str(r#"{"output_device":"hs"}"#).unwrap();
        assert!(old.auto_switch && old.use_new_devices);
    }

    #[test]
    fn plugging_something_in_makes_it_the_preferred_one() {
        use crate::state::Devices;
        let dev = |id: &str, name: &str| DeviceInfo { id: id.into(), name: name.into() };
        let game = dev("game", "Rust Sonar - Juego (VB-Audio Hi-Fi Cable)");
        let (spk, hs) = (dev("spk", "Altavoces (Realtek)"), dev("hs", "Altavoces (VSG Singularity)"));
        let (web, yeti) = (dev("web", "Micrófono (C920)"), dev("yeti", "Micrófono (Blue Yeti)"));
        let before = Devices { outputs: vec![spk.clone(), game.clone()], inputs: vec![web.clone()] };
        let after = Devices { outputs: vec![spk.clone(), game, hs.clone()], inputs: vec![web, yeti] };
        let order = |s: &Settings, l| s.priority(l).into_iter().map(Option::unwrap_or_default).collect::<Vec<_>>();
        let start = |first: Option<&str>, wanted: bool| {
            let mut s = Settings { output_device: first.map(String::from), use_new_devices: wanted, ..Default::default() };
            s.mic.input_device = Some("web".into());
            s.note_connections(&before);
            assert!(!s.connections_moved(&before), "el virtual no cuenta");
            assert_eq!(order(&s, PriorityList::Output), [first.unwrap_or_default()], "al abrir por primera vez no cambia nada");
            assert!(s.connections_moved(&after));
            s.note_connections(&after);
            s
        };
        assert_eq!(order(&start(Some("spk"), false), PriorityList::Output), ["spk"], "apagado, nada");
        assert_eq!(order(&start(None, true), PriorityList::Output), ["hs"], "también desde «Automático»");
        let mut s = start(Some("spk"), true);
        assert_eq!(order(&s, PriorityList::Output), ["hs", "spk"]);
        assert_eq!(order(&s, PriorityList::Mic), ["yeti", "web"]);

        // Un mando y un monitor no se quedan con el sonido.
        let extra = Devices { outputs: vec![spk.clone(), hs, dev("pad", "Altavoces (Wireless Controller)"), dev("tv", "LG (NVIDIA High Definition Audio)")], inputs: vec![] };
        s.note_connections(&extra);
        assert_eq!(order(&s, PriorityList::Output), ["hs", "spk"]);

        // Cada vez que se conecta, no solo la primera; tampoco se queda fuera por haber estado antes.
        s.set_priority(PriorityList::Output, vec![Some("spk".into())]);
        s.note_connections(&before);
        s.note_connections(&after);
        assert_eq!(order(&s, PriorityList::Output), ["hs", "spk"]);
        // Si se ha puesto por debajo a propósito, ahí se queda, también por otro puerto USB.
        s.set_priority(PriorityList::Output, vec![Some("spk".into()), Some("hs".into())]);
        s.device_names.insert("hs".into(), "Altavoces (VSG Singularity)".into());
        s.note_connections(&before);
        s.note_connections(&Devices { outputs: vec![spk, dev("hs2", "Altavoces (2- VSG Singularity)")], inputs: vec![] });
        assert_eq!(order(&s, PriorityList::Output), ["spk", "hs"]);
    }

    #[test]
    fn linked_outputs_move_together_and_split_ones_do_not() {
        let mut s = Settings::default();
        assert!(s.outputs_linked(), "de fábrica, juntas");
        s.choose_channel_output(Channel::Chat, Some("a".into()), &[]);
        assert_eq!(s.output_device.as_deref(), Some("a"));
        assert!(s.channels.iter().all(|c| c.outputs.is_empty()));

        s.link_outputs(false);
        assert!(!s.outputs_linked(), "separadas aunque aún vayan todas a la misma");
        s.choose_channel_output(Channel::Media, Some("b".into()), &[]);
        assert_eq!(s.output_device.as_deref(), Some("a"), "las demás no se mueven");
        assert_eq!(s.channel(Channel::Media).outputs, ["b"]);

        // Unir y volver a separar devuelve lo de cada una, también tras guardar y cargar.
        s.link_outputs(true);
        s.link_outputs(true);
        assert!(s.outputs_linked() && s.channel(Channel::Media).outputs.is_empty());
        s.device_names.insert("b".into(), "Altavoces".into());
        assert_eq!(s.known_names(&crate::state::Devices::default()).len(), 1, "se recuerda el nombre de lo guardado");
        let mut s: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        s.link_outputs(false);
        assert_eq!(s.channel(Channel::Media).outputs, ["b"]);

        // Devolver la última a la general no las une.
        s.choose_channel_output(Channel::Media, None, &[]);
        assert!(s.channel(Channel::Media).outputs.is_empty() && !s.outputs_linked());

        // Configuración de la 0.5.0 con un canal por su cuenta: aparece separada y no pierde nada.
        let old = r#"{"channels":[{},{},{"outputs":["b"]},{}]}"#;
        let mut s: Settings = serde_json::from_str(old).unwrap();
        assert!(!s.outputs_linked());
        s.choose_channel_output(Channel::Media, None, &[]);
        assert!(!s.outputs_linked());
    }

    #[test]
    fn device_names_are_remembered_while_unplugged() {
        use crate::state::{DeviceInfo, Devices};
        let dev = |id: &str, name: &str| DeviceInfo { id: id.into(), name: name.into() };
        let mut s = Settings { output_device: Some("hs".into()), output_fallbacks: vec!["spk".into()], ..Default::default() };
        s.device_names = s.known_names(&Devices { outputs: vec![dev("hs", "Cascos"), dev("spk", "Altavoces"), dev("x", "Otro")], inputs: vec![] });
        assert_eq!(s.device_names.len(), 2);
        s.device_names = s.known_names(&Devices { outputs: vec![dev("spk", "Altavoces nuevos")], inputs: vec![] });
        assert_eq!((s.device_names["hs"].as_str(), s.device_names["spk"].as_str()), ("Cascos", "Altavoces nuevos"));
        assert_eq!(s.wish(PriorityList::Output, vec![]).names.len(), 2);
        s.output_fallbacks.clear();
        assert_eq!(s.known_names(&Devices::default()).len(), 1, "lo que ya no está en ninguna lista se olvida");
    }

    #[test]
    fn feedback_sources_ignored_by_default() {
        let s = Settings::default();
        assert!(s.is_ignored("SteelSeriesSonar"));
        assert!(s.is_ignored("audiodg"));
        assert!(!s.is_ignored("discord"));
    }
}
