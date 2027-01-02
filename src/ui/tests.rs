//! Pruebas de la interfaz completa sin ventana: egui dibuja en memoria y se revisa lo dibujado.
//!
//! Solo se hace clic en elementos que cambian la vista o la configuración en memoria: los botones de
//! Ajustes actúan sobre el Windows de verdad (dispositivos, registro).

use super::*;
use crate::config::Settings;
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

struct Harness {
    ctx: egui::Context,
    app: SonarApp,
    size: Vec2,
    time: f64,
}

impl Harness {
    fn new(size: Vec2, edit: impl FnOnce(&mut Settings)) -> Self {
        // Puerto sin nadie escuchando: las pruebas no deben hablar con un motor en marcha.
        let mut s = Settings { api_port: 1, ..Settings::default() };
        edit(&mut s);
        let ctx = egui::Context::default();
        let app = SonarApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), Arc::new(Shared::mirror(s)));
        Self { ctx, app, size, time: 0.0 }
    }

    /// Dibuja un frame y comprueba que toda la geometría es válida. Devuelve los textos y su sitio.
    fn frame(&mut self, events: Vec<Event>) -> Vec<(String, Pos2)> {
        self.time += 1.0 / 30.0;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.time), events, ..Default::default() };
        let app = &mut self.app;
        let mut frame = eframe::Frame::_new_kittest();
        let mut out = self.ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        out.textures_delta.clear(); // no hay GPU a la que subirlas
        let mut texts = Vec::new();
        for s in &out.shapes {
            collect_text(&s.shape, &mut texts);
        }
        let prims = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        assert!(!prims.is_empty());
        for p in prims {
            if let egui::epaint::Primitive::Mesh(m) = p.primitive {
                assert!(m.is_valid(), "índices fuera de la malla");
                assert!(m.vertices.iter().all(|v| v.pos.is_finite()), "vértice no finito");
            }
        }
        texts
    }

    fn settle(&mut self) -> Vec<(String, Pos2)> {
        for _ in 0..3 {
            self.frame(vec![]);
        }
        self.frame(vec![])
    }

    fn click(&mut self, pos: Pos2) {
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
    }
}

fn collect_text(shape: &egui::Shape, out: &mut Vec<(String, Pos2)>) {
    match shape {
        egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.visual_bounding_rect().center())),
        egui::Shape::Vec(v) => v.iter().for_each(|s| collect_text(s, out)),
        _ => {}
    }
}

const SIZES: [Vec2; 4] = [vec2(960.0, 560.0), vec2(1180.0, 690.0), vec2(1366.0, 768.0), vec2(3840.0, 2160.0)];

#[test]
fn every_view_draws_at_every_size_and_mode() {
    for size in SIZES {
        for (streamer, collapsed, theme) in [(false, false, Theme::Glass), (true, false, Theme::Dark), (false, true, Theme::Light), (true, true, Theme::Light)] {
            let mut h = Harness::new(size, |s| {
                s.streamer.enabled = streamer;
                s.theme = theme;
                s.sidebar_collapsed = collapsed;
            });
            for tab in Tab::ALL {
                (h.app.view, h.app.tab) = (View::Mixer, tab);
                assert!(h.settle().len() > 10, "{size:?} {}", tab.label());
            }
            h.app.view = View::Settings;
            assert!(h.settle().len() > 10, "{size:?} ajustes");
        }
    }
}

/// Issue #11: con solo el cable del micro no se ven los canales, y se pueden recuperar.
#[test]
fn mic_only_hides_the_channels_until_asked() {
    let game = Channel::Game.label();
    let shows = |texts: &[(String, Pos2)]| texts.iter().any(|(t, _)| t == game);
    for size in SIZES {
        let mut h = Harness::new(size, |s| s.mic.output_device = Some("cable".into()));
        for tab in [Tab::Mix, Tab::Mic, Tab::Channel(Channel::Game)] {
            (h.app.view, h.app.tab) = (View::Mixer, tab);
            assert!(!shows(&h.settle()), "{size:?} {}", tab.label());
        }
        assert!(h.app.tab == Tab::Mic, "la pestaña oculta lleva a la del micro");
        h.app.shared.update(|s| s.show_unused_channels = true);
        assert!(shows(&h.settle()), "{size:?}");
    }
}

#[test]
fn hovering_everything_is_safe() {
    let size = vec2(1180.0, 690.0);
    let mut h = Harness::new(size, |_| {});
    for view in [View::Mixer, View::Settings] {
        h.app.view = view;
        for x in (5..size.x as i32).step_by(60) {
            for y in (5..size.y as i32).step_by(60) {
                h.frame(vec![Event::PointerMoved(pos2(x as f32, y as f32))]);
            }
        }
    }
}

#[test]
fn clicking_the_tabs_opens_each_one() {
    let mut h = Harness::new(vec2(1366.0, 768.0), |_| {});
    for tab in Tab::ALL.into_iter().rev() {
        let texts = h.settle();
        let (_, pos) = texts.iter().find(|(t, p)| t == tab.label() && p.y < TOPBAR_H).expect("pestaña visible");
        h.click(*pos);
        assert!(h.app.tab == tab, "{}", tab.label());
    }
}

#[test]
fn clicking_the_side_menu_changes_view() {
    let mut h = Harness::new(vec2(1366.0, 768.0), |_| {});
    for (label, view) in [(tr!("Ajustes", "Settings"), View::Settings), (tr!("Mezclador", "Mixer"), View::Mixer)] {
        let texts = h.settle();
        let (_, pos) = texts.iter().find(|(t, p)| t == label && p.x < SIDEBAR_W).expect("elemento del menú");
        h.click(*pos);
        assert!(h.app.view == view, "{label}");
    }
}

/// Las tarjetas de cristal no deben tapar los controles: arrastrar el fader cambia el volumen.
#[test]
fn faders_still_move_inside_glass_cards() {
    let mut h = Harness::new(vec2(1366.0, 768.0), |_| {});
    h.settle();
    let before = h.app.shared.snapshot().master_volume;
    let mut changed = false;
    // Barre la tira Master a media altura hasta dar con el carril.
    for x in (270..420).step_by(12) {
        h.click(pos2(x as f32, 340.0));
        changed |= h.app.shared.snapshot().master_volume != before;
    }
    assert!(changed);
}

#[test]
fn backdrop_reaches_the_tab_color_and_then_rests() {
    let ctx = egui::Context::default();
    let mut b = glass::Backdrop::default();
    let mut run = |tint, time: f64| {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), time: Some(time), ..Default::default() };
        ctx.run_ui(input, |ui| b.paint(ui, tint)).textures_delta.clear();
        b.is_showing(tint)
    };
    assert!(run(glass::Tint::Channels, 0.0));
    let target = glass::Tint::One(pal().mic);
    assert!(!run(target, 0.03), "el cambio debe ser gradual");
    assert!((2..90).any(|i| run(target, i as f64 * 0.03)), "nunca termina de cambiar");
}

#[test]
fn a_light_follows_the_mouse_and_fades_when_it_leaves() {
    let mut h = Harness::new(vec2(1180.0, 690.0), |_| {});
    h.settle();
    assert!(h.app.backdrop.cursor_light().is_none());
    let target = pos2(900.0, 500.0);
    h.frame(vec![Event::PointerMoved(pos2(300.0, 200.0))]);
    h.frame(vec![Event::PointerMoved(target)]);
    let (start, _) = h.app.backdrop.cursor_light().expect("luz encendida");
    assert!(start.distance(target) > 50.0, "debe seguirlo con suavidad");
    (0..60).for_each(|_| drop(h.frame(vec![])));
    let (end, strength) = h.app.backdrop.cursor_light().unwrap();
    assert!(end.distance(target) < 1.0 && strength > 0.99);
    h.frame(vec![Event::PointerGone]);
    (0..90).for_each(|_| drop(h.frame(vec![])));
    assert!(h.app.backdrop.cursor_light().is_none(), "se apaga al salir");
}

/// Contraste WCAG del texto en el peor caso: la zona más iluminada de cada luz bajo una tarjeta.
#[test]
fn text_is_readable_in_every_theme() {
    let over = |dst: [f32; 3], src: Color32| {
        let a = src.a() as f32 / 255.0;
        [src.r(), src.g(), src.b()].iter().zip(dst).map(|(s, d)| *s as f32 + d * (1.0 - a)).collect::<Vec<_>>().try_into().unwrap()
    };
    let lum = |c: [f32; 3]| {
        let l = c.map(|v| {
            let v = v / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]
    };
    let rgb = |c: Color32| [c.r() as f32, c.g() as f32, c.b() as f32];
    let contrast = |a: [f32; 3], b: [f32; 3]| {
        let (a, b) = (lum(a), lum(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    for theme in Theme::ALL {
        theme::set(theme);
        let c = pal();
        // Lo que puede haber debajo del texto: tarjeta y, dentro, un control.
        let mut cards = Vec::new();
        if c.glass {
            for (light, _) in glass::brightest_spots() {
                let lit = over(over(rgb(c.bg), light), glass::cursor_peak(light));
                cards.push(over(lit, palette::white(glass::PANE_TOP)));
            }
        } else {
            cards.extend([rgb(c.bg), rgb(c.sidebar), rgb(c.surface)]);
        }
        for card in cards {
            for bg in [card, over(card, c.surface_2)] {
                for (name, text, min) in [("text", c.text, 7.0), ("text_2", c.text_2, 4.5), ("text_3", c.text_3, 3.0)] {
                    let r = contrast(rgb(text), bg);
                    assert!(r >= min, "{theme:?} {name}: {r:.2} < {min} sobre {bg:?}");
                }
            }
        }
        // El carril de los deslizadores tiene que distinguirse de la tarjeta.
        let ctx = egui::Context::default();
        theme::apply(&ctx, theme);
        assert_ne!(ctx.global_style().visuals.widgets.inactive.bg_fill, c.surface, "{theme:?}");
        // Los tonos vivos solo pintan formas, pero tienen que verse sobre la tarjeta.
        for color in [c.danger, c.warn, c.ok, c.mic, c.stream, c.master].into_iter().chain(c.channels).filter(|_| !c.glass) {
            let r = contrast(rgb(palette::vivid(color)), rgb(c.surface));
            assert!(r >= 2.0, "{theme:?}: {color:?} vivo, {r:.2}");
        }
        // Los colores también son texto: píldoras (sobre su propio tinte) y nombres de canal.
        if !c.glass {
            for color in [c.danger, c.warn, c.ok, c.accent, c.mic, c.stream, c.master].into_iter().chain(c.channels) {
                let pill = over(rgb(c.surface), palette::vivid(color).gamma_multiply(0.14));
                let r = contrast(rgb(color), pill);
                assert!(r >= 4.0, "{theme:?} {color:?}: {r:.2}");
            }
        }
        let r = contrast(rgb(c.on_accent), rgb(c.accent));
        assert!(r >= 7.0, "{theme:?} botón principal: {r:.2}");
    }
}

/// Clic en cada miniatura de Ajustes: cambia la configuración y los colores de toda la ventana.
#[test]
fn clicking_a_theme_tile_changes_the_whole_window() {
    let mut h = Harness::new(vec2(1366.0, 4000.0), |_| {});
    h.app.view = View::Settings;
    for t in [Theme::Light, Theme::Dark, Theme::Glass] {
        let texts = h.settle();
        let (_, pos) = texts.iter().find(|(s, _)| s == t.label()).expect("miniatura visible");
        h.click(*pos - vec2(0.0, 60.0));
        assert_eq!(h.app.shared.snapshot().theme, t);
        h.settle();
        assert_eq!(h.ctx.global_style().visuals.dark_mode, t != Theme::Light);
        assert_eq!(h.ctx.global_style().visuals.panel_fill, t.palette().bg);
    }
}

#[test]
fn ducking_is_off_until_its_switch_is_clicked() {
    for size in SIZES {
        let mut h = Harness::new(size, |_| {});
        h.app.tab = Tab::Channel(Channel::Chat);
        let title = tr!("Bajar el juego cuando alguien habla", "Lower the game when someone talks");
        let texts = h.settle();
        let (_, pos) = texts.iter().find(|(t, _)| t == title).expect("tarjeta en Chat");
        assert!(!h.app.shared.snapshot().ducking.enabled);
        // El interruptor está en la misma fila, pegado al borde derecho y centrado en su alto (que
        // depende de si el subtítulo ocupa una o dos líneas).
        // Desde 40 px: más a la derecha está la barra de desplazamiento.
        for (x, y) in (40..160).step_by(12).flat_map(|x| [(x, 8.0), (x, 18.0)]) {
            if !h.app.shared.snapshot().ducking.enabled {
                h.click(pos2(size.x - x as f32, pos.y + y));
            }
        }
        assert!(h.app.shared.snapshot().ducking.enabled, "{size:?} {pos:?}");
        let texts = h.settle();
        assert!(texts.iter().any(|(t, _)| t == tr!("También Media", "Media too")));
    }
}

#[test]
fn update_banner_shows_and_can_be_dismissed() {
    let shown = |texts: &[(String, Pos2)]| texts.iter().find(|(t, _)| t.starts_with("Rust Sonar 9.9.9")).map(|t| t.1);
    for size in SIZES {
        let mut h = Harness::new(size, |_| {});
        assert!(shown(&h.settle()).is_none());
        h.app.shared.status.write().update.available = Some("9.9.9".into());
        let texts = h.settle();
        let y = shown(&texts).expect("aviso visible").y;
        let close = texts.iter().filter(|(t, p)| t == icons::CLOSE && (p.y - y).abs() < 14.0).map(|t| t.1).next().expect("botón de cerrar");
        h.click(close);
        assert!(shown(&h.settle()).is_none(), "{size:?}");
        assert_eq!(h.app.shared.snapshot().update_dismissed.as_deref(), Some("9.9.9"));
        // La siguiente versión sí avisa.
        h.app.shared.status.write().update.available = Some("9.9.10".into());
        assert!(h.settle().iter().any(|(t, _)| t.starts_with("Rust Sonar 9.9.10")));
    }
}

fn dev(id: &str, name: &str) -> crate::state::DeviceInfo {
    crate::state::DeviceInfo { id: id.into(), name: name.into() }
}

/// Un equipo con de todo: auriculares desenchufados, dos salidas más y dos micros.
fn plug_devices(sh: &Shared) {
    *sh.devices.write() = crate::state::Devices {
        outputs: vec![dev("mon", "LG ULTRAGEAR (NVIDIA High Definition Audio)"), dev("spk", "Altavoces (Realtek(R) Audio)"), dev("game", "Rust Sonar - Juego (VB-Audio Hi-Fi Cable)")],
        inputs: vec![dev("mic-usb", "Micrófono (Blue Yeti)"), dev("mic-web", "Micrófono (HD Webcam C920)")],
    };
    sh.update(|s| {
        s.channel_mut(Channel::Game).device = Some("game".into());
        s.output_device = Some("hs".into());
        s.output_fallbacks = vec!["mon".into()];
        s.device_names.insert("hs".into(), "Auriculares (Arctis Nova 7)".into());
        s.mic.input_device = Some("mic-usb".into());
        s.channel_mut(Channel::Media).outputs = vec!["spk".into()];
    });
    *sh.active_output.write() = Some("mon".into());
    *sh.active_mic.write() = Some("mic-usb".into());
    sh.channel_output.write()[Channel::Media.index()] = Some("spk".into());
}

/// La lista de Ajustes de principio a fin: añadir, subir y quitar, con todos los tamaños.
#[test]
fn priority_list_can_be_edited_with_the_mouse() {
    use crate::config::PriorityList;
    for width in [960.0, 1366.0, 3840.0] {
        let mut h = Harness::new(vec2(width, 4000.0), |_| {});
        plug_devices(&h.app.shared);
        h.app.view = View::Settings;
        let ids = |h: &Harness| h.app.shared.snapshot().priority(PriorityList::Output).into_iter().map(|x| x.unwrap_or_default()).collect::<Vec<_>>();
        let texts = h.settle();
        let find = |texts: &[(String, Pos2)], what: &str| texts.iter().find(|(t, p)| t.starts_with(what) && p.x > SIDEBAR_W && p.y > TOPBAR_H).unwrap_or_else(|| panic!("{width}: falta «{what}»")).1;
        assert!(texts.iter().any(|(t, _)| t == tr!("Desconectado", "Disconnected")));

        // Añadir los altavoces: el dispositivo virtual de Juego no se ofrece.
        h.click(find(&texts, &format!("{}  {}", icons::PLUS, tr!("Añadir dispositivo", "Add device"))));
        let texts = h.settle();
        let option = texts.iter().rev().find(|(t, _)| t.starts_with("Altavoces (Realtek")).expect("en el desplegable").1;
        h.click(option);
        assert_eq!(ids(&h), ["hs", "mon", "spk"], "{width}");

        // Subirlos: la flecha de su misma fila.
        let texts = h.settle();
        let row = |texts: &[(String, Pos2)], name: &str, icon: &str| {
            let y = find(texts, name).y;
            texts.iter().filter(|(t, p)| t == icon && (p.y - y).abs() < 14.0 && p.x > SIDEBAR_W).map(|t| t.1).min_by(|a, b| a.x.total_cmp(&b.x)).expect("botón de la fila")
        };
        let p = row(&texts, "Altavoces (Realtek", icons::UP);
        h.click(p);
        assert_eq!(ids(&h), ["hs", "spk", "mon"], "{width}");

        // Quitar los auriculares que ya no se usan.
        let texts = h.settle();
        let p = row(&texts, "Auriculares (Arctis", icons::CLOSE);
        h.click(p);
        assert_eq!(ids(&h), ["spk", "mon"], "{width}");
        h.settle();
    }
}

/// Con los auriculares desenchufados, elegir otra salida arriba no los olvida: al volver, se regresa.
#[test]
fn picking_a_spare_output_keeps_the_unplugged_one_first() {
    use crate::config::PriorityList;
    let mut h = Harness::new(vec2(1366.0, 768.0), |_| {});
    plug_devices(&h.app.shared);
    h.app.shared.update(|s| s.output_fallbacks.clear());
    let ids = |h: &Harness| h.app.shared.snapshot().priority(PriorityList::Output).into_iter().map(Option::unwrap_or_default).collect::<Vec<_>>();
    let open = |h: &mut Harness| {
        let texts = h.settle();
        let combo = texts.iter().find(|(t, p)| t.starts_with(icons::HEADPHONES) && p.y < TOPBAR_H).expect("desplegable de salida").1;
        h.click(combo);
        h.settle()
    };
    let option = |texts: &[(String, Pos2)], name: &str| texts.iter().rev().find(|(t, _)| t.starts_with(name)).expect("en el desplegable").1;
    // La que ya suena de reserva no cambia nada.
    let p = option(&open(&mut h), "LG ULTRAGEAR");
    h.click(p);
    assert_eq!(ids(&h), ["hs"]);
    let p = option(&open(&mut h), "Altavoces (Realtek");
    h.click(p);
    assert_eq!(ids(&h), ["hs", "spk"]);
}

/// Sin nada elegido se ve el dispositivo que suena, nunca «Predeterminado de Windows».
#[test]
fn the_output_shown_is_always_a_real_device() {
    let mut h = Harness::new(vec2(1366.0, 768.0), |_| {});
    plug_devices(&h.app.shared);
    h.app.shared.update(|s| (s.output_device, s.output_fallbacks) = (None, vec![]));
    let texts = h.settle();
    let (shown, at) = texts.iter().find(|(t, p)| t.starts_with(icons::HEADPHONES) && p.y < TOPBAR_H).expect("desplegable de salida").clone();
    assert!(shown.contains("LG ULTRAGEAR"), "{shown}");
    h.click(at);
    let texts = h.settle();
    assert!(texts.iter().any(|(t, _)| t.starts_with("Altavoces (Realtek")), "está abierto");
    assert!(!texts.iter().any(|(t, _)| t.contains("Predeterminado") || t == tr!("Automático", "Automatic")));
}

/// Desde las tiras del mezclador: unidas, cambiar una las cambia todas; separadas, solo la suya.
#[test]
fn strip_outputs_link_and_split_with_the_mouse() {
    for streamer in [false, true] {
        for size in SIZES {
            let mut h = Harness::new(size, |s| s.streamer.enabled = streamer);
            plug_devices(&h.app.shared);
            h.app.shared.update(|s| {
                s.output_device = Some("mon".into());
                s.output_fallbacks.clear();
                s.channel_mut(Channel::Media).outputs.clear();
            });
            h.app.tab = Tab::Mix;
            let icon = |texts: &[(String, Pos2)], i: &str| {
                let mut v: Vec<Pos2> = texts.iter().filter(|(t, p)| t.starts_with(i) && p.x > SIDEBAR_W && p.y > TOPBAR_H).map(|t| t.1).collect();
                v.sort_by(|a, b| a.x.total_cmp(&b.x));
                v
            };
            // Elige `name` en la tira n (1 = Juego, 2 = Chat…).
            let pick = |h: &mut Harness, n: usize, name: &str| {
                let texts = h.settle();
                // En la misma fila que el botón de unir, una por canal; Master no tiene.
                let link = [icons::LINK, icons::UNLINK].iter().flat_map(|i| icon(&texts, i)).next().expect("botón de unir");
                let row: Vec<Pos2> = {
                    let mut v: Vec<Pos2> = texts.iter().filter(|(_, p)| p.x > SIDEBAR_W && p.x > link.x + 60.0 && (p.y - link.y).abs() < 8.0).map(|t| t.1).collect();
                    v.sort_by(|a, b| a.x.total_cmp(&b.x));
                    v
                };
                assert!(row.len() >= 4, "{size:?}: cuatro canales, {row:?}");
                h.click(row[n - 1]);
                let texts = h.settle();
                let option = texts.iter().rev().find(|(t, _)| t.starts_with(name)).unwrap_or_else(|| panic!("{size:?} {streamer} {n}: falta «{name}» en {texts:?}")).1;
                assert!(option.x > 0.0 && option.x < size.x, "{size:?}: opción fuera de la ventana");
                h.click(option);
                h.settle();
            };
            let outs = |h: &Harness| {
                let s = h.app.shared.snapshot();
                (s.output_device.clone().unwrap_or_default(), s.channels.each_ref().map(|c| c.outputs.join(",")))
            };
            let none = || ["", "", "", ""].map(String::from);

            pick(&mut h, 2, "Altavoces (Realtek");
            assert_eq!(outs(&h), ("spk".into(), none()), "{size:?} unidas");

            let texts = h.settle();
            h.click(icon(&texts, icons::LINK)[0]);
            assert!(!h.app.shared.snapshot().outputs_linked(), "{size:?}");
            pick(&mut h, 3, "LG ULTRAGEAR (");
            assert_eq!(outs(&h), ("spk".into(), ["", "", "mon", ""].map(String::from)), "{size:?} separadas");
            pick(&mut h, 3, tr!("Salida general", "General output"));
            assert_eq!(outs(&h), ("spk".into(), none()), "{size:?} de vuelta a la general");
            pick(&mut h, 4, "LG ULTRAGEAR (");

            let texts = h.settle();
            h.click(icon(&texts, icons::UNLINK)[0]);
            assert_eq!(outs(&h), ("spk".into(), none()), "{size:?} unidas otra vez");
            assert!(h.app.shared.snapshot().outputs_linked());
        }
    }
}

/// Con el preferido desenchufado, la barra de arriba dice por dónde suena de verdad.
#[test]
fn the_top_bar_shows_the_fallback_in_use() {
    let mut h = Harness::new(vec2(1366.0, 768.0), |_| {});
    plug_devices(&h.app.shared);
    let shown = |h: &mut Harness, what: &str| h.settle().iter().any(|(t, p)| p.y < TOPBAR_H && t.contains(what));
    assert!(shown(&mut h, "LG ULTRAGEAR"));
    *h.app.shared.active_output.write() = None;
    assert!(shown(&mut h, "Auriculares (Arctis"));
}

#[test]
fn limiter_switch_works_and_shows_what_it_does() {
    for size in SIZES {
        let mut h = Harness::new(vec2(size.x, 3000.0), |_| {});
        h.app.tab = Tab::Mic;
        let texts = h.settle();
        let pos = texts.iter().find(|(t, _)| t == tr!("Limitador", "Limiter")).expect("en Micrófono").1;
        for (x, y) in (size.x as i32 - 160..size.x as i32 - 40).step_by(12).flat_map(|x| [(x, 8.0), (x, 18.0), (x, 26.0)]) {
            if !h.app.shared.snapshot().mic.limiter {
                h.click(pos2(x as f32, pos.y + y));
            }
        }
        assert!(h.app.shared.snapshot().mic.limiter, "{size:?}");
        h.app.shared.meters.mic_limit.store(7.2);
        assert!(h.settle().iter().any(|(t, _)| t == tr!("Bajando 7 dB", "Lowering 7 dB")));
    }
}

/// Guarda lo que muestra la ventana en un .bmp y avisa en `done`.
pub(super) fn save_shot(ctx: &egui::Context, path: String, done: Arc<std::sync::atomic::AtomicBool>) {
    ctx.request_screenshot(move |image| {
        let [w, h] = image.size;
        let mut bmp = b"BM".to_vec();
        bmp.extend((54 + w as u32 * h as u32 * 4).to_le_bytes());
        for v in [0, 54, 40, w as i32, -(h as i32), 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
            bmp.extend(v.to_le_bytes());
        }
        bmp.extend(image.pixels.iter().flat_map(|p| [p.b(), p.g(), p.r(), 255]));
        std::fs::write(path, bmp).unwrap();
        done.store(true, std::sync::atomic::Ordering::Relaxed);
    });
}

/// Sonda visual: abre una ventana propia (sin motor) y guarda cada vista en cada tema en
/// `target/tema-*.bmp`. `cargo test -- --ignored theme_snapshots`
#[test]
#[ignore]
fn theme_snapshots() {
    use eframe::egui::ViewportCommand;
    use std::sync::atomic::Ordering::Relaxed;
    use winit::platform::windows::EventLoopBuilderExtWindows;

    struct Shots {
        app: SonarApp,
        step: usize,
        frame: usize,
        done: Arc<std::sync::atomic::AtomicBool>,
    }
    const VIEWS: [(&str, View, Tab); 14] = [
        ("mezcla", View::Mixer, Tab::Mix),
        ("unidas", View::Mixer, Tab::Mix),
        ("streamer", View::Mixer, Tab::Mix),
        ("estrecho-mezcla", View::Mixer, Tab::Mix),
        ("juego", View::Mixer, Tab::Channel(Channel::Game)),
        ("chat", View::Mixer, Tab::Channel(Channel::Chat)),
        ("media", View::Mixer, Tab::Channel(Channel::Media)),
        ("micro", View::Mixer, Tab::Mic),
        ("ajustes", View::Settings, Tab::Mix),
        ("ajustes-entero", View::Settings, Tab::Mix),
        ("prioridad", View::Settings, Tab::Mix),
        ("media-salida", View::Mixer, Tab::Channel(Channel::Media)),
        ("estrecho-micro", View::Mixer, Tab::Mic),
        ("estrecho-prioridad", View::Settings, Tab::Mix),
    ];
    impl eframe::App for Shots {
        fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
            let (theme, (name, view, tab)) = (Theme::ALL[self.step / VIEWS.len()], VIEWS[self.step % VIEWS.len()]);
            (self.app.view, self.app.tab) = (view, tab);
            {
                let mut s = self.app.shared.settings.write();
                s.theme = theme;
                s.streamer.enabled = name == "streamer";
                if s.outputs_linked() != (name == "unidas") {
                    s.link_outputs(name == "unidas");
                }
            }
            // Reducido para que quepa toda la página.
            ui.ctx().set_zoom_factor(if name == "ajustes-entero" { 0.42 } else if name.starts_with("estrecho") { 1.42 } else { 1.0 });
            self.app.show_priority = name.ends_with("prioridad") && self.frame < 5;
            self.app.show_channel_output = name == "media-salida" && self.frame < 5;
            eframe::App::ui(&mut self.app, ui, frame);
            ui.ctx().request_repaint();
            self.frame += 1;
            // Con las luces y los interruptores ya quietos.
            if self.frame == 40 {
                save_shot(ui.ctx(), format!("target/tema-{}-{name}.bmp", theme.id()), self.done.clone());
            }
            if self.done.swap(false, Relaxed) {
                (self.step, self.frame) = (self.step + 1, 0);
                if self.step == VIEWS.len() * Theme::ALL.len() {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                    self.step = 0;
                }
            }
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1366.0, 1000.0]).with_decorations(false).with_active(false),
        renderer: eframe::Renderer::Glow,
        event_loop_builder: Some(Box::new(|b| {
            b.with_any_thread(true);
        })),
        ..Default::default()
    };
    let s = Settings { api_port: 1, master_volume: 0.7, ..Settings::default() };
    let shared = Arc::new(Shared::mirror(s));
    plug_devices(&shared);
    shared.update(|s| (s.mic.enabled, s.mic.limiter) = (true, true));
    shared.meters.mic_limit.store(5.0);
    let run = |cc: &eframe::CreationContext<'_>| Ok(Box::new(Shots { app: SonarApp::new(cc, shared), step: 0, frame: 0, done: Default::default() }) as Box<dyn eframe::App>);
    eframe::run_native("Rust Sonar (sonda de temas)", options, Box::new(run)).unwrap();
}

/// Dibuja en memoria lo que egui mandaría a la placa de video, a cualquier escala: así las imágenes
/// de la web salen en 4K aunque el monitor no lo sea.
struct Raster {
    textures: std::collections::HashMap<egui::TextureId, egui::ColorImage>,
    size: [usize; 2],
    pixels: Vec<[f32; 4]>,
}

impl Raster {
    fn upload(&mut self, mut delta: egui::TexturesDelta) {
        for (id, deltas) in std::mem::take(&mut delta.set) {
            for d in deltas {
                let egui::ImageData::Color(image) = d.image;
                let Some([x, y]) = d.pos else {
                    self.textures.insert(id, (*image).clone());
                    continue;
                };
                let whole = self.textures.get_mut(&id).expect("parche de una textura que ya existe");
                for row in 0..image.size[1] {
                    let (from, to) = (row * image.size[0], (y + row) * whole.size[0] + x);
                    whole.pixels[to..to + image.size[0]].copy_from_slice(&image.pixels[from..from + image.size[0]]);
                }
            }
        }
    }

    fn draw(&mut self, prims: &[egui::ClippedPrimitive], scale: f32) {
        let [w, h] = self.size;
        self.pixels = vec![[0.0, 0.0, 0.0, 255.0]; w * h];
        for p in prims {
            let egui::epaint::Primitive::Mesh(mesh) = &p.primitive else { continue };
            let edge = |v: f32, max: usize| (v * scale).round().clamp(0.0, max as f32) as usize;
            let clip = [edge(p.clip_rect.min.x, w), edge(p.clip_rect.min.y, h), edge(p.clip_rect.max.x, w), edge(p.clip_rect.max.y, h)];
            for t in mesh.indices.chunks_exact(3) {
                self.triangle([0, 1, 2].map(|i| &mesh.vertices[t[i] as usize]), scale, clip, mesh.texture_id);
            }
        }
    }

    fn triangle(&mut self, v: [&egui::epaint::Vertex; 3], scale: f32, clip: [usize; 4], texture: egui::TextureId) {
        let tex = &self.textures[&texture];
        let [a, b, c] = v.map(|v| ((v.pos.x * scale) as f64, (v.pos.y * scale) as f64));
        let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        if area == 0.0 {
            return;
        }
        let low = |x: f64, y: f64, z: f64, min: usize| (x.min(y).min(z).floor().max(0.0) as usize).max(min);
        let high = |x: f64, y: f64, z: f64, max: usize| (x.max(y).max(z).ceil().max(0.0) as usize).min(max);
        // Regla de arriba a la izquierda: el borde que comparten dos triángulos se pinta una sola vez.
        let owns = |p: (f64, f64), q: (f64, f64)| {
            let (dx, dy) = if area > 0.0 { (q.0 - p.0, q.1 - p.1) } else { (p.0 - q.0, p.1 - q.1) };
            dy < 0.0 || (dy == 0.0 && dx > 0.0)
        };
        let inside = |k: f64, own: bool| k > 0.0 || (k == 0.0 && own);
        let own = [owns(b, c), owns(c, a), owns(a, b)];
        for y in low(a.1, b.1, c.1, clip[1])..high(a.1, b.1, c.1, clip[3]) {
            for x in low(a.0, b.0, c.0, clip[0])..high(a.0, b.0, c.0, clip[2]) {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let ka = ((b.0 - px) * (c.1 - py) - (b.1 - py) * (c.0 - px)) / area;
                let kb = ((c.0 - px) * (a.1 - py) - (c.1 - py) * (a.0 - px)) / area;
                let kc = ((a.0 - px) * (b.1 - py) - (a.1 - py) * (b.0 - px)) / area;
                if !(inside(ka, own[0]) && inside(kb, own[1]) && inside(kc, own[2])) {
                    continue;
                }
                let mix = |f: fn(&egui::epaint::Vertex) -> f32| f(v[0]) * ka as f32 + f(v[1]) * kb as f32 + f(v[2]) * kc as f32;
                let (u, w) = (mix(|v| v.uv.x) * tex.size[0] as f32 - 0.5, mix(|v| v.uv.y) * tex.size[1] as f32 - 0.5);
                let color = [mix(|v| v.color.r() as f32), mix(|v| v.color.g() as f32), mix(|v| v.color.b() as f32), mix(|v| v.color.a() as f32)];
                let texel = |x: f32, y: f32| tex.pixels[y.clamp(0.0, tex.size[1] as f32 - 1.0) as usize * tex.size[0] + x.clamp(0.0, tex.size[0] as f32 - 1.0) as usize].to_array();
                let (u0, w0) = (u.floor(), w.floor());
                let (fu, fw) = (u - u0, w - w0);
                let corners = [texel(u0, w0), texel(u0 + 1.0, w0), texel(u0, w0 + 1.0), texel(u0 + 1.0, w0 + 1.0)];
                let weight = [(1.0 - fu) * (1.0 - fw), fu * (1.0 - fw), (1.0 - fu) * fw, fu * fw];
                let src: [f32; 4] = std::array::from_fn(|i| corners.iter().zip(weight).map(|(c, k)| c[i] as f32 * k).sum::<f32>() * color[i] / 255.0);
                let dst = &mut self.pixels[y * self.size[0] + x];
                *dst = std::array::from_fn(|i| src[i] + dst[i] * (1.0 - src[3] / 255.0));
            }
        }
    }

    fn save(&self, path: &str) {
        let [w, h] = self.size;
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        ppm.extend(self.pixels.iter().flat_map(|p| [p[0], p[1], p[2]].map(|v| v.round().clamp(0.0, 255.0) as u8)));
        std::fs::write(path, ppm).unwrap();
    }
}

/// Pantallas para la web, en `target/web-<idioma>-<vista>.ppm` a 4032×2520, con un equipo de ejemplo.
/// `cargo test -- --ignored web_shots`
#[test]
#[ignore]
fn web_shots() {
    use crate::i18n::Language;
    const SCALE: f32 = 3.0;
    let size = vec2(1344.0, 840.0);
    for (lang, language) in [("es", Language::Spanish), ("en", Language::English)] {
        for (name, tab) in [("mix", Tab::Mix), ("eq", Tab::Channel(Channel::Media)), ("mic", Tab::Mic)] {
            // Aquí no se hace clic en nada, así que el puerto de siempre solo se lee en pantalla.
            let mut h = Harness::new(size, |s| {
                (s.language, s.theme, s.api_port, s.master_volume) = (language, Theme::Dark, 7878, 0.8);
                for (ch, v) in [(Channel::Game, 0.72), (Channel::Chat, 0.9), (Channel::Media, 0.45), (Channel::Aux, 0.6)] {
                    s.channel_mut(ch).volume = v;
                }
                s.apply_preset(crate::config::EqTarget::Channel(Channel::Game), "Pasos (FPS)");
                s.apply_preset(crate::config::EqTarget::Channel(Channel::Chat), "Agudos+");
                s.apply_preset(crate::config::EqTarget::Channel(Channel::Aux), "Nocturno");
                s.apply_preset(crate::config::EqTarget::Mic, "Voz clara");
                (s.mic.enabled, s.mic.noise_suppression, s.mic.vad_gate, s.mic.volume) = (true, true, true, 0.85);
            });
            crate::i18n::set(language);
            let sh = h.app.shared.clone();
            let virtual_name = |ch: Channel| format!("Rust Sonar - {} (VB-Audio)", ch.label());
            let mut outputs = vec![dev("hs", tr!("Auriculares (USB Audio)", "Headphones (USB Audio)"))];
            outputs.extend(Channel::ALL.map(|ch| dev(&format!("v{}", ch.index()), &virtual_name(ch))));
            outputs.push(dev("vmic", tr!("Rust Sonar - Envío (VB-Audio)", "Rust Sonar - Send (VB-Audio)")));
            *sh.devices.write() = crate::state::Devices { outputs, inputs: vec![dev("mic", tr!("Micrófono (USB Audio)", "Microphone (USB Audio)"))] };
            sh.update(|s| {
                for ch in Channel::ALL {
                    s.channel_mut(ch).device = Some(format!("v{}", ch.index()));
                }
                s.output_device = Some("hs".into());
                s.mic.input_device = Some("mic".into());
                s.mic.output_device = Some("vmic".into());
                let eq = &mut s.channel_mut(Channel::Media).eq;
                for (band, g) in eq.bands.iter_mut().zip([5.5, 5.0, 2.5, -1.0, -3.0, -2.5, 0.5, 3.5, 5.0, 4.0]) {
                    band.gain_db = g;
                }
            });
            *sh.active_output.write() = Some("hs".into());
            *sh.active_mic.write() = Some("mic".into());
            sh.status.write().output = tr!("Sonando en: Auriculares (USB Audio)", "Playing on: Headphones (USB Audio)").into();
            *sh.apps.write() = [("Minecraft", Channel::Game), ("Discord", Channel::Chat), ("Spotify", Channel::Media), ("Chrome", Channel::Aux)]
                .map(|(name, channel)| crate::state::AppInfo { pid: 1 + channel.index() as u32, name: name.into(), channel, peak: 0.3, error: None, via_device: true, direct: false, stuck: false })
                .into();
            for (m, v) in sh.meters.channels.iter().zip([0.34, 0.2, 0.13, 0.03]) {
                m.store(v);
            }
            for (m, v) in [(&sh.meters.master, 0.4), (&sh.meters.mic_in, 0.3), (&sh.meters.mic_out, 0.22), (&sh.meters.mic_vad, 0.94)] {
                m.store(v);
            }
            h.app.tab = tab;
            let mut raster = Raster { textures: Default::default(), size: [(size.x * SCALE) as usize, (size.y * SCALE) as usize], pixels: vec![] };
            // Varios frames para que las animaciones queden quietas.
            for i in 0..60 {
                let viewport = egui::ViewportInfo { native_pixels_per_point: Some(SCALE), ..Default::default() };
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    viewports: std::iter::once((egui::ViewportId::ROOT, viewport)).collect(),
                    max_texture_side: Some(8192),
                    time: Some(i as f64 / 30.0),
                    ..Default::default()
                };
                let app = &mut h.app;
                let out = h.ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest()));
                raster.upload(out.textures_delta);
                if i == 59 {
                    raster.draw(&h.ctx.tessellate(out.shapes, out.pixels_per_point), SCALE);
                }
            }
            raster.save(&format!("target/web-{lang}-{name}.ppm"));
        }
    }
}
