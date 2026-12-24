//! Widgets dibujados a mano para que la app no parezca "egui por defecto": fader de mesa de
//! mezclas, vúmetro de LEDs, interruptor animado, botones de icono, slider de ChatMix, tarjetas…

use super::glass;
use super::logo_shape::{LOGO_BARS, LOGO_HW, LOGO_RING};
use super::theme::{self, *};
use crate::state::DeviceInfo;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, InnerResponse, Layout, Margin, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

// ---------------------------------------------------------------------------------------------
// Contenedores
// ---------------------------------------------------------------------------------------------

/// Tarjeta: superficie con borde fino. Con `accent`, dibuja una línea de color arriba.
pub fn card<R>(ui: &mut Ui, accent: Option<Color32>, selected: bool, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    card_with_margin(ui, accent, selected, 20, add)
}

pub fn card_with_margin<R>(
    ui: &mut Ui,
    accent: Option<Color32>,
    selected: bool,
    margin: i8,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    // El cristal va debajo del contenido, pero su tamaño solo se sabe después: se reserva el sitio.
    let back = ui.painter().add(egui::Shape::Noop);
    let resp = egui::Frame::new()
        .stroke(Stroke::new(1.0, Color32::TRANSPARENT))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(margin))
        .show(ui, |ui| ui.vertical(add).inner);
    // El color del canal ya va en la cabecera de cada tarjeta: el marco queda neutro salvo elegida.
    let edge = accent.filter(|_| selected);
    ui.painter().set(back, surface(resp.response.rect, 16, false, edge));
    resp
}

/// Superficie de un elemento elegido (menú, pestañas): más clara que la de las tarjetas.
pub fn selected_surface(ui: &Ui, rect: Rect, radius: u8) {
    ui.painter().add(surface(rect, radius, true, None));
}

/// Fondo de una tarjeta o de un elemento elegido según el tema: panel de cristal o superficie lisa.
fn surface(rect: Rect, radius: u8, selected: bool, edge: Option<Color32>) -> egui::Shape {
    use egui::Shape;
    let c = pal();
    if c.glass {
        return glass::pane(rect, radius as f32, if selected { 1.7 } else { 1.0 }, edge);
    }
    let r = CornerRadius::same(radius);
    if c.light {
        // Elegido: gris suave, sin sombra (el menú ya es blanco). Tarjeta: sombra difusa, casi sin borde.
        if selected {
            return Shape::rect_filled(rect, r, c.surface_3);
        }
        let shadow = egui::Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(14) };
        let stroke = edge.map_or(Stroke::new(1.0, c.border), |e| Stroke::new(1.5, e));
        return Shape::Vec(vec![shadow.as_shape(rect, r).into(), Shape::rect_filled(rect, r, c.surface), Shape::rect_stroke(rect, r, stroke, StrokeKind::Inside)]);
    }
    let fill = if selected { c.surface_3 } else { c.surface };
    let stroke = match edge {
        Some(e) => Stroke::new(1.5, e.gamma_multiply(0.85)),
        None => Stroke::new(1.0, if selected { c.border_strong } else { c.border }),
    };
    let mut shapes = Vec::new();
    // La sombra bajo una tarjeta no se distinguiría del fondo.
    if selected {
        shapes.push(Shape::rect_filled(rect.translate(vec2(0.0, 1.0)), r, c.shadow));
    }
    shapes.push(Shape::rect_filled(rect, r, fill));
    shapes.push(Shape::rect_stroke(rect, r, stroke, StrokeKind::Inside));
    // Brillo fino arriba, como iluminada desde encima.
    let (y, inset) = (rect.top() + 0.5, radius as f32);
    shapes.push(Shape::line_segment([pos2(rect.left() + inset, y), pos2(rect.right() - inset, y)], Stroke::new(1.0, c.highlight)));
    Shape::Vec(shapes)
}

/// Título de sección con icono y subtítulo opcional.
pub fn section_header(ui: &mut Ui, icon: &str, title: &str, subtitle: Option<&str>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(icon).font(theme::icon(18.0)).color(pal().text_2));
        ui.label(RichText::new(title).font(semibold(15.0)).color(pal().text));
    });
    if let Some(sub) = subtitle {
        ui.label(RichText::new(sub).size(12.5).color(pal().text_3));
    }
    ui.add_space(6.0);
}

/// Etiqueta pequeña en monoespaciada para separar grupos (menú, tarjetas).
pub fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(mono(11.5)).color(pal().text_3));
}

/// Icono dentro de un cuadrado redondeado teñido del color del canal.
pub fn badge_icon(ui: &mut Ui, icon: &str, color: Color32, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same((size * 0.28) as u8), vivid(color).gamma_multiply(0.16));
    // La fuente de iconos no tiene cifras: un número saldría invisible.
    let font = if icon.is_ascii() { semibold(size * 0.56) } else { theme::icon(size * 0.56) };
    p.text(rect.center(), Align2::CENTER_CENTER, icon, font, color);
    resp
}

/// Píldora de estado: punto + texto sobre fondo teñido.
pub fn pill(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), medium(11.5), color);
    let size = vec2(galley.size().x + 26.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(11), vivid(color).gamma_multiply(0.14));
    p.circle_filled(pos2(rect.left() + 11.0, rect.center().y), 3.0, vivid(color));
    p.galley(pos2(rect.left() + 19.0, rect.center().y - galley.size().y / 2.0), galley, color);
    resp
}

// ---------------------------------------------------------------------------------------------
// Botones
// ---------------------------------------------------------------------------------------------

/// Botón cuadrado de icono. `active` lo tiñe con `accent` (p. ej. silencio activado).
pub fn icon_button(ui: &mut Ui, icon: &str, tooltip: &str, active: bool, accent: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    let bg = if active {
        accent.gamma_multiply(0.18)
    } else if hovered {
        pal().surface_3
    } else {
        Color32::TRANSPARENT
    };
    p.rect_filled(rect, CornerRadius::same(8), bg);
    let color = if active {
        accent
    } else if hovered {
        pal().text
    } else {
        pal().text_2
    };
    p.text(rect.center(), Align2::CENTER_CENTER, icon, theme::icon(17.0), color);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

/// Botón principal (relleno de acento).
pub fn primary_button(ui: &mut Ui, icon: &str, label: &str) -> Response {
    let text = RichText::new(format!("{icon}  {label}")).font(medium(13.5)).color(pal().on_accent);
    ui.add(egui::Button::new(text).fill(pal().accent).corner_radius(CornerRadius::same(8)).min_size(vec2(0.0, 32.0)))
}

/// Botón secundario (superficie con borde).
pub fn secondary_button(ui: &mut Ui, icon: &str, label: &str, enabled: bool) -> Response {
    let text = RichText::new(format!("{icon}  {label}")).font(medium(13.5));
    ui.add_enabled(
        enabled,
        egui::Button::new(text)
            .fill(pal().surface_2)
            .stroke(Stroke::new(1.0, pal().border_strong))
            .corner_radius(CornerRadius::same(8))
            .min_size(vec2(0.0, 32.0)),
    )
}

/// Botón para acciones que borran cosas (rojo suave con borde rojo).
pub fn danger_button(ui: &mut Ui, icon: &str, label: &str) -> Response {
    let text = RichText::new(format!("{icon}  {label}")).font(medium(13.5)).color(pal().danger);
    ui.add(
        egui::Button::new(text)
            .fill(pal().danger.gamma_multiply(0.10))
            .stroke(Stroke::new(1.0, pal().danger.gamma_multiply(0.55)))
            .corner_radius(CornerRadius::same(8))
            .min_size(vec2(0.0, 32.0)),
    )
}

// ---------------------------------------------------------------------------------------------
// Interruptores
// ---------------------------------------------------------------------------------------------

/// Interruptor animado (on/off).
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    // En claro, apagado: carril gris y botón blanco, como el encendido.
    let off = if pal().light { pal().border_strong } else { pal().surface_3 };
    let track = lerp_color(off, pal().accent, t);
    p.rect_filled(rect, CornerRadius::same(11), track);
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    p.circle_filled(pos2(x, rect.center().y), 8.0, if *on || pal().light { pal().on_accent } else { pal().text_2 });
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Fila "título + descripción … interruptor".
pub fn toggle_row(ui: &mut Ui, on: &mut bool, title: &str, subtitle: &str) -> Response {
    let mut out = None;
    ui.horizontal(|ui| {
        // Deja sitio al interruptor para que el texto largo no se meta debajo.
        let text_w = (ui.available_width() - 56.0).max(80.0);
        ui.vertical(|ui| {
            ui.set_max_width(text_w);
            ui.label(RichText::new(title).font(medium(13.5)).color(pal().text));
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).size(12.0).color(pal().text_3));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            out = Some(toggle(ui, on));
        });
    });
    out.unwrap()
}

// ---------------------------------------------------------------------------------------------
// Fader y vúmetros
// ---------------------------------------------------------------------------------------------

/// Fader vertical de mesa de mezclas. Arrastrar o clic = mover; rueda = ajuste fino;
/// doble clic = volver al 100 %.
pub fn fader(ui: &mut Ui, value: &mut f32, color: Color32, height: f32, dimmed: bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(34.0, height), Sense::click_and_drag());
    let track = Rect::from_center_size(rect.center(), vec2(6.0, height - 18.0));

    if resp.double_clicked() {
        *value = 1.0;
        resp.mark_changed();
    } else if resp.dragged() || resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            *value = ((track.bottom() - p.y) / track.height()).clamp(0.0, 1.0);
            resp.mark_changed();
        }
    }
    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            *value = (*value + scroll * 0.0008).clamp(0.0, 1.0);
            resp.mark_changed();
        }
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }

    let p = ui.painter();
    // Marcas cada 25 %.
    for i in 0..=4 {
        let y = track.bottom() - track.height() * i as f32 / 4.0;
        let w = if i % 2 == 0 { 6.0 } else { 3.0 };
        p.line_segment([pos2(track.left() - 6.0 - w, y), pos2(track.left() - 6.0, y)], Stroke::new(1.0, pal().border_strong));
    }
    p.rect_filled(track, CornerRadius::same(3), pal().surface_3);
    let y = track.bottom() - track.height() * *value;
    let fill_color = if dimmed { pal().text_3 } else { vivid(color) };
    let fill = Rect::from_min_max(pos2(track.left(), y), track.right_bottom());
    if !dimmed && *value > 0.0 && !pal().light {
        // Brillo alrededor del relleno, como las líneas de una gráfica con resplandor.
        for (grow, alpha) in [(7.0, 0.05), (4.0, 0.09), (2.0, 0.16)] {
            p.rect_filled(fill.expand(grow), CornerRadius::same((3.0 + grow) as u8), fill_color.gamma_multiply(alpha));
        }
    }
    p.rect_filled(fill, CornerRadius::same(3), fill_color);

    // Tirador: rectángulo claro con sombra y una línea del color del canal.
    let thumb = Rect::from_center_size(pos2(track.center().x, y), vec2(30.0, 14.0));
    p.rect_filled(thumb.translate(vec2(0.0, 2.0)), CornerRadius::same(4), pal().shadow);
    let thumb_fill = if resp.hovered() || resp.dragged() { Color32::WHITE } else { pal().thumb };
    p.rect_filled(thumb, CornerRadius::same(4), thumb_fill);
    if pal().light {
        // Blanco sobre blanco: el borde lo separa de la tarjeta.
        p.rect_stroke(thumb, CornerRadius::same(4), Stroke::new(1.0, if resp.hovered() { pal().text_3 } else { pal().border_strong }), StrokeKind::Inside);
    }
    p.line_segment(
        [pos2(thumb.left() + 7.0, thumb.center().y), pos2(thumb.right() - 7.0, thumb.center().y)],
        Stroke::new(2.0, fill_color),
    );
    resp
}

fn led_color(frac: f32) -> Color32 {
    if frac > 0.9 {
        vivid(pal().danger)
    } else if frac > 0.72 {
        vivid(pal().warn)
    } else {
        vivid(pal().ok)
    }
}

/// LED apagado: en claro, gris; teñido parecía encendido a medias.
fn unlit(c: Color32) -> Color32 {
    if pal().light { pal().surface_3 } else { c.gamma_multiply(0.10) }
}

/// Vúmetro vertical de LEDs (verde → ámbar → rojo). `level` en 0..1 (escala dB ya aplicada).
pub fn vmeter(ui: &mut Ui, level: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, height), Sense::hover());
    let rect = rect.shrink2(vec2(0.0, 9.0));
    let p = ui.painter();
    let seg_h = 3.0;
    let gap = 2.0;
    let n = ((rect.height() + gap) / (seg_h + gap)) as usize;
    for i in 0..n {
        let frac = (i as f32 + 0.5) / n as f32;
        let y = rect.bottom() - (i as f32) * (seg_h + gap) - seg_h;
        let seg = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), seg_h));
        let c = led_color(frac);
        let lit = frac <= level;
        p.rect_filled(seg, CornerRadius::same(1), if lit { c } else { unlit(c) });
    }
}

/// Vúmetro horizontal de LEDs. Con `color`, una sola tinta en lugar de verde/ámbar/rojo.
pub fn hmeter(ui: &mut Ui, level: f32, width: f32, color: Option<Color32>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 8.0), Sense::hover());
    let p = ui.painter();
    let seg_w = 4.0;
    let gap = 2.0;
    let n = ((rect.width() + gap) / (seg_w + gap)) as usize;
    for i in 0..n {
        let frac = (i as f32 + 0.5) / n as f32;
        let x = rect.left() + i as f32 * (seg_w + gap);
        let seg = Rect::from_min_size(pos2(x, rect.top()), vec2(seg_w, rect.height()));
        let c = color.map_or_else(|| led_color(frac), vivid);
        p.rect_filled(seg, CornerRadius::same(1), if frac <= level { c } else { unlit(c) });
    }
}

// ---------------------------------------------------------------------------------------------
// ChatMix
// ---------------------------------------------------------------------------------------------

/// Slider bipolar con degradado del color de Juego al de Chat y marca central.
pub fn chatmix_slider(ui: &mut Ui, value: &mut f32, game: Color32, chat: Color32, enabled: bool, width: f32) -> Response {
    let sense = if enabled { Sense::click_and_drag() } else { Sense::hover() };
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 28.0), sense);
    let track = Rect::from_center_size(rect.center(), vec2(width - 20.0, 6.0));
    if enabled {
        if resp.double_clicked() {
            *value = 0.0;
            resp.mark_changed();
        } else if resp.dragged() || resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let t = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
                let mut v = t * 2.0 - 1.0;
                if v.abs() < 0.04 {
                    v = 0.0; // imán en el centro
                }
                *value = v;
                resp.mark_changed();
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
    }

    let p = ui.painter();
    let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.35) };
    // Degradado con una malla de 2 colores.
    let mut mesh = egui::Mesh::default();
    let (a, b) = (dim(vivid(game)), dim(vivid(chat)));
    let tl = track.left_top();
    let br = track.right_bottom();
    mesh.colored_vertex(tl, a);
    mesh.colored_vertex(pos2(br.x, tl.y), b);
    mesh.colored_vertex(br, b);
    mesh.colored_vertex(pos2(tl.x, br.y), a);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
    p.line_segment([pos2(track.center().x, rect.top() + 4.0), pos2(track.center().x, rect.bottom() - 4.0)], Stroke::new(1.0, pal().text_3));

    let x = track.left() + (*value * 0.5 + 0.5) * track.width();
    let knob = pos2(x, track.center().y);
    p.circle_filled(knob + vec2(0.0, 1.5), 9.0, pal().shadow);
    p.circle_filled(knob, 9.0, if enabled { Color32::WHITE } else { pal().text_3 });
    if pal().light {
        p.circle_stroke(knob, 9.0, Stroke::new(1.0, pal().border_strong));
    }
    p.circle_filled(knob, 3.0, lerp_color(a, b, *value * 0.5 + 0.5));
    resp
}

// ---------------------------------------------------------------------------------------------
// Varios
// ---------------------------------------------------------------------------------------------

/// Desplegable de dispositivo con icono delante del nombre.
pub fn device_combo(
    ui: &mut Ui,
    id: &str,
    icon: &str,
    value: &mut Option<String>,
    devices: &[DeviceInfo],
    default_label: &str,
    width: f32,
) {
    let name = match value {
        None => default_label.to_string(),
        Some(id) => devices.iter().find(|d| &d.id == id).map(|d| d.name.clone()).unwrap_or(tr!("(no disponible)", "(not available)").into()),
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(RichText::new(format!("{icon}  {name}")).color(pal().text))
        .width(width)
        .truncate()
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, default_label);
            for d in devices {
                ui.selectable_value(value, Some(d.id.clone()), &d.name);
            }
        });
}

/// Mensaje con icono (info / aviso / error / ok).
pub fn notice(ui: &mut Ui, icon: &str, color: Color32, text: &str) {
    egui::Frame::new()
        .fill(vivid(color).gamma_multiply(0.10))
        .stroke(Stroke::new(1.0, vivid(color).gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon).font(theme::icon(15.0)).color(color));
                ui.label(RichText::new(text).size(12.5).color(pal().text));
            });
        });
}

/// Como `widgets::notice`, pero el texto salta de línea (los avisos largos no ensanchan la tarjeta).
pub fn wrapped_notice(ui: &mut Ui, icon: &str, color: Color32, text: &str) {
    egui::Frame::new()
        .fill(vivid(color).gamma_multiply(0.10))
        .stroke(Stroke::new(1.0, vivid(color).gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(icon).font(theme::icon(15.0)).color(color));
                ui.add(egui::Label::new(RichText::new(text).size(12.5).color(pal().text)).wrap());
            });
        });
}

/// Logotipo: anillo con tres barras de onda, del color del texto. Dibujado, sin imágenes; es el mismo dibujo
/// que el icono de la app (`logo_coverage`).
pub fn logo(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let k = size / 64.0;
    let c = rect.center();
    p.circle_stroke(c, LOGO_RING * k, Stroke::new(2.0 * LOGO_HW * k, pal().text));
    for (x, h) in LOGO_BARS {
        let x = c.x + x * k;
        let (top, bottom) = (pos2(x, c.y - h * k), pos2(x, c.y + h * k));
        p.line_segment([top, bottom], Stroke::new(2.0 * LOGO_HW * k, pal().text));
        p.circle_filled(top, LOGO_HW * k, pal().text);
        p.circle_filled(bottom, LOGO_HW * k, pal().text);
    }
}

/// Texto que se recorta con "…" si no cabe.
pub fn truncated(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> Response {
    ui.add(egui::Label::new(text).truncate())
}

/// Punto de actividad (encendido si `on`).
pub fn activity_dot(ui: &mut Ui, on: bool, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, if on { vivid(color) } else { pal().border_strong });
}

/// Borde de un rect (útil para zonas de soltar).
pub fn outline(ui: &Ui, rect: Rect, color: Color32) {
    ui.painter().rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, color), StrokeKind::Inside);
}

pub fn text_width(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), font, pal().text).size().x
}
