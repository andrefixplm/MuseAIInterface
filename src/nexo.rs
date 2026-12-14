//! NEXO. Um único desenho articulado para o painel, a entrada e a janela transparente.
use crate::{domain::*, ui::theme::ThemePalette};
use egui::{vec2, Color32 as C, Pos2, Rect, Stroke, Ui};
#[cfg(not(windows))]
use egui::{Context, ViewportCommand as V};
#[cfg(windows)]
mod layered;
#[cfg(windows)]
pub use layered::Float;
#[cfg(not(windows))]
use std::sync::{
    atomic::{AtomicU8, Ordering},
    Arc,
};
use std::time::Duration;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Mood {
    #[default]
    Rest,
    Ready,
    Busy,
    Search,
    Alert,
    Error,
    Happy,
    Saved,
}
impl Mood {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rest => "Em repouso",
            Self::Ready => "Disponível",
            Self::Busy => "Processando",
            Self::Search => "Consultando notas",
            Self::Alert => "Verificar aviso",
            Self::Error => "Requer atenção",
            Self::Happy => "Nova resposta",
            Self::Saved => "Salvo",
        }
    }
    pub fn live(s: &MuseWorkspaceState) -> Self {
        if matches!(s.bridge_state, BridgeConnectionState::Error(_)) {
            return Self::Error;
        }
        if !s.bridge_state.is_live() {
            return Self::Rest;
        }
        if s.notifications
            .iter()
            .any(|n| !n.read && n.severity == NotificationSeverity::SentinelAlert)
        {
            return Self::Alert;
        }
        if s.identity.runtime_state == AgentRuntimeState::Processing {
            Self::Busy
        } else {
            Self::Ready
        }
    }
}
enum Part {
    Disc(Pos2, f32, C),
    Line([Pos2; 2], Stroke),
    Shell(Rect, f32, C),
    Jet([Pos2; 3], C),
}

pub fn draw(ui: &Ui, r: Rect, p: &ThemePalette, m: Mood, animate: bool) {
    let pen = ui.painter_at(r);
    let t = if animate {
        ui.ctx().request_repaint_after(Duration::from_millis(
            if matches!(m, Mood::Busy | Mood::Search | Mood::Happy) {
                33
            } else {
                48
            },
        ));
        ui.input(|i| i.time as f32)
    } else {
        0.7
    };
    scene(r, p, m, t, |part| {
        match part {
            Part::Disc(c, r, col) => pen.circle_filled(c, r, col),
            Part::Line(ends, stroke) => pen.line_segment(ends, stroke),
            Part::Shell(bounds, k, col) => pen.rect_filled(bounds, k.round() as u8, col),
            Part::Jet(points, col) => pen.add(egui::Shape::convex_polygon(
                points.to_vec(),
                col,
                Stroke::NONE,
            )),
        };
    });
}

// O painel e o recorte nativo recebem as mesmas peças, inclusive durante o movimento.
fn scene(r: Rect, p: &ThemePalette, m: Mood, t: f32, emit: impl Fn(Part)) {
    let s = r.width().min(r.height()) / 160.;
    let wave = (t * 2.3).sin();
    let lift = if m == Mood::Happy {
        (t * 6.).sin() * 5.
    } else {
        wave * 2.6
    };
    let center = r.center() + vec2(0., lift * s);
    let at = |x: f32, y: f32| center + vec2(x, y) * s;
    let ink = C::from_rgb(15, 33, 53);
    let shell = C::from_rgb(225, 241, 250);
    let mid = C::from_rgb(125, 165, 193);
    let white = C::from_rgb(250, 254, 255);
    let light = match m {
        Mood::Alert => C::from_rgb(255, 187, 62),
        Mood::Error => C::from_rgb(255, 115, 99),
        Mood::Saved | Mood::Happy => C::from_rgb(90, 244, 180),
        _ => {
            if p.accent
                == crate::ui::theme::SciFiTheme::HatchQuantumViolet
                    .palette()
                    .accent
            {
                C::from_rgb(193, 154, 255)
            } else {
                C::from_rgb(76, 226, 255)
            }
        }
    };
    let disc = |x, y, d: f32, col| {
        emit(Part::Disc(at(x, y), s * d, col));
    };
    let line = |x, y, u, v, w: f32, col| {
        emit(Part::Line(
            [at(x, y), at(u, v)],
            Stroke::new((w * s).max(0.7), col),
        ));
    };
    let pill = |x, y, w: f32, h: f32, k: f32, col| {
        emit(Part::Shell(
            Rect::from_center_size(at(x, y), vec2(w, h) * s),
            k * s,
            col,
        ));
    };
    let tilt = if m == Mood::Search {
        (t * 4.).sin() * 7.
    } else {
        (t * 1.4).sin() * 2.
    };
    // Coifa, articulações e propulsor.
    let flame = if m == Mood::Rest {
        4.
    } else {
        9. + (t * 8.).sin() * 1.8
    };
    emit(Part::Jet(
        [at(-9., 55.), at(0., 56. + flame), at(9., 55.)],
        light,
    ));
    pill(0., 54., 27., 9., 4., ink);
    for side in [-1., 1.] {
        let y = if m == Mood::Happy && side > 0. {
            13. + wave * 8.
        } else {
            37. + side * wave * 4.
        };
        line(side * 17., 29., side * 38., y - 4., 10., ink);
        pill(side * 37., y, 18., 27., 9., ink);
        pill(side * 37., y - 1., 14., 22., 7., mid);
        pill(side * 37., y - 4., 13., 15., 6., shell);
    }
    pill(0., 34., 55., 47., 21., ink);
    pill(0., 33., 50., 43., 19., mid);
    pill(0., 30., 49., 39., 18., shell);
    disc(0., 36., 11., ink);
    disc(0., 36., 7., light);
    disc(0., 36., 3., white);
    if m == Mood::Saved {
        disc(0., 36., 14., ink);
        line(-7., 36., -2., 41., 3., light);
        line(-2., 41., 7., 31., 3., light);
    }
    line(10., -42., 21. + tilt, -63., 4., ink);
    disc(21. + tilt, -63., 7., ink);
    disc(21. + tilt, -63., 5., light);
    disc(20. + tilt, -65., 1.7, white);
    for side in [-1., 1.] {
        pill(side * 52., -11., 21., 34., 10., ink);
        pill(side * 55., -12., 11., 24., 5., mid);
        pill(side * 57., -13., 5., 15., 2., light);
    }
    pill(0., -15., 108., 79., 34., ink);
    pill(0., -15., 102., 73., 31., mid);
    pill(0., -18., 101., 67., 30., shell);
    pill(-6., -43., 46., 5., 3., white);
    pill(0., -12., 89., 53., 24., C::from_rgb(65, 97, 124));
    pill(0., -10., 86., 49., 22., ink);
    pill(0., -15., 80., 32., 16., C::from_rgb(21, 49, 73));
    pill(-19., -29., 24., 2., 1., C::from_rgb(76, 109, 134));
    let blink = (t % 4.6 - 3.5).abs() < 0.083;
    for side in [-1., 1.] {
        let x = side * 18. + tilt;
        if blink || m == Mood::Rest && t % 6. > 4.4 {
            pill(x, -10., 14., 3., 2., light)
        } else if matches!(m, Mood::Happy | Mood::Saved) {
            line(x - 6., -9., x, -16., 3.8, light);
            line(x, -16., x + 6., -9., 3.8, light);
        } else {
            pill(x, -12., 10., 18., 5., light);
            disc(x - 1., -16., 2., white);
            if matches!(m, Mood::Error | Mood::Alert) {
                line(
                    x - 6.,
                    -23. - side * 2.,
                    x + 6.,
                    -23. + side * 2.,
                    2.5,
                    light,
                )
            }
        }
        pill(side * 29., -1., 6., 2., 1., mid);
    }
    if matches!(m, Mood::Alert | Mood::Error) {
        disc(0., 1., 3., light)
    } else {
        line(-5., -1., 0., 2., 2.3, light);
        line(0., 2., 5., -1., 2.3, light);
    }
    if matches!(m, Mood::Busy | Mood::Search) {
        for i in 0..7 {
            let a = t * 3. + i as f32 * 0.898;
            disc(a.cos() * 61., 32. + a.sin() * 16., 2. + a.sin(), light);
        }
    }
}
#[cfg(not(windows))]
#[derive(Default)]
pub struct Float {
    pub open: bool,
    pub action: Arc<AtomicU8>,
}
#[cfg(not(windows))]
impl Float {
    pub fn show(
        &mut self,
        ctx: &Context,
        p: ThemePalette,
        m: Mood,
        animate: bool,
        size: f32,
        pin: bool,
    ) -> u8 {
        let cmd = self.action.swap(0, Ordering::Relaxed);
        if cmd == 2 {
            self.open = false;
        }
        if !self.open {
            return cmd;
        }
        let event = self.action.clone();
        let id = egui::ViewportId::from_hash_of("nexo-companion");
        ctx.show_viewport_deferred(
            id,
            egui::ViewportBuilder::default()
                .with_title("NEXO")
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_inner_size([size, size])
                .with_window_level(if pin {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }),
            move |ctx, _| {
                let emit = |n| {
                    event.store(n, Ordering::Relaxed);
                    ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, V::Minimized(false));
                    ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, V::Focus);
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                };
                if ctx.input(|i| i.viewport().close_requested()) {
                    event.store(2, Ordering::Relaxed);
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                }
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let r = ui.max_rect();
                        draw(ui, r, &p, m, animate);
                        let resp =
                            ui.interact(r, ui.id().with("nexo"), egui::Sense::click_and_drag());
                        if resp.drag_started() {
                            ctx.send_viewport_cmd(V::StartDrag);
                        }
                        if resp.clicked() {
                            emit(1);
                        }
                        resp.context_menu(|ui| {
                            ui.strong(m.label());
                            for (n, label) in [
                                (1, "Conversa"),
                                (3, "BESTMIND"),
                                (4, "Ajustes"),
                                (2, "Ocultar"),
                            ] {
                                if ui.button(label).clicked() {
                                    ui.close_menu();
                                    emit(n);
                                }
                            }
                        });
                    });
            },
        );
        cmd
    }
}
