//! Dessin d'une scène, partagé entre la régie (`gm = true`) et l'écran joueurs.
use crate::fog::{self, Zone};
use crate::model::{Scene, SceneKind};
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, TextureHandle, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Taille de carte quand la scène n'a pas encore d'image.
const BLANK: Vec2 = Vec2::new(1400.0, 1000.0);
/// Résolution max (côté le plus long) du masque de brouillard ; le filtrage linéaire adoucit les bords.
const FOG_RES: f32 = 512.0;

/// Placement de la carte à l'écran : pixels de carte → pixels écran.
#[derive(Clone, Copy)]
pub struct View {
    pub rect: Rect,
    pub scale: f32,
}

impl View {
    /// Ajuste une carte de taille `size` dans `avail` sans la déformer, puis applique zoom et décalage.
    pub fn fit(avail: Rect, size: Vec2, zoom: f32, pan: Vec2) -> Self {
        let scale = (avail.width() / size.x).min(avail.height() / size.y) * zoom;
        Self { rect: Rect::from_center_size(avail.center() + pan, size * scale), scale }
    }
    pub fn to_screen(&self, p: [f32; 2]) -> Pos2 {
        self.rect.min + Vec2::from(p) * self.scale
    }
    pub fn to_map(&self, p: Pos2) -> [f32; 2] {
        ((p - self.rect.min) / self.scale).into()
    }
}

struct FogEntry {
    zones: Vec<Zone>,
    brush: Vec<[f32; 3]>,
    size: Vec2,
    tex: TextureHandle,
}

/// Textures du dossier de campagne et masques de brouillard, partagés par toutes les fenêtres.
pub struct Assets {
    dir: Option<PathBuf>,
    /// `None` = échec de chargement (non réessayé).
    images: HashMap<String, Option<TextureHandle>>,
    /// Quelques masques récents (scène en direct, figée, suivante).
    fogs: Vec<FogEntry>,
}

impl Assets {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self { dir, images: HashMap::new(), fogs: Vec::new() }
    }

    pub fn forget(&mut self, rel: &str) {
        self.images.remove(rel);
    }

    pub fn image(&mut self, ctx: &egui::Context, rel: Option<&str>) -> Option<TextureHandle> {
        let (dir, rel) = (self.dir.as_deref()?, rel?);
        self.images.entry(rel.to_owned()).or_insert_with(|| load_image(ctx, dir, rel)).clone()
    }

    /// Taille de la carte (celle de l'image de fond).
    pub fn map_size(&mut self, ctx: &egui::Context, scene: &Scene) -> Vec2 {
        self.image(ctx, scene.image.as_deref()).map_or(BLANK, |t| t.size_vec2())
    }

    fn fog(&mut self, ctx: &egui::Context, scene: &Scene, size: Vec2) -> TextureHandle {
        let same = |e: &FogEntry| e.size == size && e.zones == scene.zones && e.brush == scene.fog.brush;
        if let Some(e) = self.fogs.iter().find(|e| same(e)) {
            return e.tex.clone();
        }
        let k = (size.x.max(size.y) / FOG_RES).max(1.0);
        let (w, h) = ((size.x / k).ceil() as usize, (size.y / k).ceil() as usize);
        let px = fog::mask(&scene.zones, &scene.fog.brush, w, h, k).into_iter().map(Color32::from_black_alpha).collect();
        let tex = ctx.load_texture("fog", egui::ColorImage::new([w, h], px), Default::default());
        self.fogs.insert(0, FogEntry { zones: scene.zones.clone(), brush: scene.fog.brush.clone(), size, tex: tex.clone() });
        self.fogs.truncate(4);
        tex
    }
}

fn load_image(ctx: &egui::Context, dir: &Path, rel: &str) -> Option<TextureHandle> {
    let img = image::open(dir.join(rel)).map_err(|e| eprintln!("image {rel} : {e}")).ok()?;
    // les GPU refusent les textures trop grandes : on réduit en gardant les proportions
    let max = ctx.input(|i| i.max_texture_side) as u32;
    let img = if img.width() > max || img.height() > max { img.thumbnail(max, max) } else { img };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ctx.load_texture(rel, egui::ColorImage::from_rgba_unmultiplied(size, &rgba), Default::default()))
}

const FULL_UV: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

/// Dessine la scène. Côté joueurs (`gm = false`) rien de masqué n'est dessiné et le brouillard est opaque.
pub fn draw_scene(painter: &egui::Painter, view: View, scene: &Scene, assets: &mut Assets, gm: bool) {
    let ctx = painter.ctx().clone();
    match assets.image(&ctx, scene.image.as_deref()) {
        Some(t) => painter.image(t.id(), view.rect, FULL_UV, Color32::WHITE),
        None => painter.rect_filled(view.rect, 0.0, Color32::from_gray(45)),
    };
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

    for (li, layer) in scene.layers.iter().enumerate() {
        if !(if gm { layer.gm } else { layer.players }) {
            continue;
        }
        if let Some(t) = assets.image(&ctx, layer.image.as_deref()) {
            let tint = if layer.players { Color32::WHITE } else { Color32::WHITE.gamma_multiply(0.5) };
            painter.image(t.id(), view.rect, FULL_UV, tint);
        }
        for t in scene.tokens.iter().filter(|t| t.layer == li) {
            let visible = scene.token_visible_to_players(t);
            if !visible && !gm {
                continue; // les joueurs ne voient jamais un élément masqué
            }
            let c = view.to_screen(t.pos);
            let r = g.px_per_cell * t.size * view.scale * 0.45;
            let [red, green, blue] = t.color;
            let col = Color32::from_rgb(red, green, blue);
            let col = if visible { col } else { col.gamma_multiply(0.35) };
            painter.circle(c, r, col, Stroke::new(2.0, Color32::WHITE));
            if gm {
                painter.text(c + Vec2::new(0.0, r + 2.0), egui::Align2::CENTER_TOP, &t.name, Default::default(), Color32::WHITE);
            }
        }
    }

    if scene.fog.enabled {
        let size = assets.map_size(&ctx, scene);
        let tex = assets.fog(&ctx, scene, size);
        // la régie voit à travers le brouillard, les joueurs non
        let tint = if gm { Color32::WHITE.gamma_multiply(0.55) } else { Color32::WHITE };
        painter.image(tex.id(), view.rect, FULL_UV, tint);
    }

    if gm {
        for z in &scene.zones {
            let pts: Vec<Pos2> = z.points.iter().map(|&p| view.to_screen(p)).collect();
            let col = if z.revealed { Color32::from_rgb(90, 200, 120) } else { Color32::from_rgb(230, 150, 40) };
            let center = pts.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / pts.len().max(1) as f32;
            painter.add(Shape::closed_line(pts, Stroke::new(1.5, col)));
            painter.text(center.to_pos2(), egui::Align2::CENTER_CENTER, &z.name, Default::default(), col);
        }
    }
}
