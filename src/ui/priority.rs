//! Listas de prioridad de dispositivos: el editor (Ajustes y pestaña de cada canal) y el desplegable
//! que elige la primera opción.

use super::icons;
use super::theme::{self, *};
use super::widgets::{self, card, icon_button, section_header};
use super::{SonarApp, View};
use crate::config::{Channel, PriorityList, Settings};
use crate::priority;
use crate::state::DeviceInfo;
use crate::virtual_devices as vdev;
use eframe::egui::{self, Align, CornerRadius, Layout, Margin, RichText, Ui};

fn automatic() -> &'static str {
    tr!("Automático", "Automatic")
}

/// Nombre corto para sitios estrechos. Windows llama «Altavoces (…)» a casi todo: lo que distingue
/// a uno de otro está entre paréntesis.
fn short_name(name: &str) -> &str {
    const GENERIC: [&str; 12] =
        ["altavoces", "auriculares", "auriculares con micrófono", "cascos", "micrófono", "línea", "speakers", "headphones", "headset", "headset earphone", "microphone", "line"];
    let Some((kind, rest)) = name.split_once(" (") else { return name };
    let Some(model) = rest.strip_suffix(')').filter(|m| !m.trim().is_empty()) else { return name };
    if !GENERIC.contains(&kind.trim().to_lowercase().as_str()) {
        return kind;
    }
    // «2- VSG…»: el número lo pone Windows al cambiar de puerto.
    match model.split_once("- ") {
        Some((n, m)) if !m.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => m,
        _ => model,
    }
}

impl SonarApp {
    /// Selector de salida de la tira de un canal: con las salidas unidas cambia la de todos;
    /// separadas, solo la suya.
    pub(super) fn strip_output_combo(&mut self, ui: &mut Ui, s: &mut Settings, ch: Channel, width: f32) {
        let own = (!s.outputs_linked()).then_some(ch);
        let base = PriorityList::Output;
        // El canal sin salida propia enseña la general, que es por donde suena.
        let list = own.map(PriorityList::Channel).filter(|l| !s.priority(*l).is_empty()).unwrap_or(base);
        let (devices, active) = self.candidates(s, list);
        let ids: Vec<String> = s.priority(list).into_iter().flatten().collect();
        let first = s.priority(list).into_iter().next().flatten();
        let wanted = first.as_ref().and_then(|id| priority::find(id, &devices, &ids, &s.device_names));
        let using = devices.iter().find(|d| Some(&d.id) == active.as_ref());
        // Con el elegido desconectado se enseña el que suena de verdad.
        let (name, missing) = match (&first, wanted, using) {
            (Some(_), Some(d), _) => (d.name.clone(), false),
            (Some(_), None, Some(d)) => (d.name.clone(), true),
            (Some(id), None, None) => (s.device_names.get(id).cloned().unwrap_or_else(|| tr!("(no disponible)", "(not available)").into()), true),
            (None, _, Some(d)) => (d.name.clone(), false),
            (None, _, None) => (automatic().to_string(), false),
        };
        // Con una de reserva sonando no hay nada que arreglar: se avisa solo si no suena ninguna. Sin
        // icono normalmente: en una tira estrecha se comería el nombre.
        let silent = missing && using.is_none();
        let shown = if silent { format!("{}  {}", icons::WARNING, short_name(&name)) } else { short_name(&name).to_string() };
        let mut tip = name.clone();
        if missing {
            let id = first.as_ref().expect("falta uno elegido");
            let lost = s.device_names.get(id).map_or(tr!("El dispositivo elegido", "The chosen device"), |n| n);
            tip.push_str(&trf!("\n«{lost}» no está conectado", "\n“{lost}” isn't connected"));
        }
        tip.push_str(match own {
            None => tr!("\nSalidas unidas: al cambiarla cambian todos los canales", "\nLinked outputs: changing it changes every channel"),
            Some(_) if list == base => tr!("\nVa por la salida general", "\nUses the general output"),
            Some(_) => tr!("\nSalida propia de este canal", "\nThis channel's own output"),
        });
        // De dónde sale el audio de la tira (antes ocupaba esta línea).
        let source = s.channel(ch).device.as_ref().and_then(|id| self.shared.devices.read().outputs.iter().find(|d| &d.id == id).map(|d| d.name.clone()));
        match source {
            Some(name) => tip.push_str(&trf!("\nEn Windows: {name}", "\nIn Windows: {name}")),
            None => tip.push_str(tr!("\nSin dispositivo virtual: se captura cada app", "\nNo virtual device: each app is captured separately")),
        }

        // Marcado en la lista sale el que suena: con el elegido desconectado, el de reserva.
        let current = match using {
            _ if list == base && own.is_some() => None,
            Some(d) if first.is_none() || (missing && s.auto_switch) => Some(d.id.clone()),
            _ => first,
        };
        let mut value = current.clone();
        let general = own.map(|_| {
            let id = self.shared.active_output.read().clone().or(s.output_device.clone());
            let name = self.shared.devices.read().outputs.iter().find(|d| Some(&d.id) == id.as_ref()).map(|d| d.name.clone());
            name.map_or(tr!("Salida general", "General output").to_string(), |n| trf!("Salida general · {}", "General output · {}", short_name(&n)))
        });
        egui::ComboBox::from_id_salt(("strip_output", ch.index()))
            .selected_text(RichText::new(shown).size(12.5).color(if silent { pal().warn } else { pal().text }))
            .width(width)
            .truncate()
            .show_ui(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                if let Some(general) = &general {
                    ui.selectable_value(&mut value, None, general.as_str());
                }
                for d in &devices {
                    ui.selectable_value(&mut value, Some(d.id.clone()), &d.name);
                }
            })
            .response
            .on_hover_text(tip);
        if value != current {
            s.choose_channel_output(ch, value, &devices);
        }
    }

    /// Dispositivos conectados que valen para una lista y el que está en uso.
    fn candidates(&self, s: &Settings, list: PriorityList) -> (Vec<DeviceInfo>, Option<String>) {
        let d = self.shared.devices.read().clone();
        let (forbidden, all, active) = match list {
            PriorityList::Mic => (vdev::virtual_mic_input(s, &d.outputs, &d.inputs).into_iter().collect(), d.inputs, self.shared.active_mic.read().clone()),
            PriorityList::Output => (s.virtual_device_ids(), d.outputs, self.shared.active_output.read().clone()),
            PriorityList::Channel(ch) => (s.virtual_device_ids(), d.outputs, self.shared.channel_output.read()[ch.index()].clone()),
        };
        (all.into_iter().filter(|d| !forbidden.contains(&d.id)).collect(), active)
    }

    /// Desplegable de la salida o el micro: elige la primera opción de su lista. Si ahora mismo se usa
    /// una de reserva, enseña esa.
    pub(super) fn preferred_combo(&mut self, ui: &mut Ui, s: &mut Settings, list: PriorityList, icon: &str, width: f32) {
        let (devices, active) = self.candidates(s, list);
        let order = s.priority(list);
        let ids: Vec<String> = order.iter().flatten().cloned().collect();
        let first = order.first().cloned().flatten();
        let mut current = first.clone();
        let (name, tip) = match &first {
            // Sin nada elegido se enseña el que se está usando, no cómo se ha llegado a él.
            None => match devices.iter().find(|d| Some(&d.id) == active.as_ref()) {
                Some(d) => {
                    current = Some(d.id.clone());
                    (d.name.clone(), None)
                }
                None => (automatic().to_string(), None),
            },
            Some(id) => match priority::find(id, &devices, &ids, &s.device_names) {
                Some(d) => (d.name.clone(), None),
                None => {
                    let missing = s.device_names.get(id).cloned().unwrap_or_else(|| tr!("(no disponible)", "(not available)").into());
                    let mut tip = trf!("«{missing}» no está conectado", "“{missing}” isn't connected");
                    if s.auto_switch {
                        tip.push_str(tr!(
                            ". Al reconectarlo se vuelve a él; si ya no lo usas, quítalo en Ajustes → Prioridad de dispositivos",
                            ". It'll be used again once it's back; if you no longer use it, remove it in Settings → Device priority"
                        ));
                    }
                    match devices.iter().find(|d| Some(&d.id) == active.as_ref()) {
                        Some(d) => {
                            if s.auto_switch {
                                current = Some(d.id.clone());
                            }
                            (trf!("Reserva: {}", "Fallback: {}", d.name), Some(tip))
                        }
                        None => (trf!("{missing} (desconectado)", "{missing} (disconnected)"), Some(tip)),
                    }
                }
            },
        };
        let mut value = current.clone();
        let r = egui::ComboBox::from_id_salt(("preferred", list.key()))
            .selected_text(RichText::new(format!("{icon}  {name}")).color(pal().text))
            .width(width)
            .truncate()
            .show_ui(ui, |ui| {
                for d in &devices {
                    ui.selectable_value(&mut value, Some(d.id.clone()), &d.name);
                }
                ui.separator();
                if ui.button(format!("{}  {}", icons::PRIORITY, tr!("Ordenar por prioridad…", "Set the priority order…"))).clicked() {
                    self.view = View::Settings;
                    self.show_priority = true;
                    ui.close();
                }
            });
        if let Some(tip) = tip {
            r.response.on_hover_text(tip);
        }
        if value != current {
            s.choose(list, value, &devices);
        }
    }

    /// La lista ordenada, con botones para mover, quitar y añadir.
    pub(super) fn priority_editor(&mut self, ui: &mut Ui, s: &mut Settings, list: PriorityList) {
        let (devices, active) = self.candidates(s, list);
        let mut order = s.priority(list);
        let ids: Vec<String> = order.iter().flatten().cloned().collect();
        let before = order.clone();
        let mut action: Option<(usize, isize)> = None;
        for (i, id) in order.iter().enumerate() {
            let found = id.as_ref().and_then(|id| priority::find(id, &devices, &ids, &s.device_names));
            let name = match (id, found) {
                (None, _) => automatic().to_string(),
                (_, Some(d)) => d.name.clone(),
                (Some(id), None) => s.device_names.get(id).cloned().unwrap_or_else(|| tr!("Dispositivo desconocido", "Unknown device").into()),
            };
            // Con «Automático» en uso, el activo no es ninguno de los de la lista.
            let in_use = match found {
                Some(d) => Some(&d.id) == active.as_ref(),
                None => id.is_none() && active.as_ref().is_some_and(|a| !ids.contains(a)),
            };
            let row = egui::Frame::new().fill(pal().well).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(10, 5));
            row.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    widgets::badge_icon(ui, &(i + 1).to_string(), if in_use { pal().ok } else { pal().text_2 }, 22.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        // «Automático» solo no se puede quitar: es no tener lista.
                        ui.add_enabled_ui(id.is_some() || order.len() > 1, |ui| {
                            if icon_button(ui, icons::CLOSE, tr!("Quitar de la lista", "Remove from the list"), false, pal().danger).clicked() {
                                action = Some((i, 0));
                            }
                        });
                        ui.add_enabled_ui(i + 1 < order.len(), |ui| {
                            if icon_button(ui, icons::DOWN, tr!("Menos prioridad", "Lower priority"), false, pal().accent).clicked() {
                                action = Some((i, 1));
                            }
                        });
                        ui.add_enabled_ui(i > 0, |ui| {
                            if icon_button(ui, icons::UP, tr!("Más prioridad", "Higher priority"), false, pal().accent).clicked() {
                                action = Some((i, -1));
                            }
                        });
                        ui.add_space(6.0);
                        if in_use {
                            widgets::pill(ui, tr!("En uso", "In use"), pal().ok);
                        } else if id.is_some() && found.is_none() {
                            widgets::pill(ui, tr!("Desconectado", "Disconnected"), pal().text_3);
                        }
                        ui.add_space(6.0);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let color = if id.is_none() || found.is_some() { pal().text } else { pal().text_3 };
                            widgets::truncated(ui, RichText::new(&name).font(theme::medium(13.0)).color(color)).on_hover_text(&name);
                        });
                    });
                });
            });
        }
        match action {
            Some((i, 0)) => {
                order.remove(i);
            }
            Some((i, by)) => priority::shift(&mut order, i, by),
            None => {}
        }
        let listed = |d: &&DeviceInfo| ids.iter().any(|id| priority::find(id, &devices, &ids, &s.device_names).is_some_and(|f| f.id == d.id));
        let free: Vec<&DeviceInfo> = devices.iter().filter(|d| !listed(d)).collect();
        ui.add_enabled_ui(!free.is_empty() && order.len() < 16, |ui| {
            let label = if free.is_empty() { tr!("No hay más dispositivos conectados", "No more connected devices") } else { tr!("Añadir dispositivo", "Add device") };
            egui::ComboBox::from_id_salt(("add", list.key()))
                .selected_text(RichText::new(format!("{}  {label}", icons::PLUS)).color(pal().text_2))
                .width(ui.available_width().min(260.0))
                .truncate()
                .show_ui(ui, |ui| {
                    for d in &free {
                        if ui.selectable_label(false, &d.name).clicked() {
                            // Solo «Automático» es no haber elegido nada: el primero que
                            // se añade pasa a ser el preferido.
                            if order == [None] {
                                order.clear();
                            }
                            order.push(Some(d.id.clone()));
                        }
                    }
                });
        });
        if order != before {
            s.set_priority(list, order);
        }
    }

    /// Ajustes → Prioridad de dispositivos.
    pub(super) fn priority_card(&mut self, ui: &mut Ui, s: &mut Settings) {
        let r = card(ui, None, false, |ui| {
            section_header(
                ui,
                icons::PRIORITY,
                tr!("Prioridad de dispositivos", "Device priority"),
                Some(tr!(
                    "Se usa el primero que esté conectado. Si se desconecta, salta al siguiente; al volver, regresa a él",
                    "The first connected one is used. If it's unplugged, the next one takes over; when it's back, so is the sound"
                )),
            );
            let gap = 16.0;
            let wide = ui.available_width() >= 760.0;
            let col = if wide { (ui.available_width() - gap) / 2.0 } else { ui.available_width() };
            let mut column = |ui: &mut Ui, title: &str, list: PriorityList| {
                ui.vertical(|ui| {
                    ui.set_width(col);
                    widgets::caption(ui, title);
                    self.priority_editor(ui, s, list);
                    if list == PriorityList::Mic && !s.hidden_devices.is_empty() {
                        ui.label(
                            RichText::new(tr!(
                                "¿Falta un micro? Puede estar oculto: usa «Mostrar los ocultos» arriba, añádelo y vuelve a ordenar",
                                "Missing a mic? It may be hidden: use “Show hidden” above, add it, then tidy up again"
                            ))
                            .size(12.0)
                            .color(pal().text_3),
                        );
                    }
                });
            };
            let titles = [(tr!("Salida (auriculares)", "Output (headphones)"), PriorityList::Output), (tr!("Micrófono", "Microphone"), PriorityList::Mic)];
            if wide {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    titles.iter().for_each(|(t, l)| column(ui, t, *l));
                });
            } else {
                for (t, l) in titles {
                    column(ui, t, l);
                    ui.add_space(10.0);
                }
            }
            ui.add_space(6.0);
            widgets::toggle_row(
                ui,
                &mut s.auto_switch,
                tr!("Cambiar de dispositivo automáticamente", "Switch devices automatically"),
                tr!("Si desconectas el que usas, pasa a otro que esté conectado aunque no esté en la lista, y vuelve al tuyo cuando lo reconectas", "If you unplug the one you're using, another connected one takes over even if it isn't on the list, and yours comes back when you reconnect it"),
            );
            ui.add_space(6.0);
            widgets::toggle_row(
                ui,
                &mut s.use_new_devices,
                tr!("Pasar a lo que conectes", "Switch to what you plug in"),
                tr!("Al conectar unos auriculares o un micro se usan al momento. Los que ya están en la lista respetan su orden; los mandos, monitores y webcams no cuentan", "Headphones or a mic are used as soon as you plug them in. Those already on the list keep their order; controllers, monitors and webcams don't count"),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(tr!("Cada canal puede tener además su propia salida: separa las salidas en la tira Master del mezclador", "Each channel can also have its own output: unlink the outputs in the mixer's Master strip"))
                    .size(12.0)
                    .color(pal().text_3),
            );
        });
        if std::mem::take(&mut self.show_priority) {
            ui.scroll_to_rect(r.response.rect, Some(Align::Center));
        }
    }

    /// Pestaña de un canal → salida propia.
    pub(super) fn channel_output_card(&mut self, ui: &mut Ui, s: &mut Settings, ch: Channel) {
        let list = PriorityList::Channel(ch);
        let own = !s.priority(list).is_empty();
        let r = card(ui, None, false, |ui| {
            let sub = if own {
                tr!(
                    "Suena por el primero que esté conectado; sin ninguno, por la salida general",
                    "Plays on the first connected one; if there's none, on the general output"
                )
            } else {
                tr!(
                    "Ahora va por la salida general. Añade un dispositivo para que este canal suene por otro lado (p. ej. la música por los altavoces)",
                    "It currently uses the general output. Add a device to play this channel somewhere else (e.g. music on your speakers)"
                )
            };
            section_header(ui, icons::PRIORITY, tr!("Salida de este canal", "This channel's output"), Some(sub));
            self.priority_editor(ui, s, list);
        });
        if std::mem::take(&mut self.show_channel_output) {
            ui.scroll_to_rect(r.response.rect, Some(Align::Center));
        }
    }

    /// Por dónde suena un canal ahora mismo, en su cabecera; el botón lleva a su lista.
    pub(super) fn channel_output_row(&mut self, ui: &mut Ui, s: &Settings, ch: Channel) {
        let list = PriorityList::Channel(ch);
        let (devices, active) = self.candidates(s, list);
        let name = match (active.and_then(|id| devices.into_iter().find(|d| d.id == id)), s.priority(list).is_empty()) {
            (Some(d), _) => d.name,
            (None, true) => tr!("la salida general", "the general output").to_string(),
            (None, false) => tr!("la salida general (la suya no está en uso ahora)", "the general output (its own isn't in use right now)").to_string(),
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(icons::HEADPHONES).font(theme::icon(14.0)).color(pal().text_3));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::secondary_button(ui, icons::PRIORITY, tr!("Cambiar", "Change"), true).clicked() {
                    self.show_channel_output = true;
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    widgets::truncated(ui, RichText::new(trf!("Suena por {name}", "Plays on {name}")).size(12.5).color(pal().text_2));
                });
            });
        });
    }
}

/// Botón de la tira Master: salidas unidas (cambiar una las cambia todas) o cada canal la suya.
pub(super) fn link_button(ui: &mut Ui, s: &mut Settings, width: f32) {
    let linked = s.outputs_linked();
    let (icon, label, tip) = if linked {
        (
            icons::LINK,
            if width >= 160.0 { tr!("Salidas unidas", "Outputs linked") } else { tr!("Unidas", "Linked") },
            tr!("Todos los canales suenan por la misma salida: si cambias una, cambian todas.\nPulsa para elegir una distinta en cada canal", "Every channel plays on the same output: change one and they all change.\nClick to pick a different one per channel"),
        )
    } else {
        (
            icons::UNLINK,
            if width >= 160.0 { tr!("Salidas separadas", "Outputs split") } else { tr!("Separadas", "Split") },
            tr!("Cada canal tiene su propia salida.\nPulsa para que todos vuelvan a la general; si las separas otra vez, recuperan la suya", "Each channel has its own output.\nClick to send them all back to the general one; split them again and they get theirs back"),
        )
    };
    let text = RichText::new(format!("{icon}  {label}")).size(12.5).color(if linked { pal().text } else { pal().text_2 });
    let button = egui::Button::new(text).truncate().min_size(egui::vec2(width, 32.0));
    if ui.add_sized([width, 32.0], button).on_hover_text(tip).clicked() {
        s.link_outputs(!linked);
    }
}

#[cfg(test)]
mod tests {
    use super::short_name;

    #[test]
    fn short_names_tell_devices_apart() {
        for (full, short) in [
            ("Altavoces (2- VSG Singularity Gaming Headset)", "VSG Singularity Gaming Headset"),
            ("Altavoces (High Definition Audio Device)", "High Definition Audio Device"),
            ("Altavoces (Realtek(R) Audio)", "Realtek(R) Audio"),
            ("LG ULTRAGEAR (NVIDIA High Definition Audio)", "LG ULTRAGEAR"),
            ("Micrófono (Blue Yeti)", "Blue Yeti"),
            ("Altavoces", "Altavoces"),
            ("Altavoces ()", "Altavoces ()"),
            ("Speakers (USB- C)", "USB- C"),
            ("", ""),
        ] {
            assert_eq!(short_name(full), short);
        }
    }
}
