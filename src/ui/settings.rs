//! Vista Ajustes: dispositivos virtuales, aplicaciones, generales y API.

use super::SonarApp;
use super::icons;
use super::theme::{self, *};
use super::widgets::{self, card, primary_button, secondary_button, section_header};
use crate::config::{Channel, HotkeyAction, MuteTarget, OverlayCorner, Settings};
use crate::hotkeys;
use crate::state::DeviceInfo;
use crate::virtual_devices::{self as vdev, Role};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, Ui};
use std::time::{Duration, Instant};

impl SonarApp {
    pub(super) fn settings_view(&mut self, ui: &mut Ui, s: &mut Settings) {
        let remote_first = super::remote_capture();
        if remote_first {
            self.remote_card(ui, s);
            ui.add_space(16.0);
        }
        self.virtual_devices_card(ui, s);
        ui.add_space(16.0);
        self.priority_card(ui, s);
        ui.add_space(16.0);
        self.apps_card(ui, s);
        ui.add_space(16.0);
        self.hotkeys_card(ui, s);
        ui.add_space(16.0);
        appearance_card(ui, s);
        ui.add_space(16.0);
        self.general_card(ui, s);
        ui.add_space(16.0);
        api_card(ui, s);
        ui.add_space(16.0);
        if !remote_first {
            self.remote_card(ui, s);
            ui.add_space(16.0);
        }
        self.uninstall_card(ui);
    }

    /// Desinstalar todo: Rust Sonar, su configuración y los drivers de VB-Audio que instaló.
    fn uninstall_card(&mut self, ui: &mut Ui) {
        card(ui, Some(pal().danger), false, |ui| {
            section_header(
                ui,
                icons::TRASH,
                tr!("Desinstalar", "Uninstall"),
                Some(tr!(
                    "Quita Rust Sonar y todos los drivers que instaló, sin dejar rastro: al volver a instalarlo empieza de cero",
                    "Removes Rust Sonar and every driver it installed, leaving no trace: reinstalling it starts from scratch"
                )),
            );
            let names: Vec<&str> = crate::uninstall::DRIVERS.iter().map(|d| d.name).collect();
            if !self.confirm_uninstall {
                if widgets::danger_button(ui, icons::TRASH, tr!("Desinstalar…", "Uninstall…")).clicked() {
                    self.confirm_uninstall = true;
                    *self.uninstall_msg.lock() = None;
                }
            } else {
                widgets::notice(
                    ui,
                    icons::WARNING,
                    pal().warn,
                    &trf!(
                        "Se quitarán los drivers {} (con sus dispositivos, programas y archivos), Rust Sonar y su configuración. \
                         Los dispositivos de Windows vuelven a como estaban. Si usas Voicemeeter o VB-CABLE con otros programas, \
                         dejarán de funcionar. Pedirá permisos de administrador y, al terminar, conviene reiniciar.",
                        "This removes the {} drivers (with their devices, programs and files), Rust Sonar and its settings. \
                         Windows' devices go back to how they were. If you use Voicemeeter or VB-CABLE with other programs, \
                         they'll stop working. It asks for administrator rights and a restart is recommended afterwards.",
                        names.join(", ")
                    ),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if widgets::danger_button(ui, icons::TRASH, tr!("Sí, desinstalar todo", "Yes, uninstall everything")).clicked() {
                        self.confirm_uninstall = false;
                        let msg = self.uninstall_msg.clone();
                        *msg.lock() = Some((true, tr!("Esperando el permiso de administrador…", "Waiting for administrator permission…").into()));
                        // El aviso de Windows bloquea hasta que se responde: fuera del hilo de la ventana.
                        std::thread::spawn(move || {
                            let _com = crate::audio::wasapi::ComGuard::init();
                            *msg.lock() = Some(match crate::uninstall::launch() {
                                Ok(()) => (true, tr!("Desinstalando: sigue en la ventana nueva. Esta se cerrará sola.", "Uninstalling: follow it in the new window. This one will close by itself.").into()),
                                Err(e) => (false, format!("{e:#}")),
                            });
                        });
                    }
                    if secondary_button(ui, icons::CLOSE, tr!("Cancelar", "Cancel"), true).clicked() {
                        self.confirm_uninstall = false;
                    }
                });
            }
            if let Some((ok, msg)) = self.uninstall_msg.lock().clone() {
                ui.add_space(8.0);
                let (icon, color) = if ok { (icons::INFO, pal().accent) } else { (icons::WARNING, pal().danger) };
                widgets::notice(ui, icon, color, &msg);
            }
        });
    }

    fn virtual_devices_card(&mut self, ui: &mut Ui, s: &mut Settings) {
        let devices = self.shared.devices.read().clone();
        let cables: Vec<DeviceInfo> = devices.outputs.iter().filter(|d| vdev::is_virtual_cable(&d.name)).cloned().collect();
        // Lo que se ofrece en los desplegables: solo virtuales, o todos si se pide.
        let choices = if self.show_all_devices { devices.outputs.clone() } else { cables.clone() };

        card(ui, Some(pal().accent), false, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icons::VIRTUAL_DEVICES).font(theme::icon(18.0)).color(pal().text_2));
                ui.label(RichText::new(tr!("Dispositivos virtuales", "Virtual devices")).font(semibold(15.0)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (text, color) = match cables.len() {
                        0 => (tr!("Ningún dispositivo virtual", "No virtual devices").to_string(), pal().warn),
                        n if n < 5 => (trf!("{n} de 5 dispositivos virtuales", "{n} of 5 virtual devices"), pal().warn),
                        n => (trf!("{n} dispositivos virtuales", "{n} virtual devices"), pal().ok),
                    };
                    widgets::pill(ui, &text, color);
                });
            });
            ui.label(
                RichText::new(
                    tr!(
                        "Cada canal tiene su propia salida en Windows. Las apps suenan en ella, Rust Sonar la captura, \
                         la mezcla y la envía a tus auriculares. Al mover una app de canal, Windows cambia su salida. \
                         El volumen de cada canal es el de su dispositivo en Windows.",
                        "Each channel has its own output in Windows. Apps play into it, Rust Sonar captures it, \
                         mixes it and sends it to your headphones. Moving an app to another channel changes its \
                         output in Windows. Each channel's volume is its device's volume in Windows."
                    ),
                )
                .size(12.5)
                .color(pal().text_3),
            );
            ui.add_space(10.0);

            egui::Grid::new("vdev").num_columns(3).spacing([16.0, 8.0]).show(ui, |ui| {
                for role in Role::ALL {
                    let (icon, color) = match role {
                        Role::Channel(ch) => (theme::channel_icon(ch), channel_color(ch)),
                        Role::Mic => (icons::MICROPHONE, pal().mic),
                    };
                    ui.horizontal(|ui| {
                        widgets::badge_icon(ui, icon, color, 26.0);
                        ui.allocate_ui_with_layout(egui::vec2(96.0, 22.0), Layout::left_to_right(Align::Center), |ui| {
                            ui.label(RichText::new(role.label()).font(medium(13.5)));
                        });
                    });
                    let mut value = role.get(s);
                    widgets::device_combo(ui, &format!("vdev_{}", role.label()), icons::PLUG, &mut value, &choices, tr!("Sin asignar", "Unassigned"), 320.0);
                    let assigned = value.is_some();
                    role.set(s, value);
                    let hint = match role {
                        Role::Channel(_) if assigned => tr!("Windows enruta aquí sus apps", "Windows routes its apps here").to_string(),
                        Role::Channel(_) => tr!("Captura por aplicación", "Per-app capture").to_string(),
                        Role::Mic => match vdev::virtual_mic_input(s, &devices.outputs, &devices.inputs)
                            .and_then(|id| devices.inputs.iter().find(|d| d.id == id))
                        {
                            Some(input) => trf!("Las apps lo ven como «{}»", "Apps see it as “{}”", input.name.split(" (").next().unwrap_or(&input.name)),
                            None => tr!("Sin micrófono virtual", "No virtual microphone").to_string(),
                        },
                    };
                    ui.label(RichText::new(hint).size(12.0).color(pal().text_3));
                    ui.end_row();
                }
            });

            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, icons::MAGIC, tr!("Configurar automáticamente", "Set up automatically"))
                    .on_hover_text(tr!("Asigna los dispositivos virtuales, elige tus auriculares y tu micro, y activa el micro virtual", "Assigns the virtual devices, picks your headphones and mic, and turns on the virtual mic"))
                    .clicked()
                {
                    self.run_auto_setup();
                }
                let any_assigned = Role::ALL.iter().any(|r| r.get(s).is_some());
                let tidy = secondary_button(ui, icons::TAG, tr!("Ordenar dispositivos de Windows", "Tidy up Windows devices"), any_assigned);
                if tidy
                    .on_hover_text(
                        tr!("Les pone «Rust Sonar - Juego», «- Chat»… y oculta el resto de dispositivos virtuales y micros: en Windows y Discord solo quedan tus salidas, tu micro y los de Rust Sonar. Pide permisos de administrador", "Names them “Rust Sonar - Game”, “- Chat”… and hides the other virtual devices and mics: Windows and Discord only show your outputs, your mic and Rust Sonar's. Asks for administrator rights"),
                    )
                    .clicked()
                {
                    let shared = self.shared.clone();
                    self.run_action(move || vdev::tidy_windows_devices(&shared));
                }
                if !s.hidden_devices.is_empty() {
                    let show = secondary_button(ui, icons::RESET, &trf!("Mostrar los ocultos ({})", "Show hidden ({})", s.hidden_devices.len()), true);
                    if show.on_hover_text(tr!("Vuelve a mostrar en Windows lo que ocultó «Ordenar dispositivos»", "Shows again in Windows what “Tidy up devices” hid")).clicked() {
                        let shared = self.shared.clone();
                        self.run_action(move || vdev::show_hidden_devices(&shared));
                    }
                }
                let reset = secondary_button(ui, icons::RESET, tr!("Restablecer salidas de apps", "Reset app outputs"), true);
                if reset.on_hover_text(tr!("Todas las apps vuelven a la salida predeterminada de Windows", "All apps go back to the Windows default output")).clicked() {
                    self.run_action(|| {
                        crate::audio::routing::clear_all_app_outputs()?;
                        Ok(tr!("Salidas de las apps restablecidas.", "App outputs reset.").into())
                    });
                }
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                widgets::badge_icon(ui, icons::SPEAKER_OFF, pal().text_2, 26.0);
                ui.allocate_ui_with_layout(egui::vec2(96.0, 22.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.label(RichText::new(tr!("Salida silenciosa", "Silent output")).font(medium(13.5)));
                });
                let headphones = self.shared.active_output.read().clone();
                let real: Vec<DeviceInfo> = devices
                    .outputs
                    .iter()
                    .filter(|d| !vdev::is_virtual_cable(&d.name) && Some(&d.id) != headphones.as_ref())
                    .cloned()
                    .collect();
                widgets::device_combo(ui, "sink_dev", icons::PLUG, &mut s.sink_device, &real, tr!("No usar", "Don't use"), 320.0);
                ui.add(egui::Label::new(RichText::new(tr!("Sin dispositivos virtuales: las apps suenan aquí (sin altavoces) y se capturan una a una", "Without virtual devices: apps play here (no speakers attached) and are captured one by one")).size(12.0).color(pal().text_3)).wrap());
            });
            ui.add_space(6.0);
            ui.checkbox(&mut self.show_all_devices, RichText::new(tr!("Mostrar todos los dispositivos en los desplegables", "Show every device in the drop-downs")).size(12.5).color(pal().text_2));

            for problem in s.virtual_device_problems() {
                ui.add_space(6.0);
                widgets::notice(ui, icons::WARNING, pal().danger, &problem);
            }

            ui.add_space(8.0);
            egui::CollapsingHeader::new(RichText::new(trf!("{}  ¿De dónde salen los dispositivos virtuales?", "{}  Where do the virtual devices come from?", icons::HELP)).color(pal().text_2))
                .id_salt("help_cables")
                .show(ui, |ui| {
                    for (n, text) in [
                        tr!("Rust Sonar no puede traer driver propio (Windows exige firma de Microsoft): usa dispositivos virtuales firmados y gratuitos de vb-audio.com.", "Rust Sonar can't ship its own driver (Windows requires a Microsoft signature): it uses free, signed virtual devices from vb-audio.com."),
                        tr!("Instala como administrador VB-CABLE (cable del micrófono), Hi-Fi Cable y Voicemeeter Potato (4 salidas de canal) y reinicia. Están descargados en la carpeta «instaladores» del proyecto.", "Install VB-CABLE (mic cable), Hi-Fi Cable and Voicemeeter Potato (4 channel outputs) as administrator and restart. The installer can set them up for you."),
                        tr!("Los de SteelSeries GG no sirven: solo existen con GG abierto, y entonces Rust Sonar se pone en pausa.", "SteelSeries GG's devices don't work: they only exist while GG is open, and then Rust Sonar pauses."),
                        tr!("Pulsa «Configurar automáticamente» y, si quieres, «Ordenar dispositivos de Windows» para que se llamen «Rust Sonar - Juego», «- Chat»… y desaparezcan los sobrantes.", "Press “Set up automatically” and, optionally, “Tidy up Windows devices” so they're named “Rust Sonar - Game”, “- Chat”… and the leftovers disappear."),
                    ]
                    .iter()
                    .enumerate()
                    {
                        ui.horizontal_wrapped(|ui| {
                            widgets::badge_icon(ui, &(n + 1).to_string(), pal().accent, 22.0);
                            ui.label(RichText::new(*text).color(pal().text_2));
                        });
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(trf!(
                            "{}  Son drivers firmados: funcionan sin modo de prueba y con anti-cheats como Vanguard.", "{}  They're signed drivers: they work without test mode and with anti-cheats like Vanguard.",
                            icons::SHIELD
                        ))
                        .size(12.0)
                        .color(pal().text_3),
                    );
                });
        });
    }

    fn apps_card(&mut self, ui: &mut Ui, s: &mut Settings) {
        let apps = self.shared.apps.read().clone();
        card(ui, None, false, |ui| {
            section_header(ui, icons::APP, tr!("Aplicaciones", "Apps"), Some(tr!("Apps que están reproduciendo audio ahora mismo", "Apps playing audio right now")));
            if apps.is_empty() {
                ui.label(RichText::new(tr!("Ninguna aplicación está sonando.", "No app is playing.")).color(pal().text_3));
                return;
            }
            egui::Grid::new("apps").striped(false).num_columns(5).spacing([18.0, 8.0]).show(ui, |ui| {
                for h in [tr!("Aplicación", "App"), tr!("Nivel", "Level"), tr!("Canal", "Channel"), tr!("Estado", "Status"), ""] {
                    widgets::caption(ui, h);
                }
                ui.end_row();
                for app in &apps {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(icons::APP).font(theme::icon(15.0)).color(pal().text_2));
                        ui.label(RichText::new(&app.name).font(medium(13.5)));
                        ui.label(RichText::new(format!("PID {}", app.pid)).size(11.5).color(pal().text_3));
                    });
                    let level = ((crate::dsp::lin_to_db(app.peak) + 60.0) / 60.0).clamp(0.0, 1.0);
                    widgets::hmeter(ui, level, 110.0, Some(channel_color(app.channel)));
                    let mut ch = s.route_for(&app.name);
                    egui::ComboBox::from_id_salt(("route", app.pid))
                        .selected_text(RichText::new(format!("{}  {}", theme::channel_icon(ch), ch.label())).color(channel_color(ch)))
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for c in Channel::ALL {
                                ui.selectable_value(&mut ch, c, format!("{}  {}", theme::channel_icon(c), c.label()));
                            }
                        });
                    if ch != s.route_for(&app.name) {
                        s.app_routes.insert(app.name.to_ascii_lowercase(), ch);
                    }
                    match &app.error {
                        Some(e) => widgets::pill(ui, tr!("Error", "Error"), pal().danger).on_hover_text(e),
                        None if app.stuck => widgets::pill(ui, tr!("En otro canal", "Wrong channel"), pal().warn).on_hover_text(tr!(
                            "Empezó a sonar antes de enrutarla y Windows no mueve un audio que ya suena. Pausa unos segundos o recarga en la app",
                            "It started playing before it was routed and Windows doesn't move audio that's already playing. Pause for a few seconds or reload in the app"
                        )),
                        None if app.via_device => widgets::pill(ui, tr!("Enrutada", "Routed"), pal().accent),
                        None if app.direct => widgets::pill(ui, tr!("Directa", "Direct"), pal().warn)
                            .on_hover_text(tr!("Suena directamente en tus auriculares, fuera del mezclador. Dale un dispositivo virtual a su canal para controlarla", "Plays straight to your headphones, outside the mixer. Give its channel a virtual device to control it")),
                        None => widgets::pill(ui, tr!("Capturando", "Capturing"), pal().ok),
                    };
                    if secondary_button(ui, icons::CLOSE, tr!("Ignorar", "Ignore"), true).on_hover_text(tr!("No capturar nunca esta app", "Never capture this app")).clicked() {
                        s.ignored_apps.insert(app.name.to_ascii_lowercase());
                    }
                    ui.end_row();
                }
            });
        });
    }
}

impl SonarApp {
    /// Empieza (Some) o termina (None) de grabar el atajo de una acción. Mientras se graba, el motor
    /// suelta los atajos registrados: si no, pulsar uno ya en uso silenciaría en vez de grabarse.
    fn set_capturing(&mut self, t: Option<HotkeyAction>, port: u16) {
        if self.capturing.is_some() != t.is_some() {
            super::client::pause_hotkeys(port, t.is_some());
        }
        self.capturing = t;
        self.capture_hint = None;
    }

    /// Lee la combinación pulsada mientras se graba un atajo.
    fn capture_keys(&mut self, ui: &Ui, s: &mut Settings) {
        let Some(target) = self.capturing else { return };
        // Si la ventana pierde el foco la pulsación ya no llegaría: se deja de grabar.
        if !ui.input(|i| i.focused) {
            self.set_capturing(None, s.api_port);
            return;
        }
        let mut result = None;
        ui.ctx().input_mut(|i| {
            for ev in &i.events {
                if let egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } = ev {
                    if *key == egui::Key::Escape {
                        result = Some(None);
                        break;
                    }
                    match hotkeys::from_egui(*key, *physical_key, *modifiers) {
                        hotkeys::Captured::Key(h) => {
                            result = Some(Some(h));
                            break;
                        }
                        hotkeys::Captured::NeedsModifier => {
                            self.capture_hint = Some(tr!("Con letras, números o flechas hace falta Ctrl o Alt", "Letters, numbers and arrows need Ctrl or Alt"));
                        }
                        hotkeys::Captured::Unsupported => {
                            self.capture_hint = Some(tr!("Esa tecla no se puede usar: prueba con letras, números, F1-F24 o Pausa", "That key can't be used: try letters, numbers, F1-F24 or Pause"));
                        }
                    }
                }
            }
            // Que la pulsación no active además botones u otros atajos de la ventana.
            i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)));
        });
        if let Some(r) = result {
            if let Some(h) = r {
                s.hotkeys.assign(target, Some(h));
            }
            self.set_capturing(None, s.api_port);
        }
    }

    fn hotkeys_card(&mut self, ui: &mut Ui, s: &mut Settings) {
        self.capture_keys(ui, s);
        let conflicts = self.shared.status.read().hotkey_conflicts.clone();
        card(ui, None, false, |ui| {
            section_header(
                ui,
                icons::KEYBOARD,
                tr!("Atajos de teclado", "Keyboard shortcuts"),
                Some(tr!("Silencian o cambian el volumen desde cualquier programa, también en juegos y con la ventana cerrada", "Mute or change the volume from any program, in games too and with the window closed")),
            );
            let actions: Vec<HotkeyAction> = HotkeyAction::all().filter(|a| s.streamer.enabled || !a.streamer_only()).collect();
            egui::Grid::new("hotkeys").num_columns(3).spacing([16.0, 8.0]).show(ui, |ui| {
                for t in actions {
                    let (icon, color) = match t {
                        HotkeyAction::Mute(MuteTarget::Mic) => (icons::MICROPHONE, pal().mic),
                        HotkeyAction::Mute(MuteTarget::Master) => (icons::HEADPHONES, pal().master),
                        HotkeyAction::Mute(MuteTarget::Channel(ch)) => (theme::channel_icon(ch), channel_color(ch)),
                        HotkeyAction::Mute(MuteTarget::Stream) => (icons::BROADCAST, pal().stream),
                        HotkeyAction::Volume { stream: false, up } => (if up { icons::SPEAKER_UP } else { icons::SPEAKER_DOWN }, pal().master),
                        HotkeyAction::Volume { stream: true, up } => (if up { icons::SPEAKER_UP } else { icons::SPEAKER_DOWN }, pal().stream),
                    };
                    ui.horizontal(|ui| {
                        widgets::badge_icon(ui, icon, color, 26.0);
                        ui.allocate_ui_with_layout(egui::vec2(190.0, 22.0), Layout::left_to_right(Align::Center), |ui| {
                            // Con el modo streamer, el Master es la mezcla personal.
                            let personal = s.streamer.enabled;
                            let text = match t {
                                HotkeyAction::Mute(MuteTarget::Mic) => tr!("Silenciar micrófono", "Mute microphone").to_string(),
                                HotkeyAction::Mute(MuteTarget::Master) if personal => tr!("Silenciar la mezcla personal", "Mute the personal mix").to_string(),
                                HotkeyAction::Mute(MuteTarget::Master) => tr!("Silenciar todas las salidas", "Mute all outputs").to_string(),
                                HotkeyAction::Mute(MuteTarget::Channel(ch)) => trf!("Silenciar {}", "Mute {}", ch.label()),
                                HotkeyAction::Mute(MuteTarget::Stream) => tr!("Silenciar la retransmisión", "Mute the stream").to_string(),
                                HotkeyAction::Volume { stream: false, up: false } if personal => tr!("Bajar volumen personal", "Personal volume down").to_string(),
                                HotkeyAction::Volume { stream: false, up: true } if personal => tr!("Subir volumen personal", "Personal volume up").to_string(),
                                HotkeyAction::Volume { stream: false, up: false } => tr!("Bajar volumen general", "Overall volume down").to_string(),
                                HotkeyAction::Volume { stream: false, up: true } => tr!("Subir volumen general", "Overall volume up").to_string(),
                                HotkeyAction::Volume { stream: true, up: false } => tr!("Bajar volumen de retransmisión", "Stream volume down").to_string(),
                                HotkeyAction::Volume { stream: true, up: true } => tr!("Subir volumen de retransmisión", "Stream volume up").to_string(),
                            };
                            ui.label(RichText::new(text).font(medium(13.5)));
                        });
                    });

                    let recording = self.capturing == Some(t);
                    let current = s.hotkeys.get(t).cloned();
                    ui.horizontal(|ui| {
                        let (text, color, stroke) = match (&current, recording) {
                            (_, true) => (tr!("Pulsa la combinación…", "Press the shortcut…").to_string(), pal().accent, pal().accent),
                            (Some(h), false) => (hotkeys::label(h), pal().text, pal().border_strong),
                            (None, false) => (tr!("Sin atajo", "No shortcut").to_string(), pal().text_3, pal().border),
                        };
                        let button = egui::Button::new(RichText::new(text).font(medium(13.0)).color(color))
                            .fill(if recording { pal().accent.gamma_multiply(0.10) } else { pal().surface_2 })
                            .stroke(Stroke::new(1.0, stroke))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(egui::vec2(200.0, 30.0));
                        let hint = if recording { tr!("Esc para cancelar", "Esc to cancel") } else { tr!("Clic para cambiarlo", "Click to change it") };
                        if ui.add(button).on_hover_text(hint).clicked() {
                            self.set_capturing(if recording { None } else { Some(t) }, s.api_port);
                        }
                        if current.is_some() && !recording && widgets::icon_button(ui, icons::CLOSE, tr!("Quitar el atajo", "Remove the shortcut"), false, pal().danger).clicked() {
                            s.hotkeys.assign(t, None);
                        }
                    });

                    if recording {
                        if let Some(hint) = self.capture_hint {
                            ui.label(RichText::new(hint).size(12.0).color(pal().warn));
                        } else {
                            ui.label(RichText::new(tr!("Esc para cancelar", "Esc to cancel")).size(12.0).color(pal().text_3));
                        }
                    } else if current.is_some() && conflicts.contains(&t) {
                        widgets::pill(ui, tr!("En uso por otro programa", "Used by another program"), pal().danger)
                            .on_hover_text(tr!("Windows no deja registrarlo porque otro programa ya usa esa combinación: elige otra", "Windows won't register it because another program already uses that combination: pick another one"));
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });

            ui.add_space(14.0);
            widgets::toggle_row(
                ui,
                &mut s.overlay.enabled,
                tr!("Aviso en pantalla", "On-screen notice"),
                tr!("Al silenciar o activar algo (con atajo, desde la bandeja o aquí) aparece un aviso unos segundos, también encima de los juegos en ventana o sin bordes", "When you mute or unmute something (with a shortcut, from the tray or here) a notice shows for a few seconds, also over windowed or borderless games"),
            );
            ui.add_space(8.0);
            ui.add_enabled_ui(s.overlay.enabled, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icons::BELL).font(theme::icon(15.0)).color(pal().text_2));
                    ui.label(RichText::new(tr!("Posición", "Position")).color(pal().text_2));
                    egui::ComboBox::from_id_salt("overlay_corner").selected_text(s.overlay.corner.label()).width(190.0).show_ui(ui, |ui| {
                        for c in OverlayCorner::ALL {
                            ui.selectable_value(&mut s.overlay.corner, c, c.label());
                        }
                    });
                    ui.add_space(12.0);
                    ui.label(RichText::new(tr!("Duración", "Duration")).color(pal().text_2));
                    ui.add(egui::Slider::new(&mut s.overlay.seconds, 1.0..=6.0).step_by(0.5).fixed_decimals(1).suffix(" s"));
                    ui.add_space(12.0);
                    if secondary_button(ui, icons::PLAY, tr!("Probar", "Preview"), true).on_hover_text(tr!("Muestra el aviso del micrófono", "Shows the microphone notice")).clicked() {
                        super::client::preview_overlay(s.api_port);
                    }
                });
            });
        });
    }

    fn general_card(&mut self, ui: &mut Ui, s: &mut Settings) {
        card(ui, None, false, |ui| {
        section_header(ui, icons::SETTINGS, tr!("General", "General"), None);
        let mut autostart = self.autostart;
        if widgets::toggle_row(ui, &mut autostart, tr!("Iniciar con Windows", "Start with Windows"), tr!("Arranca oculto en la bandeja del sistema al iniciar sesión", "Starts hidden in the system tray when you sign in")).changed() {
            match crate::system::set_autostart(autostart) {
                Ok(()) => self.autostart = autostart,
                Err(e) => *self.action_msg.lock() = Some((false, format!("{e:#}"))),
            }
        }
        ui.add_space(6.0);
        widgets::toggle_row(ui, &mut s.close_to_tray, tr!("Cerrar a la bandeja", "Close to tray"), tr!("La X esconde la ventana y el audio sigue; para salir, clic derecho en el icono → Salir", "The X hides the window and audio keeps going; to quit, right-click the tray icon → Quit"));
        ui.add_space(6.0);
        widgets::toggle_row(
            ui,
            &mut s.manage_defaults,
            tr!("Gestionar los predeterminados de Windows", "Manage Windows defaults"),
            tr!("Al abrir: Juego como salida y el micro virtual como micrófono. Al salir: vuelven tus auriculares y tu micro", "On start: Game as output and the virtual mic as microphone. On quit: your headphones and mic come back"),
        );
        ui.add_space(6.0);
        widgets::toggle_row(
            ui,
            &mut s.discord_no_echo,
            tr!("Sin eco al compartir pantalla en Discord", "No echo when sharing your screen on Discord"),
            tr!("Tus amigos no se oyen a sí mismos ni oyen tu micro dos veces. Mientras compartes, Rust Sonar silencia a Discord en el mezclador de Windows, solo en tus auriculares y en el cable del micro: tú lo sigues oyendo igual", "Your friends don't hear themselves, or your mic twice. While you share, Rust Sonar mutes Discord in the Windows mixer, only on your headphones and the mic cable: you still hear it as usual"),
        );
        if s.only_mic_assigned() {
            ui.add_space(6.0);
            widgets::toggle_row(
                ui,
                &mut s.show_unused_channels,
                tr!("Mostrar los canales de audio", "Show the audio channels"),
                tr!("Solo tienes el cable del micrófono: Rust Sonar no toca el sonido de tus apps. Al activarlo captura cada app por separado", "You only have the microphone cable: Rust Sonar leaves your apps' audio alone. Turn this on to capture each app separately"),
            );
        }
        ui.add_space(6.0);
        widgets::toggle_row(
            ui,
            &mut s.check_updates,
            tr!("Avisar de actualizaciones", "Tell me about updates"),
            tr!("Consulta en GitHub dos veces al día si hay una versión nueva. No instala nada por su cuenta", "Asks GitHub twice a day whether there's a new version. It never installs anything by itself"),
        );
        ui.add_space(4.0);
        self.update_row(ui, s.api_port);
        ui.add_space(4.0);
        self.diagnostics_row(ui, s.api_port);
        ui.add_space(12.0);
        egui::Grid::new("general").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
            ui.label(RichText::new(tr!("Idioma · Language", "Language · Idioma")).color(pal().text_2));
            egui::ComboBox::from_id_salt("language").selected_text(s.language.label()).show_ui(ui, |ui| {
                for lang in crate::i18n::Language::ALL {
                    ui.selectable_value(&mut s.language, lang, lang.label());
                }
            });
            ui.end_row();
            ui.label(RichText::new(tr!("Canal para apps nuevas", "Channel for new apps")).color(pal().text_2)).on_hover_text(tr!(
                "También es la salida predeterminada de Windows: aquí suena lo que no se puede enrutar, como el vídeo con DRM (Netflix, Crunchyroll…) y las apps que empiezan a sonar antes de enrutarlas",
                "It's also the Windows default output: anything that can't be routed plays here, like DRM video (Netflix, Crunchyroll…) and apps that start playing before they're routed"
            ));
            egui::ComboBox::from_id_salt("default_ch")
                .selected_text(format!("{}  {}", theme::channel_icon(s.default_channel), s.default_channel.label()))
                .show_ui(ui, |ui| {
                    for c in Channel::ALL {
                        ui.selectable_value(&mut s.default_channel, c, format!("{}  {}", theme::channel_icon(c), c.label()));
                    }
                });
            ui.end_row();
            ui.label(RichText::new(tr!("Puerto de la API", "API port")).color(pal().text_2));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut s.api_port).range(1024..=65535));
                ui.label(RichText::new(tr!("se aplica al reiniciar", "applies after restart")).size(12.0).color(pal().text_3));
            });
            ui.end_row();
            ui.label(RichText::new(tr!("Archivo de configuración", "Config file")).color(pal().text_2));
            ui.label(RichText::new(Settings::path().display().to_string()).monospace().color(pal().text_3));
            ui.end_row();
        });

        ui.add_space(12.0);
        widgets::caption(ui, tr!("Aplicaciones ignoradas", "Ignored apps"));
        ui.label(RichText::new(tr!("No se capturan nunca. Evita bucles con otras apps de audio.", "Never captured. Prevents loops with other audio apps.")).size(12.0).color(pal().text_3));
        let mut unignore = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for name in &s.ignored_apps {
                let text = RichText::new(format!("{name}   {}", icons::CLOSE)).size(12.5);
                let chip = egui::Button::new(text)
                    .fill(pal().surface_2)
                    .stroke(Stroke::new(1.0, pal().border))
                    .corner_radius(CornerRadius::same(12));
                if ui.add(chip).on_hover_text(tr!("Volver a capturar", "Capture again")).clicked() {
                    unignore = Some(name.clone());
                }
            }
        });
        if let Some(n) = unignore {
            s.ignored_apps.remove(&n);
        }
        ui.add_space(12.0);
        if secondary_button(ui, icons::CLOSE, tr!("Salir de Rust Sonar", "Quit Rust Sonar"), true)
            .on_hover_text(tr!("Cierra el programa y devuelve el sonido a tus auriculares", "Closes the program and sends sound back to your headphones"))
            .clicked()
        {
            crate::request_quit(&self.shared);
        }
        });
    }
}

impl SonarApp {
    /// Versión instalada, resultado de la última consulta y «Buscar ahora».
    fn update_row(&self, ui: &mut Ui, port: u16) {
        use crate::updates;
        let st = self.shared.status.read().update.clone();
        ui.horizontal(|ui| {
            let (text, color) = if st.checking {
                (tr!("buscando…", "checking…").to_owned(), pal().text_3)
            } else if let Some(e) = &st.error {
                (e.clone(), pal().warn)
            } else if let Some(v) = &st.available {
                (trf!("hay una nueva: {v}", "new version: {v}"), pal().ok)
            } else if st.checked {
                (tr!("es la última", "up to date").to_owned(), pal().text_3)
            } else {
                (String::new(), pal().text_3)
            };
            ui.label(RichText::new(trf!("Versión {}", "Version {}", updates::CURRENT)).size(12.5).color(pal().text_2));
            ui.label(RichText::new(text).size(12.5).color(color));
            if let Some(v) = &st.available
                && secondary_button(ui, icons::SPARKLE, tr!("Descargar", "Download"), true).clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(updates::page(v)));
            }
            if secondary_button(ui, icons::REFRESH, tr!("Buscar ahora", "Check now"), !st.checking).clicked() {
                super::client::check_update(port);
            }
        });
    }

    /// «Copiar diagnóstico»: deja en el portapapeles lo que hace falta para informar de un fallo.
    fn diagnostics_row(&mut self, ui: &mut Ui, port: u16) {
        if let Some(answer) = self.diagnostics.lock().take() {
            self.diagnostics_copied = Some(answer.is_some());
            if let Some(text) = answer {
                ui.ctx().copy_text(text);
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr!("¿El micro suena mal?", "Mic sounding wrong?")).size(12.5).color(pal().text_2));
            let button = secondary_button(ui, icons::COPY, tr!("Copiar diagnóstico", "Copy diagnostics"), true).on_hover_text(tr!(
                "Copia un texto para pegar en GitHub: versión de Windows, nombres y frecuencias de tus dispositivos, ajustes del micro y cortes detectados. No se envía nada solo",
                "Copies a text to paste on GitHub: Windows version, names and sample rates of your devices, mic settings and gaps detected. Nothing is sent on its own"
            ));
            if button.clicked() {
                self.diagnostics_copied = None;
                super::client::fetch_diagnostics(port, self.diagnostics.clone(), ui.ctx().clone());
            }
            match self.diagnostics_copied {
                Some(true) => ui.label(RichText::new(tr!("Copiado: pégalo donde informes del fallo", "Copied: paste it where you report the problem")).size(12.5).color(pal().ok)),
                Some(false) => ui.label(RichText::new(tr!("No se pudo leer: prueba otra vez", "Couldn't read it: try again")).size(12.5).color(pal().warn)),
                None => return,
            };
        });
    }

    /// Control remoto: emparejar el celular con un QR. Apagado por defecto; con él apagado el motor
    /// no abre ningún puerto en la red.
    fn remote_card(&mut self, ui: &mut Ui, s: &mut Settings) {
        // El estado del motor (QR, celulares conectados) se pide una vez por segundo y solo
        // mientras esta vista está a la vista.
        if self.remote_fetched.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
            self.remote_fetched = Some(Instant::now());
            super::client::fetch_remote(s.api_port, false, self.remote_info.clone(), self.remote_busy.clone());
        }
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let info = self.remote_info.lock().clone();

        card(ui, s.remote_enabled.then_some(pal().accent), false, |ui| {
            section_header(
                ui,
                icons::DEVICE_MOBILE,
                tr!("Control remoto", "Remote control"),
                Some(tr!("Maneja el mezclador desde el celular, por la WiFi de tu casa", "Control the mixer from your phone over your home WiFi")),
            );
            let toggled = widgets::toggle_row(
                ui,
                &mut s.remote_enabled,
                tr!("Permitir control desde el celular", "Allow control from your phone"),
                tr!(
                    "Abre un puerto en tu red local y se anuncia para que la app lo encuentre. Apagado, no se abre nada",
                    "Opens a port on your local network and announces itself so the app can find it. When off, nothing is opened"
                ),
            );
            if toggled.changed() {
                self.remote_fetched = None;
                self.show_qr = false;
                self.confirm_regen = false;
            }
            if !s.remote_enabled {
                return;
            }
            ui.add_space(10.0);

            // Recién prendido: el motor tarda un momento en abrir el puerto.
            let Some(info) = info.filter(|i| i.enabled && (i.status.running || i.status.error.is_some())) else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(tr!("Iniciando…", "Starting…")).color(pal().text_2));
                });
                return;
            };
            if let Some(err) = &info.status.error {
                widgets::notice(ui, icons::WARNING, pal().danger, err);
                ui.add_space(8.0);
            }

            ui.horizontal_top(|ui| {
                // QR (oculto hasta que se pide: lleva el token).
                ui.vertical(|ui| {
                    ui.set_width(236.0);
                    match &info.pair_url {
                        Some(url) if self.show_qr => {
                            self.qr_image(ui, url, 224.0);
                            if secondary_button(ui, icons::CLOSE, tr!("Ocultar QR", "Hide QR"), true).clicked() {
                                self.show_qr = false;
                            }
                        }
                        Some(_) => {
                            qr_placeholder(ui, 236.0);
                            ui.add_space(6.0);
                            if primary_button(ui, icons::QR_CODE, tr!("Mostrar QR para emparejar", "Show pairing QR")).on_hover_text(tr!("Lleva la clave de acceso: no lo muestres en un directo", "It carries the access key: don't show it on stream")).clicked() {
                                self.show_qr = true;
                            }
                        }
                        None => widgets::wrapped_notice(ui, icons::WIFI, pal().warn, tr!("No encuentro una red local (WiFi o cable) para emparejar.", "Can't find a local network (WiFi or cable) to pair over.")),
                    }
                });
                ui.add_space(18.0);

                ui.vertical(|ui| {
                    ui.label(RichText::new(tr!("Escanea el código con la app Rust Sonar Remote", "Scan the code with the Rust Sonar Remote app")).font(semibold(14.0)));
                    ui.label(RichText::new(tr!("En el celular: Emparejar › Escanear QR. Tiene que estar en la misma WiFi que esta PC.", "On your phone: Pair › Scan QR. It must be on the same WiFi as this PC.")).size(12.0).color(pal().text_3));
                    ui.add_space(8.0);
                    let port = info.status.port;
                    egui::Grid::new("remote_info").num_columns(2).spacing([18.0, 8.0]).show(ui, |ui| {
                        ui.label(RichText::new(tr!("PC", "PC")).color(pal().text_2));
                        ui.label(RichText::new(&info.name).font(medium(13.5)));
                        ui.end_row();

                        ui.label(RichText::new(tr!("Dirección", "Address")).color(pal().text_2));
                        let addr = info.status.ip.map(|ip| format!("{ip}:{port}")).unwrap_or_else(|| format!("—:{port}"));
                        ui.label(RichText::new(addr).monospace().color(pal().text));
                        ui.end_row();

                        ui.label(RichText::new(tr!("Red", "Network")).color(pal().text_2));
                        if info.interfaces.len() > 1 || s.remote_iface.is_some() {
                            let current = info.iface.clone().unwrap_or_else(|| tr!("Ninguna", "None").into());
                            let selected = if s.remote_iface.is_none() { trf!("Automática ({current})", "Automatic ({current})") } else { current };
                            egui::ComboBox::from_id_salt("remote_iface").selected_text(selected).width(240.0).show_ui(ui, |ui| {
                                ui.selectable_value(&mut s.remote_iface, None, tr!("Automática", "Automatic"));
                                for i in &info.interfaces {
                                    ui.selectable_value(&mut s.remote_iface, Some(i.name.clone()), format!("{}  ·  {}", i.name, i.ip));
                                }
                            });
                        } else {
                            ui.label(RichText::new(format!("{}  {}", icons::WIFI, info.iface.as_deref().unwrap_or("—"))).color(pal().text));
                        }
                        ui.end_row();

                        ui.label(RichText::new(tr!("Puerto", "Port")).color(pal().text_2));
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut s.remote_port).range(1024..=65535).speed(0.0));
                            ui.label(RichText::new(tr!("se aplica al momento", "applies right away")).size(12.0).color(pal().text_3));
                        });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Celulares", "Phones")).color(pal().text_2));
                        let n = info.clients;
                        let (text, color) = match n {
                            0 => (tr!("Ninguno conectado", "None connected").to_string(), pal().text_3),
                            1 => (tr!("1 conectado ahora", "1 connected now").to_string(), pal().ok),
                            n => (trf!("{n} conectados ahora", "{n} connected now"), pal().ok),
                        };
                        widgets::pill(ui, &text, color).on_hover_text(trf!("Como mucho {} a la vez", "At most {} at a time", info.max_clients));
                        ui.end_row();

                        ui.label(RichText::new(tr!("Descubrimiento", "Discovery")).color(pal().text_2));
                        if info.status.mdns {
                            widgets::pill(ui, tr!("Visible en la red (mDNS)", "Visible on the network (mDNS)"), pal().accent);
                        } else {
                            widgets::pill(ui, tr!("Sin mDNS: usa el QR o la IP", "No mDNS: use the QR or the IP"), pal().warn);
                        }
                        ui.end_row();
                    });

                    ui.add_space(12.0);
                    if !self.confirm_regen {
                        let regen = secondary_button(ui, icons::REFRESH, tr!("Regenerar token", "Regenerate token"), true);
                        if regen.on_hover_text(tr!("Crea una clave nueva: los celulares emparejados dejan de funcionar", "Creates a new key: paired phones stop working")).clicked() {
                            self.confirm_regen = true;
                        }
                    } else {
                        widgets::wrapped_notice(ui, icons::WARNING, pal().warn, tr!("Los celulares emparejados se van a desconectar y tendrán que volver a escanear el QR.", "Paired phones will be disconnected and will have to scan the QR again."));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if widgets::danger_button(ui, icons::REFRESH, tr!("Sí, regenerar", "Yes, regenerate")).clicked() {
                                self.confirm_regen = false;
                                self.remote_qr = None;
                                super::client::fetch_remote(s.api_port, true, self.remote_info.clone(), self.remote_busy.clone());
                            }
                            if secondary_button(ui, icons::CLOSE, tr!("Cancelar", "Cancel"), true).clicked() {
                                self.confirm_regen = false;
                            }
                        });
                    }
                });
            });

            ui.add_space(12.0);
            firewall_notice(ui, &info);
            ui.add_space(6.0);
            ui.add(egui::Label::new(
                RichText::new(trf!(
                    "{}  Va sin cifrar (HTTP) dentro de tu red: actívalo solo en redes de confianza. Desde el celular no se puede cerrar Rust Sonar, tocar dispositivos ni importar nada.",
                    "{}  It's unencrypted (HTTP) inside your network: only turn it on in networks you trust. From the phone you can't quit Rust Sonar, change devices or import anything.",
                    icons::LOCK
                ))
                .size(12.0)
                .color(pal().text_3),
            ).wrap());
        });
    }

    /// El QR como textura de egui (se regenera solo si cambia el payload).
    fn qr_image(&mut self, ui: &mut Ui, url: &str, size: f32) {
        if self.remote_qr.as_ref().is_none_or(|(u, _)| u != url) {
            self.remote_qr = crate::remote::qr::matrix(url).map(|(w, dark)| {
                // 4 módulos de margen blanco: sin ellos muchas cámaras no lo leen.
                const QUIET: usize = 4;
                let n = w + 2 * QUIET;
                let mut px = vec![Color32::WHITE; n * n];
                for (i, _) in dark.iter().enumerate().filter(|(_, d)| **d) {
                    px[(i / w + QUIET) * n + i % w + QUIET] = Color32::BLACK;
                }
                let tex = ui.ctx().load_texture("remote-qr", egui::ColorImage::new([n, n], px), egui::TextureOptions::NEAREST);
                (url.to_string(), tex)
            });
        }
        if let Some((_, tex)) = &self.remote_qr {
            egui::Frame::new().fill(Color32::WHITE).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.add(egui::Image::new((tex.id(), egui::vec2(size, size))));
            });
        }
    }
}

/// Elegir el tema con una miniatura de cada uno. Se aplica al momento.
fn appearance_card(ui: &mut Ui, s: &mut Settings) {
    card(ui, None, false, |ui| {
        section_header(
            ui,
            icons::PALETTE,
            tr!("Apariencia", "Appearance"),
            Some(tr!("Colores de la ventana y del aviso en pantalla", "Colors of the window and the on-screen notice")),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            for t in Theme::ALL {
                if super::palette::tile(ui, t, s.theme == t, 190.0).clicked() {
                    s.theme = t;
                }
            }
        });
    });
}

/// Hueco del QR mientras está oculto.
fn qr_placeholder(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(12), pal().surface_2);
    p.rect_stroke(rect, CornerRadius::same(12), Stroke::new(1.0, pal().border), egui::StrokeKind::Inside);
    p.text(rect.center(), egui::Align2::CENTER_CENTER, icons::QR_CODE, theme::icon(64.0), pal().text_3);
}

/// Aviso del firewall: la regla del instalador cubre el puerto 7879 en redes privadas.
fn firewall_notice(ui: &mut Ui, info: &crate::remote::UiInfo) {
    let port = info.status.port;
    let rule_ok = info.status.firewall_rule == Some(true) && port == 7879;
    if rule_ok {
        ui.label(RichText::new(trf!("{}  Firewall: permitido en redes privadas (regla del instalador).", "{}  Firewall: allowed on private networks (installer rule).", icons::SHIELD)).size(12.0).color(pal().text_3));
        return;
    }
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "rust_sonar.exe".into());
    let cmd = format!(
        "netsh advfirewall firewall add rule name=\"{}\" dir=in action=allow protocol=TCP localport={port} profile=private program=\"{exe}\" & \
         netsh advfirewall firewall add rule name=\"{}\" dir=in action=allow protocol=UDP localport=5353 profile=private program=\"{exe}\"",
        crate::remote::FIREWALL_RULE_TCP,
        crate::remote::FIREWALL_RULE_MDNS,
    );
    widgets::wrapped_notice(
        ui,
        icons::SHIELD,
        pal().warn,
        &trf!(
            "Si el celular no conecta: la red de Windows tiene que estar como «Privada» y el firewall tiene que dejar pasar el puerto {port}. \
             Windows lo pregunta la primera vez (marca «Redes privadas»), o copia el comando y ejecútalo en una consola de administrador.",
            "If the phone can't connect: the Windows network must be set to “Private” and the firewall must allow port {port}. \
             Windows asks the first time (tick “Private networks”), or copy the command and run it in an administrator console."
        ),
    );
    ui.add_space(6.0);
    if secondary_button(ui, icons::SHIELD, tr!("Copiar comando del firewall", "Copy firewall command"), true).on_hover_text(cmd.clone()).clicked() {
        ui.ctx().copy_text(cmd);
    }
}

fn api_card(ui: &mut Ui, s: &Settings) {
    card(ui, None, false, |ui| {
        section_header(ui, icons::BROADCAST, tr!("API local", "Local API"), Some(tr!("Controla Rust Sonar desde Stream Deck, scripts o una web", "Control Rust Sonar from a Stream Deck, scripts or a web page")));
        let port = s.api_port;
        egui::Frame::new()
            .fill(pal().well)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (method, path, body) in [
                    ("GET", format!("http://127.0.0.1:{port}/api/state"), ""),
                    ("PATCH", "/api/channels/game".into(), r#"{"volume":0.5,"muted":false}"#),
                    ("PUT", "/api/chatmix".into(), r#"{"value":-0.3}"#),
                    ("PATCH", "/api/ducking".into(), r#"{"enabled":true,"amount_db":10}"#),
                    ("PUT", "/api/apps/discord".into(), r#"{"channel":"chat"}"#),
                    ("POST", "/api/channels/mic/eq/preset/Voz clara".into(), ""),
                    ("PATCH", "/api/mic".into(), r#"{"muted":true}"#),
                    ("PATCH", "/api/streamer".into(), r#"{"enabled":true,"volume":0.8}"#),
                    ("PATCH", "/api/streamer/channels/media".into(), r#"{"muted":true}"#),
                ] {
                    ui.horizontal(|ui| {
                        let color = match method {
                            "GET" => pal().ok,
                            "POST" => pal().warn,
                            _ => pal().accent,
                        };
                        ui.add_sized([52.0, 16.0], egui::Label::new(RichText::new(method).monospace().color(color)));
                        ui.label(RichText::new(path).monospace().color(pal().text));
                        ui.label(RichText::new(body).monospace().color(pal().text_3));
                    });
                }
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, OutputCommand, RawInput, Rect, pos2};

    /// La respuesta del motor llega desde otro hilo: se copia una sola vez y se avisa; si no contestó,
    /// no se pisa el portapapeles.
    #[test]
    fn diagnostics_are_copied_once_when_they_arrive() {
        let ctx = Context::default();
        // Puerto sin nadie escuchando: no se habla con un motor en marcha.
        let shared = std::sync::Arc::new(crate::state::Shared::mirror(Settings { api_port: 1, ..Settings::default() }));
        let mut app = SonarApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), shared);
        app.view = super::super::View::Settings;
        let copied = |app: &mut SonarApp| {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1366.0, 768.0))), ..Default::default() };
            let mut frame = eframe::Frame::_new_kittest();
            let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
            out.textures_delta.clear();
            out.platform_output.commands.into_iter().filter_map(|c| if let OutputCommand::CopyText(t) = c { Some(t) } else { None }).collect::<Vec<_>>()
        };
        assert!(copied(&mut app).is_empty());

        *app.diagnostics.lock() = Some(Some("informe".into()));
        assert_eq!(copied(&mut app), ["informe"]);
        assert_eq!(app.diagnostics_copied, Some(true));
        assert!(copied(&mut app).is_empty(), "no se copia en cada frame");

        *app.diagnostics.lock() = Some(None);
        assert!(copied(&mut app).is_empty());
        assert_eq!(app.diagnostics_copied, Some(false));
    }
}
