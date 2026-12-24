//! Efecto de cristal: un fondo con luces de color difusas y paneles translúcidos encima.
//!
//! egui no puede desenfocar lo que hay detrás de un panel, pero aquí no hace falta: las luces ya son
//! degradados suaves, y desenfocarlas daría la misma imagen. Son mallas con color por vértice, sin
//! texturas ni pasadas extra de GPU.

use super::palette::{LIGHTS, light, pal, white};
use super::theme::channel_color;
use crate::config::Channel;
use eframe::egui::epaint::{PathShape, PathStroke};
use eframe::egui::{Color32, Mesh, Pos2, Rect, Shape, Ui, lerp, pos2, vec2};
use std::f32::consts::FRAC_PI_2;

/// De qué color son las luces del fondo.
#[derive(Clone, Copy)]
pub enum Tint {
    /// Una luz por canal (pestaña Mezcla).
    Channels,
    /// Todas del color de un canal.
    One(Color32),
    /// Gris (Ajustes).
    Neutral,
}

impl Tint {
    /// Color de cada luz, en el orden de `LIGHTS`.
    fn colors(self) -> [Color32; 4] {
        match self {
            Tint::Channels => [Channel::Game, Channel::Chat, Channel::Media, Channel::Aux].map(channel_color),
            Tint::One(c) => [c; 4],
            Tint::Neutral => [Color32::from_gray(150); 4],
        }
    }
}

/// Opacidad del cristal en la parte de arriba de un panel, la más clara.
pub const PANE_TOP: u8 = 20;

/// Velocidad del cambio de color (1/s).
const FADE: f32 = 7.0;

/// Luz que sigue al ratón: radio (fracción del lado mayor), intensidad y velocidad (1/s).
const CURSOR_RADIUS: f32 = 0.20;
const CURSOR_ALPHA: f32 = 0.08;
const CURSOR_FOLLOW: f32 = 10.0;

#[derive(Default)]
pub struct Backdrop {
    /// Color mostrado de cada luz (0..255). `None` hasta el primer frame.
    shown: Option<[[f32; 3]; 4]>,
    /// Luz del ratón: dónde está y cuánto se ve (0..1). `None` si está apagada.
    cursor: Option<(Pos2, f32)>,
}

impl Backdrop {
    /// Pinta el fondo de toda la ventana. Hay que llamarlo antes que a los paneles. En los temas
    /// sin cristal es un color liso.
    pub fn paint(&mut self, ui: &Ui, tint: Tint) {
        if !pal().glass {
            *self = Self::default();
            ui.painter().rect_filled(ui.ctx().content_rect(), 0.0, pal().bg);
            return;
        }
        let target = tint.colors().map(|c| [c.r() as f32, c.g() as f32, c.b() as f32]);

        let shown = self.shown.get_or_insert(target);
        // Tras un rato en reposo el primer dt es largo: se limita para que no salte de golpe.
        let dt = ui.input(|i| i.stable_dt).min(1.0 / 30.0);
        let k = 1.0 - (-FADE * dt).exp();
        let mut moving = false;
        for (s, t) in shown.iter_mut().flatten().zip(target.iter().flatten()) {
            if (*t - *s).abs() > 1.0 {
                *s += (*t - *s) * k;
                moving = true;
            } else {
                *s = *t;
            }
        }
        moving |= follow(&mut self.cursor, ui.input(|i| i.pointer.hover_pos()), 1.0 - (-CURSOR_FOLLOW * dt).exp());
        if moving {
            ui.ctx().request_repaint();
        }

        let rect = ui.ctx().content_rect();
        let p = ui.painter();
        p.rect_filled(rect, 0.0, pal().bg);
        let side = rect.width().max(rect.height());
        for (&(x, y, radius, alpha), c) in LIGHTS.iter().zip(shown.iter()) {
            let center = rect.min + vec2(rect.width() * x, rect.height() * y);
            let color = Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8);
            p.add(light(center, side * radius, color, alpha));
        }
        if let Some((pos, strength)) = self.cursor {
            p.add(light(pos, side * CURSOR_RADIUS, color_at(pos, rect, shown), CURSOR_ALPHA * strength));
        }
    }
}

/// Acerca la luz del ratón a `target` (o la apaga si el ratón salió). Devuelve si sigue moviéndose.
fn follow(cursor: &mut Option<(Pos2, f32)>, target: Option<Pos2>, k: f32) -> bool {
    let (pos, strength) = match (*cursor, target) {
        (None, None) => return false,
        // Al entrar se enciende donde está el ratón, sin cruzar la ventana.
        (None, Some(t)) => (t, 0.0),
        (Some(c), _) => c,
    };
    let (to, on) = (target.unwrap_or(pos), if target.is_some() { 1.0 } else { 0.0 });
    let next = (pos + (to - pos) * k, strength + (on - strength) * k);
    if next.0.distance(to) < 0.5 && (next.1 - on).abs() < 0.005 {
        *cursor = target.map(|t| (t, 1.0));
        return false;
    }
    *cursor = Some(next);
    true
}

/// Mezcla de los colores de las luces en un punto: pesa más la más cercana.
fn color_at(pos: Pos2, rect: Rect, shown: &[[f32; 3]; 4]) -> Color32 {
    let size = rect.size().max(vec2(1.0, 1.0));
    let mut sum = [0.0; 3];
    let mut total = 0.0;
    for (&(x, y, ..), c) in LIGHTS.iter().zip(shown) {
        let d = (pos - rect.min) / size - vec2(x, y);
        let w = 1.0 / (d.length_sq() + 0.02);
        total += w;
        for (s, c) in sum.iter_mut().zip(c) {
            *s += c * w;
        }
    }
    let [r, g, b] = sum.map(|s| (s / total) as u8);
    Color32::from_rgb(r, g, b)
}

/// Panel de cristal: relleno translúcido más claro arriba y borde iluminado desde la esquina superior
/// izquierda. `strength` aclara el conjunto; con `edge`, el borde es de ese color.
pub fn pane(rect: Rect, radius: f32, strength: f32, edge: Option<Color32>) -> Shape {
    let alpha = |a: f32| white((a * strength).min(255.0) as u8);
    let outline = rounded(rect.shrink(0.5), radius);

    // El color es lineal en `y`, así que un abanico de triángulos lo interpola sin costuras.
    let (top, bottom) = (alpha(PANE_TOP as f32), alpha(8.0));
    let shade = |y: f32| top.lerp_to_gamma(bottom, ((y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0));
    let mut fill = Mesh::default();
    fill.colored_vertex(rect.center(), shade(rect.center().y));
    for &p in &outline {
        fill.colored_vertex(p, shade(p.y));
    }
    let n = outline.len() as u32;
    for i in 0..n {
        fill.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }

    let stroke = match edge {
        Some(c) => PathStroke::new(1.5, c.gamma_multiply(0.85)),
        None => {
            let (lit, dark) = (alpha(74.0), alpha(16.0));
            PathStroke::new_uv(1.0, move |_, p| {
                let u = (p.x - rect.left()) / rect.width().max(1.0);
                let v = (p.y - rect.top()) / rect.height().max(1.0);
                lit.lerp_to_gamma(dark, (u * 0.45 + v * 0.9).clamp(0.0, 1.0))
            })
        }
    };
    Shape::Vec(vec![fill.into(), PathShape { points: outline, closed: true, fill: Color32::TRANSPARENT, stroke }.into()])
}

/// Contorno de un rectángulo redondeado, en el sentido de las agujas del reloj. Los lados rectos
/// llevan puntos intermedios para que el degradado del borde no se note a saltos.
fn rounded(rect: Rect, radius: f32) -> Vec<Pos2> {
    const ARC: usize = 8;
    const SIDE: usize = 6;
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let inner = rect.shrink(r);
    let corners = [inner.left_top(), inner.right_top(), inner.right_bottom(), inner.left_bottom()];
    let mut points: Vec<Pos2> = Vec::with_capacity(4 * (ARC + SIDE));
    for (i, c) in corners.into_iter().enumerate() {
        let start = FRAC_PI_2 * (i as f32 + 2.0);
        for k in 0..=ARC {
            let (sin, cos) = (start + FRAC_PI_2 * k as f32 / ARC as f32).sin_cos();
            points.push(c + vec2(cos, sin) * r);
        }
        let from = points[points.len() - 1];
        let next = corners[(i + 1) % 4];
        let (sin, cos) = (start + FRAC_PI_2).sin_cos();
        let to = next + vec2(cos, sin) * r;
        for k in 1..SIDE {
            let t = k as f32 / SIDE as f32;
            points.push(pos2(lerp(from.x..=to.x, t), lerp(from.y..=to.y, t)));
        }
    }
    points
}

#[cfg(test)]
impl Backdrop {
    pub fn is_showing(&self, tint: Tint) -> bool {
        self.shown == Some(tint.colors().map(|c| [c.r() as f32, c.g() as f32, c.b() as f32]))
    }
}

#[cfg(test)]
impl Backdrop {
    pub fn cursor_light(&self) -> Option<(Pos2, f32)> {
        self.cursor
    }
}

#[cfg(test)]
use super::palette::balanced;

/// Lo que suma la luz del ratón, como mucho, encima de una luz ya multiplicada por su intensidad.
#[cfg(test)]
pub fn cursor_peak(light: Color32) -> Color32 {
    let [r, g, b, a] = light.to_array().map(|v| v as f32 / light.a().max(1) as f32 * 255.0);
    Color32::from_rgba_premultiplied(r as u8, g as u8, b as u8, a as u8).gamma_multiply(balanced(Color32::from_rgb(r as u8, g as u8, b as u8), CURSOR_ALPHA))
}

/// Centro de cada luz (lo más claro del fondo) con todos los colores que puede tomar.
#[cfg(test)]
pub fn brightest_spots() -> Vec<(Color32, (f32, f32))> {
    let tints = Channel::ALL.map(|ch| Tint::One(channel_color(ch))).into_iter().chain([Tint::Channels, Tint::One(pal().mic), Tint::Neutral]);
    tints.flat_map(|t| LIGHTS.into_iter().zip(t.colors()).map(|((x, y, _, a), c)| (c.gamma_multiply(balanced(c, a)), (x, y)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_outline_stays_inside_and_touches_every_side() {
        let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(210.0, 90.0));
        let pts = rounded(rect, 16.0);
        assert!(pts.iter().all(|p| rect.expand(0.01).contains(*p)));
        let bounds = Rect::from_points(&pts);
        assert!((bounds.min - rect.min).length() < 0.01 && (bounds.max - rect.max).length() < 0.01);
    }

    #[test]
    fn rounded_outline_survives_a_radius_larger_than_the_rect() {
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(20.0, 8.0));
        assert!(rounded(rect, 50.0).iter().all(|p| p.is_finite() && rect.expand(0.01).contains(*p)));
    }
}
