//! Dessin d'une scène, partagé entre la régie (`gm = true`) et l'écran joueurs.
use crate::model::{Scene, SceneKind};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

/// Taille de carte quand la scène n'a pas encore d'image.
const BLANK: Vec2 = Vec2::new(1400.0, 1000.0);

/// Placement de la carte à l'écran : pixels de carte → pixels écran.
#[derive(Clone, Copy)]
pub struct View {
    pub rect: Rect,
    pub scale: f32,
}

impl View {
    /// Ajuste une carte de taille `size` dans `avail` sans la déformer.
    pub fn fit(avail: Rect, size: Vec2) -> Self {
        let scale = (avail.width() / size.x).min(avail.height() / size.y);
        Self { rect: Rect::from_center_size(avail.center(), size * scale), scale }
    }
    /// Placement d'une scène dont l'image (si chargée) est `tex`.
    pub fn for_scene(avail: Rect, tex: Option<&egui::TextureHandle>) -> Self {
        Self::fit(avail, tex.map_or(BLANK, |t| t.size_vec2()))
    }
    pub fn to_screen(&self, p: [f32; 2]) -> Pos2 {
        self.rect.min + Vec2::from(p) * self.scale
    }
    pub fn to_map(&self, p: Pos2) -> [f32; 2] {
        ((p - self.rect.min) / self.scale).into()
    }
}

pub fn draw_scene(painter: &egui::Painter, view: View, scene: &Scene, tex: Option<&egui::TextureHandle>, gm: bool) {
    match tex {
        Some(t) => {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            painter.image(t.id(), view.rect, uv, Color32::WHITE);
        }
        None => {
            painter.rect_filled(view.rect, 0.0, Color32::from_gray(45));
        }
    }
    if scene.kind == SceneKind::Image {
        return;
    }

    let g = &scene.grid;
    if g.show && g.px_per_cell >= 2.0 {
        let step = g.px_per_cell * view.scale;
        let stroke = Stroke::new(1.0, Color32::from_black_alpha(110));
        // première ligne visible : offset ramené dans [0, step)
        let start = |o: f32| (o.rem_euclid(g.px_per_cell)) * view.scale;
        let mut x = view.rect.left() + start(g.offset[0]);
        while x <= view.rect.right() {
            painter.vline(x, view.rect.y_range(), stroke);
            x += step;
        }
        let mut y = view.rect.top() + start(g.offset[1]);
        while y <= view.rect.bottom() {
            painter.hline(view.rect.x_range(), y, stroke);
            y += step;
        }
    }

    for t in &scene.tokens {
        if t.hidden && !gm {
            continue; // les joueurs ne voient jamais un élément masqué
        }
        let c = view.to_screen(t.pos);
        let r = g.px_per_cell * t.size * view.scale * 0.45;
        let [red, green, blue] = t.color;
        let col = Color32::from_rgb(red, green, blue);
        let col = if t.hidden { col.gamma_multiply(0.35) } else { col };
        painter.circle(c, r, col, Stroke::new(2.0, Color32::WHITE));
        if gm {
            painter.text(c + Vec2::new(0.0, r + 2.0), egui::Align2::CENTER_TOP, &t.name, Default::default(), Color32::WHITE);
        }
    }
}
