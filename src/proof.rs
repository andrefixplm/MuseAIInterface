//! Captura visual da interface nativa sem iniciar o worker de bridge.
use super::*;
use std::path::Path;
use std::sync::{Arc, Mutex};

const CAPTURES: [&str; 13] = [
    "splash",
    "inicio",
    "central",
    "aprovacoes",
    "tarefas",
    "conectores",
    "identidade",
    "notificacoes",
    "sobre",
    "desconectado",
    "comandos",
    "erro",
    "envio",
];

struct Capture {
    app: MuseNexusApp,
    _cmd_rx: mpsc::UnboundedReceiver<BridgeCommand>,
    index: usize,
    prepared_index: Option<usize>,
    frame: usize,
    finished: bool,
    target_size: [u32; 2],
    resize_attempted: bool,
    failure: Arc<Mutex<Option<String>>>,
    output_dir: String,
    poster: Option<egui::TextureHandle>,
}

impl Capture {
    fn select_view(&mut self, ctx: &egui::Context) {
        let first_frame = self.prepared_index != Some(self.index);
        match self.index {
            0 => {}
            1 => self.app.active_tab = ActiveNavTab::Home,
            2 => {
                if first_frame {
                    self.app.enter_demo(ctx);
                    self.app.command_center_ui.composer_text =
                        "Monte uma lista de verificação para cada estação.".into();
                }
                self.app.active_tab = ActiveNavTab::CommandCenter;
            }
            3..=7 => self.app.active_tab = ActiveNavTab::all()[self.index - 2],
            8 => self.app.active_tab = ActiveNavTab::About,
            9 => {
                if first_frame {
                    self.app.leave_demo();
                }
                self.app.active_tab = ActiveNavTab::CommandCenter;
            }
            10 => {
                self.app.palette_open = true;
                self.app.active_tab = ActiveNavTab::CommandCenter;
            }
            11 => {
                self.app.palette_open = false;
                if first_frame {
                    self.app.leave_demo();
                    self.app.state.bridge_state = domain::BridgeConnectionState::Error(
                        "A janela dedicada não foi encontrada. Abra a muse.ai e tente conectar novamente.".into(),
                    );
                }
                self.app.active_tab = ActiveNavTab::CommandCenter;
            }
            12 => {
                if first_frame {
                    self.app.enter_demo(ctx);
                    self.app.command_center_ui.composer_text =
                        "Qual é o próximo passo da oficina?".into();
                }
                if self.frame == 2 {
                    ctx.memory_mut(|m| m.request_focus(egui::Id::new("muse-composer")));
                    ctx.input_mut(|i| {
                        i.events.push(egui::Event::Key {
                            key: Key::Enter,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        })
                    });
                }
                if self.frame == 5 {
                    let messages = &self.app.state.threads[0].messages;
                    assert_eq!(
                        messages.len(),
                        6,
                        "O envio simulado precisa receber resposta"
                    );
                    assert!(
                        self._cmd_rx.try_recv().is_err(),
                        "Comando fora da demonstração"
                    );
                }
            }
            _ => {}
        }
        self.prepared_index = Some(self.index);
    }

    fn render(&mut self, ctx: &egui::Context) {
        if let Some(poster) = &self.poster {
            presentation(ctx, poster, &self.app.logo, &self.app.theme.palette());
        } else if self.index == 0 {
            crate::ui::welcome::splash(ctx, &self.app.theme.palette(), 0.8, false);
        } else {
            self.select_view(ctx);
            let _ = self.app.render_ui(ctx);
        }
    }
}

impl eframe::App for Capture {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_pixels_per_point(1.);

        // eframe can deliver an additional update after Close; keep it harmless.
        if self.finished {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if let Some(image) = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        }) {
            let (width, height) = (image.width() as u32, image.height() as u32);
            if [width, height] != self.target_size && !self.resize_attempted {
                self.resize_attempted = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                    self.target_size[0] as f32,
                    self.target_size[1] as f32,
                )));
                self.frame = 0;
                ctx.request_repaint();
                return;
            }
            if [width, height] != self.target_size {
                *self.failure.lock().expect("capture error mutex poisoned") = Some(format!(
                    "Screenshot inesperado: {}x{} (esperado {}x{})",
                    width, height, self.target_size[0], self.target_size[1]
                ));
                self.finished = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            let path = if self.poster.is_some() {
                Path::new("docs/visual/apresentacao-1600x900.png").to_path_buf()
            } else {
                Path::new(&self.output_dir)
                    .join(format!("{}-{}x{}.png", CAPTURES[self.index], width, height))
            };
            let pixels = image
                .pixels
                .iter()
                .flat_map(|pixel| pixel.to_array())
                .collect::<Vec<_>>();
            if let Err(error) =
                image::save_buffer(&path, &pixels, width, height, image::ColorType::Rgba8)
            {
                *self.failure.lock().expect("capture error mutex poisoned") =
                    Some(format!("Não foi possível gravar a imagem: {error}"));
                self.finished = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            self.index += 1;
            self.frame = 0;
            if self.index == CAPTURES.len() || self.poster.is_some() {
                self.finished = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }

        self.render(ctx);
        self.frame += 1;
        if self.frame == 6 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        } else if self.frame > 120 {
            *self.failure.lock().expect("capture error mutex poisoned") = Some(format!(
                "Timeout aguardando screenshot de {}",
                CAPTURES[self.index]
            ));
            self.finished = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        ctx.request_repaint();
    }
}

/// Captura splash, telas principais e estados de demonstração em tamanho físico alvo.
/// Em 1600, compõe a apresentação com a captura de 1366.
pub fn run(width: u32) -> eframe::Result<()> {
    let height = match width {
        1366 => 768u32,
        1600 => 900,
        1920 => 1080u32,
        _ => {
            return Err(eframe::Error::AppCreation(Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "largura deve ser 1366, 1600 ou 1920",
            ))))
        }
    };

    let dir = Path::new("docs/visual/depois");
    std::fs::create_dir_all(dir).map_err(|error| eframe::Error::AppCreation(Box::new(error)))?;
    let slide = if width == 1600 {
        let image = image::open(dir.join("central-1366x768.png"))
            .map_err(|e| eframe::Error::AppCreation(Box::new(e)))?
            .to_rgba8();
        if image.dimensions() != (1366, 768) {
            return Err(eframe::Error::AppCreation(Box::new(std::io::Error::other(
                "A captura da central deve ter 1366 × 768 pixels.",
            ))));
        }
        Some(egui::ColorImage::from_rgba_unmultiplied(
            [1366, 768],
            &image,
        ))
    } else {
        None
    };
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
    let (_evt_tx, evt_rx) = mpsc::unbounded_channel();
    let failure = Arc::new(Mutex::new(None));
    let failure_for_app = Arc::clone(&failure);
    let output_dir = dir.to_string_lossy().to_string();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_position([-6000.0, -6000.0])
            .with_active(false)
            .with_decorations(false)
            .with_clamp_size_to_monitor_size(false)
            .with_inner_size([width as f32 * 0.8, height as f32 * 0.8]),
        ..Default::default()
    };

    // Capture output names are explicit and independent of the runtime screenshot dimensions.
    let result = eframe::run_native(
        "Muse visual proof",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_pixels_per_point(1.0);
            let mut app = MuseNexusApp::new_with_channels(&cc.egui_ctx, cmd_tx, evt_rx);
            app.active_tab = ActiveNavTab::Home;
            Ok(Box::new(Capture {
                app,
                _cmd_rx: cmd_rx,
                index: 0,
                prepared_index: None,
                frame: 0,
                finished: false,
                target_size: [width, height],
                resize_attempted: false,
                failure: failure_for_app,
                output_dir,
                poster: slide.map(|image| {
                    cc.egui_ctx
                        .load_texture("central", image, egui::TextureOptions::NEAREST)
                }),
            }))
        }),
    );
    result?;
    if let Some(message) = failure.lock().expect("capture error mutex poisoned").take() {
        return Err(eframe::Error::AppCreation(Box::new(std::io::Error::other(
            message,
        ))));
    }
    Ok(())
}

// Reuse the unscaled, complete synthetic framebuffer. The poster never reads the desktop.
fn presentation(
    ctx: &egui::Context,
    texture: &egui::TextureHandle,
    logo: &egui::TextureHandle,
    p: &ui::theme::ThemePalette,
) {
    use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, StrokeKind};
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(p.bg_deep))
        .show(ctx, |ui| {
            let bounds = ui.max_rect();
            for (x, y) in [(8., 710.), (1590., 260.)] {
                ui::welcome::orbit(ui, Rect::from_center_size(pos2(x, y), vec2(690., 610.)), p);
            }
            let painter = ui.painter();
            painter.rect_filled(bounds, 0, Color32::from_rgba_unmultiplied(9, 20, 27, 141));
            let img = Rect::from_min_size(pos2(117., 96.), vec2(1366., 768.));
            for i in (1..=24).rev() {
                painter.rect_filled(
                    img.expand(i as f32).translate(vec2(0., 4.)),
                    10,
                    Color32::from_black_alpha(6),
                );
            }
            painter.rect_stroke(
                img.expand(3.),
                5,
                Stroke::new(1_f32, p.accent.gamma_multiply(0.65)),
                StrokeKind::Outside,
            );
            let uv = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
            painter.image(texture.id(), img, uv, Color32::WHITE);
            painter.image(
                logo.id(),
                Rect::from_min_size(pos2(117., 23.), vec2(50., 50.)),
                uv,
                Color32::WHITE,
            );
            painter.text(
                pos2(184., 47.),
                Align2::LEFT_CENTER,
                welcome::NAME,
                FontId::new(35., FontFamily::Name("Space Grotesk".into())),
                p.text_primary,
            );
            painter.text(
                pos2(1483., 48.),
                Align2::RIGHT_CENTER,
                "Conversa, tarefas e uso da muse.ai em uma só janela",
                FontId::proportional(21.),
                p.secondary,
            );
        });
}
