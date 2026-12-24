//! Ventana de la desinstalación completa (la copia elevada que lanza «Desinstalar» de Ajustes):
//! lista de pasos con su estado y, al final, la opción de reiniciar.

use super::theme::{self, *};
use super::{icons, widgets};
use crate::uninstall::{self, StepResult};
use eframe::egui::{self, Align, Layout, Margin, RichText, Sense, Stroke, Ui, vec2};
use parking_lot::Mutex;
use std::sync::Arc;

/// Cabe en una pantalla de 768 px con la barra de tareas.
const SIZE: [f32; 2] = [640.0, 680.0];
/// Sitio para el aviso final y los botones, que siempre tienen que verse.
const FOOTER: f32 = 130.0;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Pending,
    Running,
    Done,
    /// No había nada que quitar.
    Skipped,
    Warn,
}

struct Step {
    label: String,
    state: State,
    detail: String,
}

struct Progress {
    steps: Vec<Step>,
    finished: bool,
    reboot: bool,
}

struct UninstallApp {
    progress: Arc<Mutex<Progress>>,
}

/// `appdata`: carpeta APPDATA del usuario que pulsó «Desinstalar» (la de su configuración).
pub fn run(appdata: Option<String>, icon: egui::IconData) -> eframe::Result {
    if let Some(dir) = appdata.filter(|a| !a.is_empty()) {
        // Aún no hay más hilos.
        unsafe { std::env::set_var("APPDATA", dir) };
    }
    let settings = crate::config::Settings::load();
    crate::i18n::set(settings.language);
    let port = settings.api_port;

    let mut labels = vec![
        tr!("Cerrar Rust Sonar", "Close Rust Sonar").to_string(),
        tr!("Devolver los dispositivos de Windows a como estaban", "Put Windows' devices back as they were").to_string(),
    ];
    labels.extend(uninstall::DRIVERS.iter().map(|d| trf!("Quitar {} (driver, dispositivos y archivos)", "Remove {} (driver, devices and files)", d.name)));
    labels.push(tr!("Quitar el programa Rust Sonar", "Remove the Rust Sonar program").into());
    labels.push(tr!("Borrar la configuración", "Delete the settings").into());
    let progress = Arc::new(Mutex::new(Progress {
        steps: labels.into_iter().map(|label| Step { label, state: State::Pending, detail: String::new() }).collect(),
        finished: false,
        reboot: false,
    }));

    let title = tr!("Desinstalar Rust Sonar", "Uninstall Rust Sonar");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(SIZE)
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(icon),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        title,
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx, settings.theme);
            let ctx = cc.egui_ctx.clone();
            let p = progress.clone();
            std::thread::spawn(move || work(&p, &ctx, port));
            Ok(Box::new(UninstallApp { progress }))
        }),
    )
}

/// Hace los pasos uno detrás de otro (en otro hilo, para que la ventana no se congele).
fn work(p: &Mutex<Progress>, ctx: &egui::Context, port: u16) {
    let _com = crate::audio::wasapi::ComGuard::init();
    let mut tasks: Vec<Box<dyn FnOnce() -> StepResult>> = vec![Box::new(move || uninstall::close_rust_sonar(port)), Box::new(uninstall::restore_windows)];
    for d in &uninstall::DRIVERS {
        tasks.push(Box::new(move || uninstall::remove_driver(d)));
    }
    tasks.push(Box::new(uninstall::remove_app));
    tasks.push(Box::new(uninstall::remove_settings));

    for (i, task) in tasks.into_iter().enumerate() {
        p.lock().steps[i].state = State::Running;
        ctx.request_repaint();
        // Un fallo inesperado en un paso no debe dejar a medias los demás.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(task)).unwrap_or_else(|_| StepResult {
            detail: tr!("Error inesperado", "Unexpected error").into(),
            warn: true,
            did_something: false,
            reboot: false,
        });
        let mut g = p.lock();
        g.reboot |= r.reboot;
        let step = &mut g.steps[i];
        step.state = match (r.warn, r.did_something) {
            (true, _) => State::Warn,
            (false, true) => State::Done,
            (false, false) => State::Skipped,
        };
        step.detail = r.detail;
        drop(g);
        ctx.request_repaint();
    }
    p.lock().finished = true;
    ctx.request_repaint();
}

impl eframe::App for UninstallApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let finished = self.progress.lock().finished;
        // A medias no se puede cerrar: quedaría un driver medio quitado.
        if ui.ctx().input(|i| i.viewport().close_requested()) && !finished {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        egui::CentralPanel::no_frame().show(ui, |ui| {
            egui::Frame::new().fill(pal().bg).inner_margin(Margin::same(28)).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                self.content(ui);
            });
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        uninstall::schedule_self_delete();
    }
}

impl UninstallApp {
    fn content(&mut self, ui: &mut Ui) {
        let (finished, reboot, any_warn) = {
            let g = self.progress.lock();
            (g.finished, g.reboot, g.steps.iter().any(|s| s.state == State::Warn))
        };
        ui.horizontal(|ui| {
            widgets::logo(ui, 40.0);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(tr!("Desinstalar Rust Sonar", "Uninstall Rust Sonar")).font(semibold(19.0)));
                ui.label(
                    RichText::new(tr!(
                        "Se quitan el programa y los drivers de VB-Audio que instaló, sin dejar rastro.",
                        "Removing the program and the VB-Audio drivers it installed, leaving no trace."
                    ))
                    .size(12.5)
                    .color(pal().text_3),
                );
            });
        });
        ui.add_space(18.0);

        // Con textos largos la lista se desplaza en vez de empujar los botones fuera de la ventana.
        let list = egui::ScrollArea::vertical().max_height(ui.available_height() - FOOTER);
        list.show(ui, |ui| widgets::card(ui, None, false, |ui| {
            ui.set_min_width(ui.available_width());
            let g = self.progress.lock();
            for (i, step) in g.steps.iter().enumerate() {
                if i > 0 {
                    ui.add_space(10.0);
                }
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(24.0, 22.0), Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| status_icon(ui, step.state));
                    ui.vertical(|ui| {
                        let color = if step.state == State::Pending { pal().text_3 } else { pal().text };
                        ui.label(RichText::new(&step.label).font(medium(13.5)).color(color));
                        if !step.detail.is_empty() {
                            let color = if step.state == State::Warn { pal().warn } else { pal().text_3 };
                            ui.add(egui::Label::new(RichText::new(&step.detail).size(12.0).color(color)).wrap());
                        }
                    });
                });
            }
        }));

        ui.add_space(18.0);
        if !finished {
            ui.label(RichText::new(tr!("No cierres esta ventana: puede tardar un minuto.", "Don't close this window: it can take a minute.")).size(12.5).color(pal().text_3));
            return;
        }
        let (icon, color, text) = match (any_warn, reboot) {
            (true, _) => (
                icons::WARNING,
                pal().warn,
                tr!(
                    "Terminado, pero algo no se pudo quitar (mira los avisos). Reinicia el PC y, si sigue ahí, vuelve a desinstalar.",
                    "Finished, but something couldn't be removed (see the warnings). Restart the PC and, if it's still there, uninstall again."
                ),
            ),
            (false, true) => (icons::CHECK, pal().ok, tr!("Listo. Reinicia el PC para que Windows termine de quitar los drivers.", "Done. Restart the PC so Windows finishes removing the drivers.")),
            (false, false) => (icons::CHECK, pal().ok, tr!("Listo. No queda nada de Rust Sonar ni de sus drivers.", "Done. Nothing is left of Rust Sonar or its drivers.")),
        };
        widgets::wrapped_notice(ui, icon, color, text);
        ui.add_space(12.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if reboot || any_warn {
                if widgets::primary_button(ui, icons::RESET, tr!("Reiniciar ahora", "Restart now")).clicked() {
                    uninstall::schedule_self_delete();
                    uninstall::restart_windows();
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if widgets::secondary_button(ui, icons::CLOSE, tr!("Más tarde", "Later"), true).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            } else if widgets::primary_button(ui, icons::CHECK, tr!("Cerrar", "Close")).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }
}

fn status_icon(ui: &mut Ui, state: State) {
    match state {
        State::Running => {
            ui.add(egui::Spinner::new().size(16.0).color(pal().accent));
        }
        State::Pending => {
            let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            ui.painter().circle_stroke(rect.center(), 6.0, Stroke::new(1.5, pal().text_3));
        }
        State::Done => {
            ui.label(RichText::new(icons::CHECK).font(theme::icon(17.0)).color(pal().ok));
        }
        State::Skipped => {
            ui.label(RichText::new(icons::CHECK).font(theme::icon(17.0)).color(pal().text_3));
        }
        State::Warn => {
            ui.label(RichText::new(icons::WARNING).font(theme::icon(17.0)).color(pal().warn));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use winit::platform::windows::EventLoopBuilderExtWindows;

    /// Sonda visual con pasos de mentira (no desinstala nada): guarda la ventana en cada tema en
    /// `target/desinstalar-*.bmp`. `cargo test -- --ignored uninstall_snapshots`
    #[test]
    #[ignore]
    fn uninstall_snapshots() {
        struct Shots {
            app: UninstallApp,
            step: usize,
            frame: usize,
            done: Arc<AtomicBool>,
        }
        // Sin `on_exit`: el de verdad borra el ejecutable.
        impl eframe::App for Shots {
            fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
                let theme = Theme::ALL[self.step % Theme::ALL.len()];
                if self.frame == 0 {
                    theme::apply(ui.ctx(), theme);
                    ui.reset_style();
                }
                eframe::App::ui(&mut self.app, ui, frame);
                ui.ctx().request_repaint();
                self.frame += 1;
                if self.frame == 20 {
                    crate::ui::tests::save_shot(ui.ctx(), format!("target/desinstalar-{}.bmp", theme.id()), self.done.clone());
                }
                if self.done.swap(false, Relaxed) {
                    (self.step, self.frame) = (self.step + 1, 0);
                    if self.step == Theme::ALL.len() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
        let states = [State::Done, State::Done, State::Skipped, State::Warn, State::Running, State::Pending, State::Pending];
        let steps = states.into_iter().enumerate().map(|(i, state)| Step { label: format!("Paso de prueba {}", i + 1), state, detail: if i == 3 { "Un aviso largo de verdad: no se pudo quitar el driver porque otro programa lo está usando; se quitará al reiniciar. ".repeat(3) } else { "Detalle del paso".into() } }).collect();
        let app = UninstallApp { progress: Arc::new(Mutex::new(Progress { steps, finished: true, reboot: true })) };
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size(SIZE).with_active(false),
            renderer: eframe::Renderer::Glow,
            event_loop_builder: Some(Box::new(|b| {
                b.with_any_thread(true);
            })),
            ..Default::default()
        };
        let run = |cc: &eframe::CreationContext<'_>| {
            theme::install(&cc.egui_ctx, Theme::Glass);
            Ok(Box::new(Shots { app, step: 0, frame: 0, done: Default::default() }) as Box<dyn eframe::App>)
        };
        eframe::run_native("Rust Sonar (sonda del desinstalador)", options, Box::new(run)).unwrap();
    }
}
