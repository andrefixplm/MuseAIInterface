use crate::domain::AgentRuntimeState;
use egui::{Color32, CornerRadius, FontId, Pos2, Stroke, StrokeKind, Ui, Vec2};

/// Três paletas Sci-Fi comutáveis em tempo real na HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SciFiTheme {
    SentinelCyberCyan,
    HatchQuantumViolet,
    MetaOrbitalMinimal,
}

impl SciFiTheme {
    pub fn all() -> [Self; 3] {
        [
            Self::SentinelCyberCyan,
            Self::HatchQuantumViolet,
            Self::MetaOrbitalMinimal,
        ]
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::SentinelCyberCyan => "Andreunix",
            Self::HatchQuantumViolet => "Violeta",
            Self::MetaOrbitalMinimal => "Meia-noite",
        }
    }

    pub fn palette(&self) -> ThemePalette {
        match self {
            Self::SentinelCyberCyan => ThemePalette {
                bg_deep: Color32::from_rgb(24, 32, 38),
                bg_panel: Color32::from_rgb(18, 26, 32),
                bg_card: Color32::from_rgb(30, 41, 49),
                bg_card_elevated: Color32::from_rgb(40, 55, 66),
                accent: Color32::from_rgb(69, 197, 249),
                accent_dim: Color32::from_rgba_unmultiplied(159, 193, 214, 48),
                secondary: Color32::from_rgb(113, 201, 241),
                warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(255, 132, 135),
                success: Color32::from_rgb(104, 218, 173),
                text_primary: Color32::from_rgb(245, 242, 235),
                text_muted: Color32::from_rgb(173, 193, 204),
                grid_line: Color32::from_rgba_unmultiplied(136, 167, 186, 12),
            },
            Self::HatchQuantumViolet => ThemePalette {
                bg_deep: Color32::from_rgb(9, 6, 20),
                bg_panel: Color32::from_rgb(16, 11, 34),
                bg_card: Color32::from_rgb(22, 16, 46),
                bg_card_elevated: Color32::from_rgb(31, 22, 62),
                accent: Color32::from_rgb(205, 162, 255),
                accent_dim: Color32::from_rgba_unmultiplied(157, 78, 221, 65),
                secondary: Color32::from_rgb(254, 164, 210),
                warning: Color32::from_rgb(255, 190, 59),
                danger: Color32::from_rgb(255, 56, 100),
                success: Color32::from_rgb(0, 245, 212),
                text_primary: Color32::from_rgb(245, 238, 255),
                text_muted: Color32::from_rgb(168, 146, 208),
                grid_line: Color32::from_rgba_unmultiplied(157, 78, 221, 18),
            },
            Self::MetaOrbitalMinimal => ThemePalette {
                bg_deep: Color32::from_rgb(11, 15, 23),
                bg_panel: Color32::from_rgb(17, 24, 39),
                bg_card: Color32::from_rgb(22, 31, 48),
                bg_card_elevated: Color32::from_rgb(30, 41, 62),
                accent: Color32::from_rgb(113, 201, 241),
                accent_dim: Color32::from_rgba_unmultiplied(0, 100, 224, 70),
                secondary: Color32::from_rgb(131, 175, 255),
                warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(239, 68, 68),
                success: Color32::from_rgb(16, 185, 129),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_muted: Color32::from_rgb(148, 163, 184),
                grid_line: Color32::from_rgba_unmultiplied(113, 201, 241, 14),
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg_deep: Color32,
    pub bg_panel: Color32,
    pub bg_card: Color32,
    pub bg_card_elevated: Color32,
    pub accent: Color32,
    pub accent_dim: Color32,
    pub secondary: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub grid_line: Color32,
}

pub const BLUE: Color32 = Color32::from_rgb(14, 165, 233);
pub const INK: Color32 = Color32::from_rgb(9, 24, 33);
pub const GAP: f32 = 8.;
pub const RADIUS: u8 = 8;
pub const LOGO: &[u8] = include_bytes!("../../assets/andreunix.png");

fn heading() -> egui::FontFamily {
    egui::FontFamily::Name("Space Grotesk".into())
}
pub fn title(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text).font(FontId::new(size, heading()))
}
pub fn fonts(ctx: &egui::Context) {
    use egui::{FontData, FontDefinitions, FontFamily};
    let mut fonts = FontDefinitions::default();
    for (name, family, data) in [
        (
            "Jakarta",
            FontFamily::Proportional,
            include_bytes!("../../assets/fonts/PlusJakartaSans-Medium.ttf").as_slice(),
        ),
        (
            "JetBrains",
            FontFamily::Monospace,
            include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf").as_slice(),
        ),
        (
            "Grotesk",
            heading(),
            include_bytes!("../../assets/fonts/SpaceGrotesk-Bold.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(data).into());
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, name.into());
    }
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.get_mut(&heading()).unwrap().extend(fallback);
    ctx.set_fonts(fonts);
}
pub fn logo(ctx: &egui::Context) -> egui::TextureHandle {
    let img = image::load_from_memory(LOGO)
        .expect("emblema PNG incorporado")
        .to_rgba8();
    ctx.load_texture(
        "Andreunix",
        egui::ColorImage::from_rgba_unmultiplied([img.width() as _, img.height() as _], &img),
        egui::TextureOptions::LINEAR,
    )
}

pub fn apply_egui_visuals(ctx: &egui::Context, p: &ThemePalette) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = p.bg_deep;
    v.window_fill = p.bg_panel;
    v.window_stroke = Stroke::new(1_f32, p.accent_dim);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 1,
        color: Color32::from_black_alpha(85),
    };
    v.extreme_bg_color = p.bg_panel;
    v.faint_bg_color = p.bg_card;
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = Color32::from_rgb(19, 84, 118);
    v.selection.stroke = Stroke::new(1.5_f32, p.accent);
    for (w, fill, edge, fg) in [
        (
            &mut v.widgets.noninteractive,
            p.bg_card,
            p.accent_dim,
            p.text_primary,
        ),
        (
            &mut v.widgets.inactive,
            p.bg_card_elevated,
            p.accent_dim,
            p.text_primary,
        ),
        (
            &mut v.widgets.hovered,
            p.bg_card_elevated,
            p.accent,
            p.accent,
        ),
        (
            &mut v.widgets.active,
            p.bg_panel,
            p.text_primary,
            p.text_primary,
        ),
        (&mut v.widgets.open, p.bg_panel, p.accent, p.accent),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(if edge == p.accent_dim { 1. } else { 1.6_f32 }, edge);
        w.fg_stroke = Stroke::new(1.4_f32, fg);
        w.corner_radius = CornerRadius::same(5);
    }
    ctx.style_mut(|s| {
        s.visuals = v;
        s.animation_time = 0.11;
        s.spacing.item_spacing = egui::vec2(GAP, 6.);
        s.spacing.interact_size = egui::vec2(32., 28.);
        s.spacing.button_padding = egui::vec2(10., 5.);
        s.text_styles
            .insert(egui::TextStyle::Heading, FontId::new(22., heading()));
        s.text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(13.5));
        s.text_styles
            .insert(egui::TextStyle::Monospace, FontId::monospace(13.));
    });
}

pub fn chamfered_card(
    ui: &mut Ui,
    p: &ThemePalette,
    tag: &str,
    border: Option<Color32>,
    add_contents: impl FnOnce(&mut Ui),
) {
    let width = ui.available_width();
    egui::Frame::NONE
        .fill(p.bg_card)
        .stroke(Stroke::new(1_f32, p.accent_dim))
        .corner_radius(RADIUS)
        .inner_margin(egui::Margin::symmetric(13, 11))
        .show(ui, |ui| {
            ui.set_width((width - 28.).max(40.));
            if !tag.is_empty() {
                ui.label(title(tag, 17.).color(border.unwrap_or(p.text_primary)));
                ui.add_space(3.);
            }
            add_contents(ui);
        });
}
pub fn draw_jane_neural_orb(
    ui: &mut Ui,
    size: f32,
    state: AgentRuntimeState,
    palette: &ThemePalette,
    time: f64,
) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let mood = match state {
        AgentRuntimeState::Processing => crate::nexo::Mood::Busy,
        AgentRuntimeState::SentinelAlert => crate::nexo::Mood::Alert,
        AgentRuntimeState::Sleeping => crate::nexo::Mood::Rest,
        _ => crate::nexo::Mood::Ready,
    };
    crate::nexo::draw(
        ui,
        r,
        palette,
        mood,
        time > 0.
            && !ui.ctx().data(|d| {
                d.get_temp::<bool>(egui::Id::new("nexo-reduce"))
                    .unwrap_or_default()
            }),
    );
}

/// Pinta um badge tático compacto.
pub fn draw_tactical_badge(ui: &mut Ui, label: &str, color: Color32, palette: &ThemePalette) {
    let font = FontId::monospace(12.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, color);
    let desired = galley.size() + Vec2::new(22.0, 8.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());

    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26);
    ui.painter().rect_filled(rect, CornerRadius::same(3), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0_f32, color),
        StrokeKind::Inside,
    );
    ui.painter()
        .circle_filled(Pos2::new(rect.left() + 6.5, rect.center().y), 2.5, color);
    ui.painter().galley(
        Pos2::new(rect.left() + 12.0, rect.center().y - galley.size().y * 0.5),
        galley,
        palette.text_primary,
    );
}

pub fn wrapped_label(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    let job = egui::text::LayoutJob::simple(
        text.to_string(),
        FontId::proportional(size),
        color,
        ui.available_width().max(40.0),
    );
    ui.label(job);
}
