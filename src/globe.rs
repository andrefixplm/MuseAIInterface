//! Globo do BESTMIND. As ligações vêm do índice local da fonte ativa.
use crate::{
    bestmind::{Config, Hit, Job, Project},
    ui::theme::ThemePalette,
};
use anyhow::{ensure, Context, Result};
use egui::{pos2, vec2, Align2, Color32, FontId, RichText, Sense, Stroke, Ui};
use serde::Deserialize;
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
    path::PathBuf,
};

#[derive(Deserialize)]
struct Link {
    source: i64,
    target: i64,
}
#[derive(Deserialize)]
struct Payload {
    nodes: Vec<Hit>,
    edges: Vec<Link>,
    truncated: bool,
}
#[derive(Default)]
pub struct Graph {
    pub nodes: Vec<Hit>,
    pub edges: Vec<(usize, usize)>,
    truncated: bool,
}
impl Payload {
    fn visible(self, p: &Project) -> Graph {
        let tag = format!("muse-{}", p.id);
        let nodes: Vec<_> = self
            .nodes
            .into_iter()
            .filter(|n| {
                n.repo_id == p.source && !n.tags.iter().any(|s| s.starts_with("muse-") && s != &tag)
            })
            .collect();
        let ids: HashMap<_, _> = nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let mut edges: Vec<_> = self
            .edges
            .iter()
            .filter_map(|link| {
                let (a, b) = (*ids.get(&link.source)?, *ids.get(&link.target)?);
                (a != b).then_some((a.min(b), a.max(b)))
            })
            .collect();
        edges.sort_unstable();
        edges.dedup();
        Graph {
            nodes,
            edges,
            truncated: self.truncated,
        }
    }
}

// O MCP 0.4 fornece a indexação e a leitura das notas. O grafo é uma rota
// HTTP autenticada do mesmo servidor. A conexão fica no loopback, sem proxy.
pub async fn load(cfg: &Config, p: &Project) -> Result<Graph> {
    ensure!(
        !p.source.is_empty()
            && !p.id.is_empty()
            && (if cfg.mini() {
                p.provider == "|"
            } else {
                p.provider == cfg.identity()
            }),
        "Vincule a fonte deste projeto em Configurar."
    );
    let path = if cfg.config.is_empty() {
        let local = cfg
            .path()
            .parent()
            .context("Pasta do BESTMIND ausente")?
            .join("data");
        let dir = if local.is_dir() {
            local
        } else {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA ausente")?)
                .join("BestMind")
        };
        dir.join("config.toml")
    } else {
        PathBuf::from(&cfg.config)
    };
    let doc = std::fs::read_to_string(&path)
        .context("Escolha o config.toml do BESTMIND local.")?
        .parse::<toml::Value>()?;
    let server = doc
        .get("server")
        .context("Falta a seção server no config.toml.")?;
    let port = server
        .get("port")
        .and_then(|v| v.as_integer())
        .unwrap_or(7788);
    let host = server
        .get("host")
        .and_then(|v| v.as_str())
        .unwrap_or("127.0.0.1");
    ensure!(
        (1..=65535).contains(&port) && matches!(host, "localhost" | "127.0.0.1"),
        "O globo requer um servidor BESTMIND local."
    );
    let file = server
        .get("token_file")
        .and_then(|v| v.as_str())
        .unwrap_or("data/token");
    let token_path = path.parent().context("Configuração sem pasta")?.join(file);
    let env = if cfg.mini() {
        "MUSE_MINI_SECRET"
    } else {
        "BESTMIND_TOKEN"
    };
    let token = std::env::var(env)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::fs::read_to_string(token_path).ok())
        .context("Abra o BESTMIND local e confira o acesso ao grafo.")?;
    let mut url = reqwest::Url::parse(&format!("http://127.0.0.1:{port}/api/brains/"))?;
    url.path_segments_mut()
        .unwrap()
        .pop_if_empty()
        .push(&p.brain)
        .push("graph");
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let payload = client
        .get(url)
        .bearer_auth(token.trim())
        .query(&[
            ("level", "notes"),
            ("repo", p.source.as_str()),
            ("limit", "500"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json::<Payload>()
        .await
        .context("O servidor não retornou o grafo de notas.")?;
    Ok(payload.visible(p))
}

pub struct Globe {
    pub graph: Option<Graph>,
    pub note: Option<Hit>,
    selected: Option<usize>,
    query: String,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    drag: Option<egui::Pos2>,
}
impl Default for Globe {
    fn default() -> Self {
        Self {
            graph: None,
            note: None,
            selected: None,
            query: String::new(),
            yaw: 0.28,
            pitch: -0.18,
            zoom: 1.,
            drag: None,
        }
    }
}
impl Globe {
    pub fn replace(&mut self, g: Graph) {
        self.selected = None;
        self.note = None;
        self.graph = Some(g);
    }
    pub fn receive(&mut self, n: Hit) {
        if let Some(hit) = self
            .graph
            .as_ref()
            .and_then(|g| g.nodes.get(self.selected?))
        {
            if hit.id == n.id && hit.rel_path == n.rel_path && n.repo_id == hit.repo_id {
                self.note = Some(n);
            }
        }
    }
    pub fn ui(&mut self, ui: &mut Ui, p: &ThemePalette) -> Option<Job> {
        let Some(g) = &self.graph else {
            return ui.button("Carregar globo").clicked().then_some(Job::Graph);
        };
        let mut reload = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!(
                "{} notas  ·  {} conexões",
                g.nodes.len(),
                g.edges.len()
            ));
            reload = ui.small_button("Atualizar").clicked();
            if ui.small_button("−").clicked() {
                self.zoom = (self.zoom - 0.15).max(0.65);
            }
            if ui.small_button("+").clicked() {
                self.zoom = (self.zoom + 0.15).min(2.5);
            }
            if ui.small_button("Girar ←").clicked() {
                self.yaw -= PI / 6.;
            }
            if ui.small_button("Girar →").clicked() {
                self.yaw += PI / 6.;
            }
            if ui.small_button("Centralizar").clicked() {
                self.zoom = 1.;
                self.yaw = 0.28;
                self.pitch = -0.18;
            }
        });
        if reload {
            return Some(Job::Graph);
        }
        if g.truncated {
            ui.colored_label(p.warning, "Amostra das primeiras 500 notas da fonte.");
        }
        if g.nodes.is_empty() {
            ui.label("Adicione notas à fonte deste projeto e clique em Atualizar.");
            return None;
        }
        let width = ui.available_width();
        let wide = width >= 490.;
        let canvas = if wide { width * 0.60 } else { width };
        let mut pick = None;
        let mut draw = |ui: &mut Ui, pick: &mut Option<usize>| {
            let (r, response) = ui.allocate_exact_size(
                vec2(
                    canvas,
                    canvas.clamp(220., if self.selected.is_some() { 258. } else { 344. }),
                ),
                Sense::click_and_drag(),
            );
            // Alguns drivers entregam o pressionamento, o arraste e a soltura
            // no mesmo quadro. Some os deltas inclusive no evento de soltura.
            let mut drag = egui::Vec2::ZERO;
            let region = r.intersect(ui.clip_rect());
            let layer = ui.layer_id();
            let events = ui.input(|i| i.events.clone());
            for event in events {
                match event {
                    egui::Event::PointerButton {
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        pos,
                        ..
                    } => {
                        self.drag = (region.contains(pos)
                            && ui.ctx().layer_id_at(pos) == Some(layer))
                        .then_some(pos);
                    }
                    egui::Event::PointerMoved(pos) => {
                        if let Some(last) = &mut self.drag {
                            drag += pos - *last;
                            *last = pos;
                        }
                    }
                    egui::Event::PointerButton {
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        pos,
                        ..
                    } => {
                        if let Some(last) = self.drag.take() {
                            drag += pos - last;
                        }
                    }
                    egui::Event::PointerGone | egui::Event::WindowFocused(false) => {
                        self.drag = None
                    }
                    _ => {}
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                self.drag = None;
            }
            self.yaw += drag.x * 0.012;
            self.pitch = (self.pitch + drag.y * 0.012).clamp(-PI / 2., PI / 2.);
            let pen = ui.painter_at(r);
            let c = r.center();
            let radius = (r.width().min(r.height()) * 0.39) * self.zoom;
            let project = |a: f32, h: f32| {
                let (sa, ca) = (a + self.yaw).sin_cos();
                let (sp, cp) = self.pitch.sin_cos();
                let d = (1. - h * h).max(0.).sqrt();
                let z = d * ca * cp - h * sp;
                (c + vec2(d * sa, h * cp + d * ca * sp) * radius, z)
            };
            pen.rect_filled(r, 10., p.bg_deep);
            pen.circle_filled(c, radius, p.bg_card);
            pen.circle_stroke(c, radius, Stroke::new(1_f32, p.accent.gamma_multiply(0.6)));
            for axis in 0..14 {
                let mut last = None;
                for i in 0..=64 {
                    let t = i as f32 / 64.;
                    let (pt, z) = if axis < 8 {
                        project(axis as f32 * TAU / 8., (t * PI).cos())
                    } else {
                        project(t * TAU, (axis - 8) as f32 * 0.32 - 0.8)
                    };
                    if let Some(prev) = last {
                        pen.line_segment(
                            [prev, pt],
                            Stroke::new(
                                0.8_f32,
                                p.accent.gamma_multiply(if z > 0. { 0.22 } else { 0.07 }),
                            ),
                        );
                    }
                    last = Some(pt);
                }
            }
            let n = g.nodes.len();
            let points: Vec<_> = (0..n)
                .map(|i| {
                    let h = ((i as f32 + 0.5) * 2. / n as f32 - 1.) * if n < 6 { 0.77 } else { 1. };
                    project(i as f32 * 2.399963, h)
                })
                .collect();
            let cursor = response.hover_pos();
            let hover = cursor.and_then(|pos| {
                points
                    .iter()
                    .enumerate()
                    .filter_map(|(i, (pt, z))| {
                        let d = pt.distance(pos);
                        (d < 13.).then_some((i, d - z * 0.5))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|t| t.0)
            });
            if response.clicked() {
                *pick = hover;
            }
            let active = hover.or(self.selected);
            let mut neighbors = vec![false; n];
            for &(a, b) in &g.edges {
                let on = active == Some(a) || active == Some(b);
                if on {
                    neighbors[a] = true;
                    neighbors[b] = true;
                }
                pen.line_segment(
                    [points[a].0, points[b].0],
                    Stroke::new(
                        if on { 2_f32 } else { 1.2 },
                        if on {
                            p.warning
                        } else {
                            p.accent
                                .gamma_multiply(if active.is_some() { 0.22 } else { 0.68 })
                        },
                    ),
                );
            }
            let mut order: Vec<_> = (0..n).collect();
            order.sort_by(|&a, &b| points[a].1.total_cmp(&points[b].1));
            for i in order {
                let (pt, z) = points[i];
                let on = active == Some(i);
                let color = if on {
                    p.warning
                } else if neighbors[i] {
                    p.success
                } else {
                    p.accent
                };
                let size = if on {
                    6.5
                } else {
                    (5. - n as f32 * 0.01).max(2.) + z
                };
                pen.circle_filled(pt, size + 3., color.gamma_multiply(0.2));
                pen.circle_filled(
                    pt,
                    size,
                    color.gamma_multiply(if on { 1. } else { 0.78 + z * 0.21 }),
                );
                pen.circle_filled(pt, size * 0.34, Color32::WHITE);
            }
            if let Some(i) = self.selected {
                let (pt, _) = points[i];
                let title = g.nodes[i].title.chars().take(26).collect::<String>();
                let label = pen.layout_no_wrap(title, FontId::proportional(13.), p.text_primary);
                let at = pos2(
                    (pt.x - label.size().x / 2.).clamp(
                        r.left() + 6.,
                        (r.right() - label.size().x - 6.).max(r.left() + 6.),
                    ),
                    (pt.y - 31.).max(r.top() + 5.),
                );
                pen.rect_filled(
                    egui::Rect::from_min_size(at, label.size()).expand(3.),
                    4.,
                    p.bg_panel,
                );
                pen.galley(at, label, p.text_primary);
            }
            if let Some(i) = hover {
                response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(&g.nodes[i].title);
            }
            pen.text(
                pos2(r.center().x, r.bottom() - 12.),
                Align2::CENTER_CENTER,
                "Arraste para girar  ·  Clique para ler",
                FontId::proportional(12.),
                p.text_muted,
            );
        };
        if wide {
            ui.horizontal_top(|ui| {
                draw(ui, &mut pick);
                ui.vertical(|ui| {
                    if let Some(i) = list(ui, g, &mut self.query, self.selected, p) {
                        pick = Some(i);
                    }
                });
            });
        } else {
            draw(ui, &mut pick);
            if let Some(i) = list(ui, g, &mut self.query, self.selected, p) {
                pick = Some(i);
            }
        }
        if g.edges.is_empty() {
            ui.label("Use [[Nome da nota]] em Markdown para criar uma conexão.");
        }
        if let Some(i) = pick {
            self.selected = Some(i);
            self.note = None;
            self.yaw = -(i as f32) * 2.399963;
            let h = ((i as f32 + 0.5) * 2. / g.nodes.len() as f32 - 1.)
                * if g.nodes.len() < 6 { 0.77 } else { 1. };
            self.pitch = -h.asin();
            return Some(Job::GlobeNote(g.nodes[i].id));
        }
        if let Some(n) = &self.note {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong(&n.title);
                ui.small(&n.rel_path);
            });
            let body = n.body.trim_start();
            let text = body
                .split_once('\n')
                .filter(|(line, _)| line.strip_prefix("# ").is_some_and(|s| s.trim() == n.title))
                .map_or(body, |(_, rest)| rest.trim_start());
            ui.label(text);
        }
        None
    }
}
fn list(
    ui: &mut Ui,
    g: &Graph,
    query: &mut String,
    selected: Option<usize>,
    p: &ThemePalette,
) -> Option<usize> {
    let mut pick = None;
    let w = ui.available_width();
    ui.add(
        egui::TextEdit::singleline(query)
            .hint_text("Localizar nota")
            .desired_width(w),
    );
    let filter = query.trim().to_lowercase();
    let mut ids = Vec::new();
    if let Some(i) = selected {
        ui.label(RichText::new("Conexões da nota").color(p.accent));
        for &(a, b) in &g.edges {
            if i == a {
                ids.push(b);
            } else if i == b {
                ids.push(a);
            }
        }
        if ids.is_empty() {
            ui.small("Nenhuma ligação direta.");
        }
    }
    let linked = ids.len();
    let mut seen = vec![false; g.nodes.len()];
    for &i in &ids {
        seen[i] = true;
    }
    ids.extend((0..g.nodes.len()).filter(|&i| !seen[i]));
    egui::ScrollArea::vertical()
        .id_salt("notas-globo")
        .max_height(if selected.is_some() { 198. } else { 276. })
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(w));
            let mut found = false;
            for (k, i) in ids.into_iter().enumerate() {
                if k == linked && selected.is_some() {
                    ui.separator();
                    ui.small("Demais notas");
                }
                let n = &g.nodes[i];
                if !filter.is_empty()
                    && !n.title.to_lowercase().contains(&filter)
                    && !n.rel_path.to_lowercase().contains(&filter)
                {
                    continue;
                }
                found = true;
                let title = if n.title.is_empty() {
                    &n.rel_path
                } else {
                    &n.title
                };
                if ui
                    .add(egui::SelectableLabel::new(selected == Some(i), title))
                    .on_hover_text(&n.rel_path)
                    .clicked()
                {
                    pick = Some(i);
                }
            }
            if !found {
                ui.small("Nenhuma nota encontrada.");
            }
        });
    pick
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gira_com_arraste_rapido_e_continuo() {
        use egui::{Event, Modifiers, PointerButton, RawInput, Rect};
        let ctx = egui::Context::default();
        let palette = crate::ui::theme::SciFiTheme::SentinelCyberCyan.palette();
        let mut globe = Globe::default();
        globe.replace(Graph {
            nodes: vec![Hit::default()],
            ..Default::default()
        });
        let mut frame = |events| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(650., 550.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        globe.ui(ui, &palette);
                    });
                },
            );
            globe.yaw
        };
        let button = |x, pressed| Event::PointerButton {
            pos: pos2(x, 150.),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let a = frame(vec![]);
        let b = frame(vec![
            button(110., true),
            Event::PointerMoved(pos2(190., 150.)),
            button(190., false),
        ]);
        assert!(b > a + 0.5);
        frame(vec![button(190., true)]);
        frame(vec![Event::PointerMoved(pos2(140., 150.))]);
        let c = frame(vec![button(110., false)]);
        assert!((c - a).abs() < 0.001);
    }

    #[test]
    fn isola_projetos_e_remove_linhas_duplicadas() {
        let n = |id, repo: &str, tags: Vec<String>| Hit {
            id,
            repo_id: repo.into(),
            tags,
            ..Default::default()
        };
        let payload = Payload {
            nodes: vec![
                n(10, "notas", vec![]),
                n(13, "notas", vec!["muse-a".into()]),
                n(17, "notas", vec!["muse-b".into()]),
                n(24, "privada", vec![]),
            ],
            edges: [(10, 13), (13, 10), (10, 17), (24, 10), (10, 10)]
                .map(|(source, target)| Link { source, target })
                .into_iter()
                .collect(),
            truncated: false,
        };
        let graph = payload.visible(&Project {
            id: "a".into(),
            source: "notas".into(),
            ..Default::default()
        });
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.edges, vec![(0, 1)]);
    }
}
