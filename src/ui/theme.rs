//! Identidad visual de Rust Sonar: tipografía Inter con etiquetas en monoespaciada, iconos Phosphor y
//! los colores del tema elegido (`palette`). Todo el estilo de egui se configura aquí para que las
//! vistas no repitan colores.

use super::icons;
use crate::config::{Channel, EqTarget};
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, vec2};
use std::sync::Arc;

pub use super::palette::{Theme, pal, set, vivid};

pub fn channel_color(ch: Channel) -> Color32 {
    pal().channels[ch.index()]
}

pub fn channel_icon(ch: Channel) -> &'static str {
    match ch {
        Channel::Game => icons::GAME,
        Channel::Chat => icons::CHAT,
        Channel::Media => icons::MEDIA,
        Channel::Aux => icons::AUX,
    }
}

pub fn target_color(t: EqTarget) -> Color32 {
    match t {
        EqTarget::Channel(ch) => channel_color(ch),
        EqTarget::Mic => pal().mic,
    }
}

pub fn target_icon(t: EqTarget) -> &'static str {
    match t {
        EqTarget::Channel(ch) => channel_icon(ch),
        EqTarget::Mic => icons::MICROPHONE,
    }
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

/// Monoespaciada para etiquetas de sección y cifras pequeñas.
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn icon(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

/// Registra fuentes y estilo. Se llama una vez al crear la ventana.
pub fn install(ctx: &egui::Context, theme: Theme) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    };
    add("inter", include_bytes!("../../assets/fonts/latin-400-normal.ttf"));
    add("inter-medium", include_bytes!("../../assets/fonts/latin-500-normal.ttf"));
    add("inter-semibold", include_bytes!("../../assets/fonts/latin-600-normal.ttf"));
    add("phosphor", include_bytes!("../../assets/fonts/Phosphor.ttf"));

    // Inter primero; Phosphor como respaldo (iconos en línea con el texto); después las de egui
    // para símbolos que Inter-latin no tiene (→, …).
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
    apply(ctx, theme);
}

/// Pone los colores de `theme` en este hilo y en el estilo de egui.
pub fn apply(ctx: &egui::Context, theme: Theme) {
    set(theme);
    let c = pal();
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, semibold(22.0)),
            (TextStyle::Body, FontId::proportional(14.0)),
            (TextStyle::Button, FontId::proportional(13.5)),
            (TextStyle::Small, FontId::proportional(11.5)),
            (TextStyle::Monospace, FontId::monospace(12.5)),
        ]
        .into();

        let sp = &mut style.spacing;
        sp.item_spacing = vec2(10.0, 10.0);
        sp.button_padding = vec2(14.0, 7.0);
        sp.interact_size.y = 32.0;
        sp.slider_width = 180.0;
        sp.combo_width = 200.0;
        sp.icon_width = 16.0;

        let v = &mut style.visuals;
        *v = if c.light { egui::Visuals::light() } else { egui::Visuals::dark() };
        v.panel_fill = c.bg;
        v.window_fill = c.popup;
        v.window_stroke = Stroke::new(1.0, c.border_strong);
        v.window_corner_radius = CornerRadius::same(14);
        v.menu_corner_radius = CornerRadius::same(10);
        v.extreme_bg_color = c.well;
        v.faint_bg_color = c.surface_2;
        v.code_bg_color = c.well;
        v.hyperlink_color = c.accent;
        v.selection.bg_fill = c.selection;
        v.selection.stroke = Stroke::new(1.0, c.accent);
        v.slider_trailing_fill = true;

        let radius = CornerRadius::same(8);
        let w = &mut v.widgets;
        w.noninteractive.bg_stroke = Stroke::new(1.0, c.border);
        w.noninteractive.fg_stroke = Stroke::new(1.0, c.text_2);
        w.noninteractive.corner_radius = radius;

        w.inactive.weak_bg_fill = c.surface_2;
        // `bg_fill` pinta el tirador de los deslizadores, que va encima del carril: opaco.
        // También pinta el carril y las casillas: en claro no puede ser el blanco de la tarjeta.
        w.inactive.bg_fill = if c.light { c.surface_3 } else { c.solid };
        w.inactive.bg_stroke = Stroke::new(1.0, c.border);
        // En claro también es el borde del tirador: en negro pesaba demasiado.
        w.inactive.fg_stroke = Stroke::new(1.0, if c.light { c.text_2 } else { c.text });
        w.inactive.corner_radius = radius;

        w.hovered.weak_bg_fill = c.surface_3;
        w.hovered.bg_fill = c.solid_hover;
        w.hovered.bg_stroke = Stroke::new(1.0, c.border_strong);
        w.hovered.fg_stroke = Stroke::new(1.5, c.text);
        w.hovered.corner_radius = radius;
        w.hovered.expansion = 0.0;

        w.active.weak_bg_fill = c.pressed;
        w.active.bg_fill = c.accent;
        w.active.bg_stroke = Stroke::new(1.0, c.accent);
        w.active.fg_stroke = Stroke::new(1.5, c.text);
        w.active.corner_radius = radius;
        w.active.expansion = 0.0;

        w.open.weak_bg_fill = c.surface_3;
        w.open.bg_stroke = Stroke::new(1.0, c.border_strong);
        w.open.corner_radius = radius;
    });
}
