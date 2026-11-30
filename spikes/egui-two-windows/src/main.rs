// SPIKE JETABLE : vérifie qu'egui tient le modèle "régie + écran joueurs" (2 fenêtres, état partagé).
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, TextureHandle, Vec2};

const MAP_W: usize = 1400;
const MAP_H: usize = 1000;

#[derive(Clone)]
struct Token {
    name: &'static str,
    pos: Pos2, // en pixels de carte
    color: Color32,
    hidden: bool,
}

#[derive(Clone)]
struct Scene {
    tokens: Vec<Token>,
    blackout: bool,
}

struct App {
    map: Option<TextureHandle>,
    px_per_cell: f32,
    meters_per_cell: f32,
    live: Scene,
    frozen: Option<Scene>, // Some = écran joueurs figé sur cet instantané
    dragging: Option<usize>,
    monitor: usize,
    player_fullscreen: bool,
}

impl App {
    fn new() -> Self {
        let t = |name, x, y, color, hidden| Token { name, pos: Pos2::new(x, y), color, hidden };
        Self {
            map: None,
            px_per_cell: 50.0,
            meters_per_cell: 1.0,
            live: Scene {
                tokens: vec![
                    t("Guerrier", 300.0, 400.0, Color32::from_rgb(60, 120, 230), false),
                    t("Mage", 360.0, 460.0, Color32::from_rgb(160, 80, 220), false),
                    t("Gobelin (embuscade)", 900.0, 500.0, Color32::from_rgb(200, 40, 40), true),
                ],
                blackout: false,
            },
            frozen: None,
            dragging: None,
            monitor: 0,
            player_fullscreen: false,
        }
    }

    fn map_texture(&mut self, ctx: &egui::Context) -> egui::TextureId {
        self.map
            .get_or_insert_with(|| {
                // carte procédurale : dalles de pierre + "salles"
                let mut px = vec![Color32::BLACK; MAP_W * MAP_H];
                for y in 0..MAP_H {
                    for x in 0..MAP_W {
                        let room = (x / 350 + y / 250) % 2 == 0;
                        let n = (((x * 7 + y * 13) ^ (x * y)) % 23) as u8;
                        px[y * MAP_W + x] = if room {
                            Color32::from_rgb(110 + n, 100 + n, 85 + n)
                        } else {
                            Color32::from_rgb(70 + n, 75 + n, 70 + n)
                        };
                    }
                }
                let img = egui::ColorImage::new([MAP_W, MAP_H], px);
                ctx.load_texture("map", img, Default::default())
            })
            .id()
    }
}

/// Rectangle écran où la carte est affichée (ajustée sans déformation).
fn fit(avail: Rect) -> (Rect, f32) {
    let s = (avail.width() / MAP_W as f32).min(avail.height() / MAP_H as f32);
    let r = Rect::from_center_size(avail.center(), Vec2::new(MAP_W as f32, MAP_H as f32) * s);
    (r, s)
}

fn draw_map(
    painter: &egui::Painter,
    tex: egui::TextureId,
    rect: Rect,
    scale: f32,
    px_per_cell: f32,
    scene: &Scene,
    gm: bool,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(tex, rect, uv, Color32::WHITE);
    // grille automatique
    let step = px_per_cell * scale;
    let grid = Stroke::new(1.0, Color32::from_black_alpha(110));
    let mut x = rect.left();
    while x <= rect.right() {
        painter.vline(x, rect.y_range(), grid);
        x += step;
    }
    let mut y = rect.top();
    while y <= rect.bottom() {
        painter.hline(rect.x_range(), y, grid);
        y += step;
    }
    for t in &scene.tokens {
        if t.hidden && !gm {
            continue; // les joueurs ne voient jamais un élément masqué
        }
        let c = rect.min + t.pos.to_vec2() * scale;
        let col = if t.hidden { t.color.gamma_multiply(0.35) } else { t.color };
        painter.circle(c, step * 0.45, col, Stroke::new(2.0, Color32::WHITE));
        if gm {
            painter.text(c + Vec2::new(0.0, step * 0.6), egui::Align2::CENTER_TOP, t.name, Default::default(), Color32::WHITE);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let tex = self.map_texture(&ctx);

        egui::Panel::left("ctrl").show(ui, |ui| {
            ui.heading("Régie");
            ui.add(egui::Slider::new(&mut self.px_per_cell, 10.0..=150.0).text("px / case"));
            ui.add(egui::Slider::new(&mut self.meters_per_cell, 0.5..=3.0).text("m / case"));
            ui.separator();
            for t in &mut self.live.tokens {
                ui.checkbox(&mut t.hidden, format!("masquer {}", t.name));
            }
            ui.separator();
            ui.checkbox(&mut self.live.blackout, "Écran noir");
            let mut freeze = self.frozen.is_some();
            if ui.checkbox(&mut freeze, "Figer l'écran joueurs").changed() {
                self.frozen = freeze.then(|| self.live.clone());
            }
            ui.separator();
            ui.add(egui::DragValue::new(&mut self.monitor).range(0..=8).prefix("écran n° "));
            ui.checkbox(&mut self.player_fullscreen, "Plein écran joueurs");
            ui.separator();
            ui.label("Glisser-déposer les jetons sur la carte.");
        });

        egui::CentralPanel::default().show(ui, |ui| {
            let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::drag());
            let (rect, s) = fit(resp.rect);
            if resp.drag_started() {
                if let Some(p) = resp.interact_pointer_pos() {
                    self.dragging = self.live.tokens.iter().position(|t| {
                        (rect.min + t.pos.to_vec2() * s).distance(p) < self.px_per_cell * s * 0.5
                    });
                }
            }
            if let (Some(i), Some(p)) = (self.dragging, resp.interact_pointer_pos()) {
                self.live.tokens[i].pos = ((p - rect.min) / s).to_pos2();
            }
            if resp.drag_stopped() {
                // accroche au centre de la case
                if let Some(i) = self.dragging.take() {
                    let c = self.px_per_cell;
                    let p = &mut self.live.tokens[i].pos;
                    *p = Pos2::new(((p.x / c).floor() + 0.5) * c, ((p.y / c).floor() + 0.5) * c);
                }
            }
            draw_map(&painter, tex, rect, s, self.px_per_cell, &self.live, true);
        });

        // --- Fenêtre joueurs : même état, rendu filtré ---
        let mut vb = egui::ViewportBuilder::default()
            .with_title("Écran joueurs")
            .with_inner_size([900.0, 650.0]);
        if self.player_fullscreen {
            vb = vb.with_monitor(self.monitor).with_fullscreen(true);
        }
        let scene = self.frozen.clone().unwrap_or_else(|| self.live.clone());
        let px = self.px_per_cell;
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("players"), vb, |ui, _| {
            let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::hover());
            painter.rect_filled(resp.rect, 0.0, Color32::BLACK);
            if !scene.blackout {
                let (rect, s) = fit(resp.rect);
                draw_map(&painter, tex, rect, s, px, &scene, false);
            }
        });
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "Régie — spike",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]),
            ..Default::default()
        },
        Box::new(|_| Ok(Box::new(App::new()))),
    )
}
