use super::{hud_header::CHANNEL, theme::*};
use crate::domain::{BridgeConnectionState, MuseWorkspaceState};
use egui::{pos2, vec2, Align, Button, Layout, Rect, RichText, Stroke, Ui};
pub const NAME: &str = "MUSE AI Interface by Andreunix";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum Action {
    Demo,
    Launch,
    Connect,
    Resume,
    Notes,
    Pet,
}

/// A malha vetorial é a assinatura da entrada. Não representa medições.
pub(crate) fn orbit(ui: &Ui, rect: Rect, p: &ThemePalette) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let c = rect.center();
    let radius = rect.height().min(rect.width()) * 0.312;
    let tau = std::f32::consts::TAU;
    for i in 1..=11 {
        painter.circle_stroke(
            c,
            radius * (0.5 + i as f32 * 0.105),
            Stroke::new(0.8_f32, p.grid_line),
        );
    }
    for n in 0..72 {
        let u = n as f32 / 72.;
        let angle = tau * u;
        let mut points = Vec::with_capacity(161);
        for j in 0..=160 {
            let t = tau * j as f32 / 160.;
            let r = radius * (0.86 + 0.19 * (t * 3. + angle).sin() + 0.09 * (t * 2. - angle).cos());
            let x = r * t.cos() + radius * 0.22 * (t * 2. + angle).cos();
            let y = r * t.sin() * 0.89 + radius * 0.13 * (t * 3. - angle).sin();
            points.push(c + vec2(x * 1.18, y));
        }
        let tint = if n == 4 || n == 5 {
            p.warning
        } else if n % 8 == 0 {
            p.secondary
        } else {
            p.accent
        };
        painter.add(egui::Shape::line(
            points,
            Stroke::new(
                if n % 8 == 0 { 1.35 } else { 0.85_f32 },
                tint.gamma_multiply(if n % 8 == 0 { 0.92 } else { 0.38 }),
            ),
        ));
    }
    for i in 0..60 {
        let t = i as f32 * tau / 60.;
        let v = vec2(t.cos(), t.sin());
        let len = if i % 5 == 0 { 0.055 } else { 0.02 };
        painter.line_segment(
            [c + v * radius * 1.32, c + v * radius * (1.32 + len)],
            Stroke::new(1_f32, p.accent_dim),
        );
    }
}

pub fn splash(ctx: &egui::Context, p: &ThemePalette, progress: f32, animate: bool) {
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(p.bg_deep))
        .show(ctx, |ui| {
            let r = ui.max_rect();
            let c = r.center();
            let side = (r.height() * 0.46).min(426.);
            let center = c - vec2(0., 58.);
            orbit(
                ui,
                Rect::from_center_size(center, vec2(side * 1.25, side)),
                p,
            );
            let size = side * 0.59;
            crate::nexo::draw(
                ui,
                Rect::from_center_size(center, vec2(size, size)),
                p,
                crate::nexo::Mood::Happy,
                animate,
            );
            let painter = ui.painter();
            let y = center.y + side * 0.5 + 26.;
            for (text, font, offset, color) in [
                (
                    "MUSE AI Interface",
                    egui::FontId::new(34., egui::FontFamily::Name("Space Grotesk".into())),
                    0.,
                    p.text_primary,
                ),
                (
                    "Power by andreunix",
                    egui::FontId::monospace(16.),
                    42.,
                    p.accent,
                ),
            ] {
                painter.text(
                    pos2(c.x, y + offset),
                    egui::Align2::CENTER_CENTER,
                    text,
                    font,
                    color,
                );
            }
            let left = pos2(c.x - 120., y + 92.);
            painter.line_segment(
                [left, left + vec2(240., 0.)],
                Stroke::new(3_f32, p.accent_dim),
            );
            painter.line_segment(
                [left, left + vec2(240. * progress.clamp(0., 1.), 0.)],
                Stroke::new(3_f32, p.accent),
            );
        });
}

pub fn welcome(
    ui: &mut Ui,
    p: &ThemePalette,
    state: &MuseWorkspaceState,
    about: bool,
    demo: bool,
    logo: &egui::TextureHandle,
) -> Option<Action> {
    let mut action = None;
    let area = ui.max_rect();
    let width = (area.width() * 0.90).min(1380.);
    let height = (area.height() * 0.89).min(710.);
    let small = area.height() < 565. || width < 980.;
    let block = Rect::from_center_size(area.center(), vec2(width, height));
    let split = block.left() + width * 0.585;
    let footer = block.bottom() - if small { 92. } else { 110. };
    let art = Rect::from_min_max(pos2(split, block.top()), pos2(block.right(), footer - 10.));
    orbit(ui, art, p);
    if !about {
        let size = art.width().min(art.height()) * 0.71;
        let bot = Rect::from_center_size(art.center(), vec2(size, size));
        if ui
            .interact(bot, ui.id().with("nexo-home"), egui::Sense::click())
            .on_hover_text("Configurar NEXO e abrir a janela flutuante")
            .clicked()
        {
            action = Some(Action::Pet);
        }
        crate::nexo::draw(
            ui,
            bot,
            p,
            crate::nexo::Mood::live(state),
            !ui.ctx().data(|d| {
                d.get_temp::<bool>(egui::Id::new("nexo-reduce"))
                    .unwrap_or_default()
            }),
        );
    }
    if about {
        let icon = Rect::from_center_size(art.center(), vec2(98., 98.));
        ui.put(
            icon,
            egui::Image::new((logo.id(), icon.size())).corner_radius(12),
        );
    }
    let top =
        block.top() + ((footer - block.top() - if small { 273. } else { 350. }) * 0.5).max(0.);
    let body = Rect::from_min_max(pos2(block.left(), top), pos2(split - 15., footer));
    ui.scope_builder(egui::UiBuilder::new().max_rect(body).layout(Layout::top_down(Align::Min)),|ui|{
        ui.spacing_mut().item_spacing.y=if small{6.}else{10.};
        ui.label(RichText::new(if about{format!("SOBRE O APLICATIVO    /    v{VERSION}")}else{"MUSE.AI    /    ASSISTENTE DE DESKTOP".to_string()}).monospace().size(13.).color(p.accent));
        let size=if small{38.}else{(width*0.048).min(66.)};
        if about {
            ui.label(title("MUSE AI Interface",size*0.9));
            ui.label(title("by Andreunix",24.).color(p.accent));
            ui.label(RichText::new("Projeto independente da comunidade andreunix, sem afiliação com a Meta. Interface para acompanhar a conversa, as tarefas e o uso da sua sessão da muse.ai no computador. As aprovações são confirmadas na própria muse.ai.").size(if small{15.}else{17.}));
            ui.label(RichText::new("F1 a F6 abrem as seis áreas, na ordem do menu. Ctrl+K abre os comandos, Alt+T mostra os avisos e Esc fecha os comandos.").color(p.text_muted));
            ui.horizontal(|ui|{
                ui.hyperlink_to("Site da muse.ai","https://muse.ai/");
                ui.separator();
                ui.hyperlink_to("YouTube · INOVEWARE",CHANNEL);
            });
        }else{
            ui.label(title("Sua conversa e suas\ntarefas, lado a lado.",size));
            ui.label(RichText::new("Use a muse.ai no computador para conversar com seu agente, acompanhar tarefas e conferir o que precisa de aprovação.").size(if small{16.}else{19.}).color(p.text_muted));
            ui.add_space(if small{2.}else{10.});
            let busy=matches!(state.bridge_state,BridgeConnectionState::ConnectingCdp|BridgeConnectionState::LaunchingBrowser);
            let live=state.bridge_state.is_live();
            ui.horizontal_wrapped(|ui|{
                let label=if live{"Voltar à conversa"}else if busy{"Conectando…"}else{"Abrir muse.ai"};
                if ui.add_enabled(!busy,Button::new(title(label,17.).color(INK)).fill(BLUE).min_size(vec2(171.,43.))).clicked(){
                    action=Some(if live{Action::Resume}else{Action::Launch});
                }
                if !demo && !live && ui.add_enabled(!busy,Button::new(title("Explorar demonstração",16.)).min_size(vec2(211.,43.))).clicked(){action=Some(Action::Demo);}
                if !demo && !small && ui.add(Button::new(title("Notas locais",16.)).min_size(vec2(125.,43.))).clicked(){action=Some(Action::Notes);}
            });
            if !live{
                ui.horizontal_wrapped(|ui|{
                    ui.label(RichText::new("Já abriu a janela dedicada?").color(p.text_muted));
                    if ui.add_enabled(!busy,egui::Link::new("Conectar agora")).clicked(){action=Some(Action::Connect);}
                });
            }
            ui.label(RichText::new(if demo{"Demonstração local com dados fictícios."}else if live{"Sua sessão está conectada."}else{"A demonstração usa dados fictícios e funciona sem login."}).color(p.text_muted).size(13.));
        }
    });
    ui.painter().line_segment(
        [pos2(block.left(), footer), pos2(block.right(), footer)],
        Stroke::new(1_f32, p.accent_dim),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_max(
                pos2(block.left(), footer + 16.),
                block.max,
            ))
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.label(title(
                "Gratuito e feito para a comunidade",
                if small { 19. } else { 23. },
            ));
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("O apoio de quem usa ajuda a manter o aplicativo em evolução.")
                        .size(15.)
                        .color(p.text_muted),
                );
                if !about {
                    ui.add_space(10.);
                    ui.hyperlink_to("Acompanhe no YouTube", CHANNEL);
                }
            });
        },
    );
    action
}
