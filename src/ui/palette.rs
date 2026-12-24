//! Temas de Rust Sonar: los colores de cada uno, cuál está puesto y su miniatura para elegirlo.
//!
//! Solo depende de egui: el instalador (`installer/ui`) incluye este mismo archivo para que sus
//! colores y sus miniaturas sean los de la app.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Response, Rgba, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};
use std::cell::Cell;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// Paneles translúcidos sobre luces de los colores de los canales.
    #[default]
    Glass,
    /// Negro neutro con superficies lisas (el diseño de la 0.4.0).
    Dark,
    /// Blanco con acento negro.
    Light,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Glass, Theme::Dark, Theme::Light];

    pub fn label(self) -> &'static str {
        match self {
            Theme::Glass => tr!("Cristal", "Glass"),
            Theme::Dark => tr!("Oscuro", "Dark"),
            Theme::Light => tr!("Claro", "Light"),
        }
    }

    /// Nombre en la configuración y en `--set-theme`.
    pub fn id(self) -> &'static str {
        match self {
            Theme::Glass => "glass",
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }

    pub fn from_id(id: &str) -> Option<Theme> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }

    /// Para desarrollo y capturas: `RUST_SONAR_THEME=glass|dark|light` manda sobre la configuración.
    pub fn forced() -> Option<Theme> {
        static FORCED: std::sync::OnceLock<Option<Theme>> = std::sync::OnceLock::new();
        *FORCED.get_or_init(|| Self::from_id(&std::env::var("RUST_SONAR_THEME").ok()?))
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            Theme::Glass => &GLASS,
            Theme::Dark => &DARK,
            Theme::Light => &LIGHT,
        }
    }
}

pub struct Palette {
    pub light: bool,
    /// Luces de fondo y paneles de cristal; si no, superficies lisas.
    pub glass: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub surface_2: Color32,
    pub surface_3: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    /// Brillo del borde de arriba de tarjetas y elementos elegidos.
    pub highlight: Color32,
    /// Hueco hundido (gráfica del EQ, zonas de soltar, campos de texto).
    pub well: Color32,
    /// Líneas de la gráfica del EQ.
    pub grid: Color32,
    /// Menús y globos: opacos o casi, porque egui no puede desenfocar lo que queda detrás.
    pub popup: Color32,
    /// Superficie opaca para lo que se dibuja encima de otras cosas (tiradores, puntos del EQ).
    pub solid: Color32,
    pub solid_hover: Color32,
    pub pressed: Color32,
    pub selection: Color32,
    pub text: Color32,
    pub text_2: Color32,
    pub text_3: Color32,
    /// Acento neutro: botones principales, interruptores y selección; el color queda para los canales.
    pub accent: Color32,
    pub accent_hover: Color32,
    /// Texto e iconos encima del acento (o del color de un canal).
    pub on_accent: Color32,
    pub danger: Color32,
    pub warn: Color32,
    pub ok: Color32,
    pub master: Color32,
    pub mic: Color32,
    /// Mezcla de retransmisión (modo streamer).
    pub stream: Color32,
    /// Juego, Chat, Media y Aux.
    pub channels: [Color32; 4],
    /// Tirador de los faders.
    pub thumb: Color32,
    pub shadow: Color32,
}

impl Palette {
    /// Tinta con opacidad `a` para luces y puntos: blanca sobre oscuro, negra sobre claro.
    #[allow(dead_code)] // solo la usa el instalador
    pub fn ink(&self, a: u8) -> Color32 {
        if self.light { Color32::from_black_alpha(a) } else { white(a) }
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const fn gray(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}

/// Blanco con opacidad `a`: el material de las superficies de cristal.
pub const fn white(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}

static GLASS: Palette = Palette {
    glass: true,
    sidebar: white(7),
    surface: white(14),
    surface_2: white(16),
    surface_3: white(34),
    border: white(24),
    border_strong: white(46),
    well: Color32::from_black_alpha(95),
    grid: white(14),
    popup: Color32::from_rgba_premultiplied(0x1d, 0x1d, 0x1f, 0xfa),
    solid: rgb(0x2b, 0x2b, 0x2d),
    solid_hover: rgb(0x44, 0x44, 0x46),
    pressed: white(44),
    text: gray(0xf5),
    text_2: gray(0xcc),
    text_3: gray(0xaa),
    ..DARK
};

const DARK: Palette = Palette {
    light: false,
    glass: false,
    bg: gray(0x0a),
    sidebar: gray(0x0e),
    surface: gray(0x13),
    surface_2: gray(0x1a),
    surface_3: gray(0x25),
    border: gray(0x21),
    border_strong: gray(0x33),
    highlight: white(0x16),
    well: gray(0x0a),
    grid: gray(0x1c),
    popup: gray(0x1a),
    solid: gray(0x25),
    solid_hover: gray(0x33),
    pressed: gray(0x2c),
    selection: gray(0x5a),
    text: gray(0xed),
    text_2: gray(0xa1),
    text_3: gray(0x6b),
    accent: gray(0xe8),
    accent_hover: Color32::WHITE,
    on_accent: gray(0x0a),
    danger: rgb(0xf8, 0x71, 0x71),
    warn: rgb(0xfb, 0xbf, 0x24),
    ok: rgb(0x34, 0xd3, 0x99),
    master: gray(0xe5),
    mic: rgb(0xf4, 0x72, 0xb6),
    stream: rgb(0xfb, 0x92, 0x3c),
    channels: [rgb(0x34, 0xd3, 0x99), rgb(0x60, 0xa5, 0xfa), rgb(0xfb, 0xbf, 0x24), rgb(0xa7, 0x8b, 0xfa)],
    thumb: gray(0xe2),
    shadow: Color32::from_black_alpha(90),
};

/// Blanco limpio con grises fríos. Los colores de aquí son para letras e iconos, oscuros para leerse
/// sobre blanco; lo que se rellena (faders, puntos, vúmetros) usa su versión viva (`vivid`).
static LIGHT: Palette = Palette {
    light: true,
    glass: false,
    bg: rgb(0xf4, 0xf6, 0xf9),
    sidebar: rgb(0xfd, 0xfd, 0xfe),
    surface: Color32::WHITE,
    surface_2: rgb(0xf7, 0xf8, 0xfa),
    surface_3: rgb(0xe6, 0xe9, 0xee),
    border: rgb(0xe4, 0xe7, 0xec),
    border_strong: rgb(0xcd, 0xd2, 0xda),
    highlight: Color32::TRANSPARENT,
    well: rgb(0xf4, 0xf6, 0xf9),
    grid: rgb(0xe4, 0xe7, 0xec),
    popup: Color32::WHITE,
    solid: Color32::WHITE,
    solid_hover: rgb(0xd5, 0xda, 0xe1),
    pressed: rgb(0xd5, 0xda, 0xe1),
    selection: rgb(0xb4, 0xbd, 0xca),
    text: rgb(0x17, 0x1a, 0x21),
    text_2: rgb(0x46, 0x4d, 0x5a),
    text_3: rgb(0x68, 0x70, 0x7e),
    accent: rgb(0x1d, 0x21, 0x2a),
    accent_hover: rgb(0x39, 0x3f, 0x4c),
    on_accent: Color32::WHITE,
    danger: rgb(0xc8, 0x1e, 0x1e),
    warn: rgb(0xa8, 0x4a, 0x05),
    ok: rgb(0x04, 0x75, 0x55),
    master: rgb(0x3c, 0x42, 0x4e),
    mic: rgb(0xbe, 0x18, 0x5d),
    stream: rgb(0xb8, 0x3a, 0x0a),
    channels: [rgb(0x04, 0x75, 0x55), rgb(0x1f, 0x5a, 0xdb), rgb(0xa8, 0x4a, 0x05), rgb(0x6d, 0x35, 0xdc)],
    thumb: Color32::WHITE,
    shadow: Color32::from_black_alpha(28),
};

/// Tono vivo de un color del tema para rellenar formas. Solo cambia en claro, donde el de las letras es
/// demasiado oscuro para una barra (el ámbar se ve marrón).
#[allow(dead_code)] // el instalador no la usa
pub fn vivid(color: Color32) -> Color32 {
    let c = pal();
    if !c.light {
        return color;
    }
    let pairs = [
        (c.channels[0], rgb(0x10, 0xb9, 0x81)),
        (c.channels[1], rgb(0x3b, 0x82, 0xf6)),
        (c.channels[2], rgb(0xf5, 0x9e, 0x0b)),
        (c.channels[3], rgb(0x8b, 0x5c, 0xf6)),
        (c.mic, rgb(0xec, 0x48, 0x99)),
        (c.stream, rgb(0xf9, 0x73, 0x16)),
        (c.danger, rgb(0xef, 0x44, 0x44)),
        (c.master, rgb(0x5b, 0x64, 0x74)),
    ];
    pairs.into_iter().find(|(text, _)| *text == color).map_or(color, |(_, fill)| fill)
}

thread_local! {
    /// Por hilo: todo lo que dibuja una ventana ocurre en el mismo.
    static CURRENT: Cell<Theme> = const { Cell::new(Theme::Glass) };
}

/// Colores del tema puesto en este hilo.
pub fn pal() -> &'static Palette {
    CURRENT.get().palette()
}

pub fn set(theme: Theme) {
    CURRENT.set(theme);
}

// ---------------------------------------------------------------------------------------------
// Luces del fondo de cristal
// ---------------------------------------------------------------------------------------------

/// Centro (fracción de la ventana), radio (fracción del lado mayor) e intensidad de cada luz.
pub const LIGHTS: [(f32, f32, f32, f32); 4] =
    [(0.16, 0.02, 0.46, 0.26), (0.92, 0.10, 0.44, 0.24), (0.70, 1.04, 0.46, 0.20), (0.04, 0.98, 0.40, 0.22)];

/// Baja la intensidad de los colores que se ven más claros (ámbar, verde) para que todas las luces
/// brillen parecido y el texto se lea igual en cualquier pestaña.
pub fn balanced(color: Color32, alpha: f32) -> f32 {
    let c = Rgba::from(color);
    let luminance = 0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b();
    alpha * (0.30 / luminance.max(0.001)).sqrt().min(1.0)
}

/// Mancha de luz redonda que se apaga suavemente hacia el borde.
pub fn light(center: Pos2, radius: f32, color: Color32, alpha: f32) -> Mesh {
    let alpha = balanced(color, alpha);
    const RINGS: u32 = 14;
    const SEGMENTS: u32 = 48;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color.gamma_multiply(alpha));
    for ring in 1..=RINGS {
        let r = ring as f32 / RINGS as f32;
        let c = color.gamma_multiply(alpha * (1.0 - r * r).powi(2));
        for s in 0..SEGMENTS {
            let (sin, cos) = (s as f32 / SEGMENTS as f32 * TAU).sin_cos();
            mesh.colored_vertex(center + vec2(cos, sin) * radius * r, c);
        }
    }
    let at = |ring: u32, s: u32| 1 + (ring - 1) * SEGMENTS + s % SEGMENTS;
    for s in 0..SEGMENTS {
        mesh.add_triangle(0, at(1, s), at(1, s + 1));
        for ring in 1..RINGS {
            mesh.add_triangle(at(ring, s), at(ring + 1, s), at(ring + 1, s + 1));
            mesh.add_triangle(at(ring, s), at(ring + 1, s + 1), at(ring, s + 1));
        }
    }
    mesh
}

// ---------------------------------------------------------------------------------------------
// Selector
// ---------------------------------------------------------------------------------------------

/// Tarjeta para elegir `theme`: miniatura con sus colores y el nombre debajo.
pub fn tile(ui: &mut Ui, theme: Theme, selected: bool, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, width * 0.62 + 30.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();
    let view = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - 30.0)).shrink(4.0);
    preview(p, view, theme);
    let ring = if selected {
        Stroke::new(2.0, pal().accent)
    } else if resp.hovered() {
        Stroke::new(1.5, pal().text_3)
    } else {
        Stroke::new(1.0, pal().border_strong)
    };
    p.rect_stroke(view.expand(3.0), CornerRadius::same(12), ring, StrokeKind::Inside);

    let (family, color) = if selected { ("semibold", pal().text) } else { ("medium", pal().text_2) };
    let c = pos2(view.left() + 8.0, rect.bottom() - 13.0);
    p.circle_stroke(c, 6.0, Stroke::new(1.5, if selected { pal().accent } else { pal().text_3 }));
    if selected {
        p.circle_filled(c, 3.0, pal().accent);
    }
    p.text(c + vec2(14.0, 0.0), Align2::LEFT_CENTER, theme.label(), FontId::new(13.5, FontFamily::Name(family.into())), color);
    resp
}

/// La app en pequeño: menú lateral y tres tiras con su fader.
fn preview(p: &Painter, rect: Rect, theme: Theme) {
    let c = theme.palette();
    let p = &p.with_clip_rect(p.clip_rect().intersect(rect));
    let at = |x: f32, y: f32| rect.min + rect.size() * vec2(x, y);
    p.rect_filled(rect, CornerRadius::same(9), c.bg);
    if c.glass {
        // Más vivas que en la app, para que se noten en pequeño, y sin llegar a las esquinas redondas.
        for ((x, y, r), color) in [(0.34, 0.22, 0.32), (0.76, 0.30, 0.27), (0.62, 0.86, 0.32)].into_iter().zip([c.channels[0], c.channels[1], c.channels[3]]) {
            p.add(light(at(x, y), rect.width() * r, color, 0.55));
        }
    }
    let side = Rect::from_min_max(rect.min, at(0.22, 1.0));
    p.rect_filled(side, CornerRadius { nw: 9, sw: 9, ne: 0, se: 0 }, c.sidebar);
    p.vline(side.right(), side.y_range(), Stroke::new(1.0, c.border));
    for i in 0..4 {
        let y = 0.16 + 0.15 * i as f32;
        let bar = Rect::from_min_max(at(0.05, y), at(if i % 2 == 0 { 0.17 } else { 0.14 }, y + 0.045));
        p.rect_filled(bar, CornerRadius::same(2), if i == 0 { c.text } else { c.text_3 });
    }
    for (i, volume) in [0.75, 0.45, 0.6].into_iter().enumerate() {
        let x = 0.28 + 0.235 * i as f32;
        let card = Rect::from_min_max(at(x, 0.12), at(x + 0.2, 0.88));
        p.rect_filled(card, CornerRadius::same(5), c.surface);
        p.rect_stroke(card, CornerRadius::same(5), Stroke::new(1.0, c.border), StrokeKind::Inside);
        let track = Rect::from_center_size(card.center(), vec2(4.0, card.height() * 0.72));
        p.rect_filled(track, CornerRadius::same(2), c.surface_3);
        let y = egui::lerp(track.bottom()..=track.top(), volume);
        p.rect_filled(Rect::from_min_max(pos2(track.left(), y), track.max), CornerRadius::same(2), if c.light { [rgb(0x10, 0xb9, 0x81), rgb(0x3b, 0x82, 0xf6), rgb(0xf5, 0x9e, 0x0b)][i] } else { c.channels[i] });
        let thumb = Rect::from_center_size(pos2(track.center().x, y), vec2(14.0, 6.0));
        p.rect_filled(thumb, CornerRadius::same(2), c.thumb);
        if c.light {
            p.rect_stroke(thumb, CornerRadius::same(2), Stroke::new(1.0, c.border_strong), StrokeKind::Inside);
        }
    }
}
