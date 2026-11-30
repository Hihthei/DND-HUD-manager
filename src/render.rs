//! Dessin d'une scène, partagé entre la régie (`gm = true`) et l'écran joueurs.
use crate::character::{Character, Health, Thresholds};
use crate::combat::Combat;
use crate::drawing::{self, Drawing};
use crate::fog::{self, Zone};
use crate::model::{Grid, Scene, SceneKind, Token};
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, TextureHandle, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Taille de carte quand la scène n'a pas encore d'image.
pub const BLANK: Vec2 = Vec2::new(1400.0, 1000.0);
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

/// Fiches et seuils nécessaires pour nommer les jetons et colorer les pastilles.
#[derive(Clone, Copy)]
pub struct Roster<'a> {
    pub chars: &'a [Character],
    pub thresholds: &'a Thresholds,
}

impl Roster<'_> {
    fn get(&self, id: Option<u32>) -> Option<&Character> {
        self.chars.iter().find(|c| Some(c.id) == id)
    }
}

pub fn health_color(h: Health) -> Color32 {
    match h {
        Health::Healthy => Color32::from_rgb(60, 180, 75),
        Health::Wounded => Color32::from_rgb(240, 150, 30),
        Health::Critical => Color32::from_rgb(220, 40, 40),
        Health::Down => Color32::from_gray(140),
        Health::Dead => Color32::BLACK,
    }
}

/// Pastille d'état cerclée de blanc (lisible même noire sur fond sombre).
pub fn health_dot(painter: &egui::Painter, c: Pos2, r: f32, h: Health) {
    painter.circle(c, r, health_color(h), Stroke::new(1.5, Color32::WHITE));
}

const FULL_UV: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

/// Dessine la scène. Côté joueurs (`gm = false`) rien de masqué n'est dessiné et le brouillard est opaque.
pub fn draw_scene(painter: &egui::Painter, view: View, scene: &Scene, roster: Roster, assets: &mut Assets, gm: bool) {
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
        for t in scene.tokens.iter().filter(|t| t.layer == li) {
            let visible = scene.token_visible_to_players(t);
            if !visible && !gm {
                continue; // les joueurs ne voient jamais un élément masqué
            }
            let tex = assets.image(&ctx, t.image.as_deref());
            let tint = if visible { Color32::WHITE } else { Color32::WHITE.gamma_multiply(0.35) };
            if t.decor {
                let rect = decor_rect(view, g, t, tex.as_ref().map(|t| t.size_vec2()));
                match &tex {
                    Some(tex) => painter.image(tex.id(), rect, FULL_UV, tint),
                    None => painter.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::GRAY), egui::StrokeKind::Inside),
                };
                if gm && !t.notes.is_empty() {
                    painter.text(rect.left_top(), egui::Align2::LEFT_TOP, "📝", Default::default(), Color32::WHITE);
                }
                continue;
            }
            let c = view.to_screen(t.pos);
            let r = g.px_per_cell * t.size * view.scale * 0.45;
            let [red, green, blue] = t.color;
            let col = Color32::from_rgb(red, green, blue);
            let col = if visible { col } else { col.gamma_multiply(0.35) };
            match &tex {
                // portrait : la couleur du jeton devient l'anneau
                Some(tex) => {
                    image_circle(painter, tex, c, r, tint);
                    painter.circle_stroke(c, r, Stroke::new(3.0, col));
                }
                None => {
                    painter.circle(c, r, col, Stroke::new(2.0, Color32::WHITE));
                }
            }
            let ch = roster.get(t.character);
            if let Some(ch) = ch {
                health_dot(painter, c + Vec2::new(r, -r) * 0.75, (r * 0.3).max(4.0), ch.health(roster.thresholds));
            }
            if gm {
                // la régie voit les PV chiffrés, jamais les joueurs
                let label = ch.map_or(t.name.clone(), |ch| format!("{} {}/{}", ch.name, ch.hp, ch.hp_max));
                painter.text(c + Vec2::new(0.0, r + 2.0), egui::Align2::CENTER_TOP, label, Default::default(), Color32::WHITE);
                if !t.notes.is_empty() {
                    painter.text(c - Vec2::splat(r * 0.75), egui::Align2::CENTER_CENTER, "📝", Default::default(), Color32::WHITE);
                }
            }
        }
    }

    for d in scene.drawings.iter().filter(|d| gm || !d.hidden) {
        draw_drawing(painter, view, d);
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
            let label = if z.notes.is_empty() { z.name.clone() } else { format!("{} 📝", z.name) };
            painter.text(center.to_pos2(), egui::Align2::CENTER_CENTER, label, Default::default(), col);
        }
    }
}

/// Emprise à l'écran d'un décor : `size` cases de large, proportions de l'image (carré tant qu'elle n'est pas chargée).
pub fn decor_rect(view: View, grid: &Grid, t: &Token, image: Option<Vec2>) -> Rect {
    let w = grid.px_per_cell * t.size * view.scale;
    let ratio = image.map_or(1.0, |s| s.y / s.x.max(1.0));
    Rect::from_center_size(view.to_screen(t.pos), Vec2::new(w, w * ratio))
}

/// Image recadrée au carré central, dans un disque.
fn image_circle(painter: &egui::Painter, tex: &TextureHandle, c: Pos2, r: f32, tint: Color32) {
    let [w, h] = tex.size().map(|v| v as f32);
    let half = Vec2::new(w.min(h) / w, w.min(h) / h) * 0.5;
    let mut mesh = egui::Mesh::with_texture(tex.id());
    mesh.vertices.push(egui::epaint::Vertex { pos: c, uv: Pos2::new(0.5, 0.5), color: tint });
    const N: u32 = 48;
    for k in 0..=N {
        let a = std::f32::consts::TAU * k as f32 / N as f32;
        let d = Vec2::angled(a);
        let uv = Pos2::new(0.5 + d.x * half.x, 0.5 + d.y * half.y);
        mesh.vertices.push(egui::epaint::Vertex { pos: c + d * r, uv, color: tint });
        if k > 0 {
            mesh.add_triangle(0, k, k + 1);
        }
    }
    painter.add(mesh);
}

fn draw_drawing(painter: &egui::Painter, view: View, d: &Drawing) {
    let [r, g, b] = d.color;
    // un dessin masqué n'apparaît qu'en régie, atténué
    let alpha = if d.hidden { 0.4 } else { 1.0 };
    let line = Color32::from_rgb(r, g, b).gamma_multiply(alpha);
    let fill = Color32::from_rgb(r, g, b).gamma_multiply(0.3 * alpha);
    let stroke = Stroke::new(2.0, line);
    let pts: Vec<Pos2> = d.shape.outline().into_iter().map(|p| view.to_screen(p)).collect();
    match d.shape {
        drawing::Shape::Free(_) => {
            painter.add(Shape::line(pts, Stroke::new(3.0, line)));
        }
        drawing::Shape::Circle { center, radius } => {
            painter.circle(view.to_screen(center), radius * view.scale, fill, stroke);
        }
        _ => {
            painter.add(Shape::convex_polygon(pts, fill, stroke));
        }
    }
}

/// Éléments éphémères (non sauvegardés) : règle de mesure et ping.
#[derive(Clone, Default)]
pub struct Overlay {
    pub ruler: Option<[[f32; 2]; 2]>,
    /// Position et âge en secondes.
    pub ping: Option<([f32; 2], f32)>,
}

pub const PING_SECONDS: f32 = 2.0;
const HIGHLIGHT: Color32 = Color32::from_rgb(255, 220, 80);

pub fn draw_overlay(painter: &egui::Painter, view: View, grid: &Grid, unit: &str, o: &Overlay) {
    if let Some([a, b]) = o.ruler {
        let (pa, pb) = (view.to_screen(a), view.to_screen(b));
        painter.line_segment([pa, pb], Stroke::new(3.0, HIGHLIGHT));
        painter.circle_filled(pa, 4.0, HIGHLIGHT);
        painter.circle_filled(pb, 4.0, HIGHLIGHT);
        let cells = grid.cells_between(a, b);
        let text = format!("{} · {cells} case(s)", drawing::distance(cells * grid.meters_per_cell, unit));
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(18.0), Color32::WHITE);
        let rect = egui::Align2::LEFT_BOTTOM.anchor_size(pb + Vec2::new(12.0, -12.0), galley.size());
        painter.rect_filled(rect.expand(4.0), 4.0, Color32::from_black_alpha(190));
        painter.galley(rect.min, galley, Color32::WHITE);
    }
    if let Some((p, age)) = o.ping {
        let c = view.to_screen(p);
        let cell = grid.px_per_cell * view.scale;
        // trois ondes qui s'élargissent et s'estompent
        for k in 0..3 {
            let t = (age + k as f32 / 3.0).fract();
            let fade = (1.0 - t) * (1.0 - age / PING_SECONDS).max(0.0);
            painter.circle_stroke(c, cell * (0.3 + 1.5 * t), Stroke::new(4.0, HIGHLIGHT.gamma_multiply(fade)));
        }
    }
}

/// Ordre d'initiative côté joueurs : seulement les créatures dont un jeton leur est visible, sans PV chiffrés.
pub fn draw_initiative(painter: &egui::Painter, area: Rect, combat: &Combat, scene: &Scene, roster: Roster) {
    let rows: Vec<(bool, &Character)> = combat
        .entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| roster.get(Some(e.character)).map(|c| (i == combat.turn, c)))
        .filter(|(_, c)| scene.character_visible_to_players(c.id))
        .collect();
    if rows.is_empty() {
        return; // un combat contre des créatures toutes masquées ne doit pas trahir l'embuscade
    }
    let (row_h, font) = (28.0, egui::FontId::proportional(18.0));
    let rect = Rect::from_min_size(area.min + Vec2::splat(12.0), Vec2::new(320.0, row_h * (rows.len() as f32 + 1.0) + 8.0));
    painter.rect_filled(rect, 6.0, Color32::from_black_alpha(190));
    let mut y = rect.top() + 4.0 + row_h / 2.0;
    painter.text(Pos2::new(rect.left() + 10.0, y), egui::Align2::LEFT_CENTER, format!("Round {}", combat.round), font.clone(), HIGHLIGHT);
    for (current, c) in rows {
        y += row_h;
        let x = rect.left() + 10.0;
        if current {
            painter.text(Pos2::new(x, y), egui::Align2::LEFT_CENTER, "▶", font.clone(), HIGHLIGHT);
        }
        let h = c.health(roster.thresholds);
        health_dot(painter, Pos2::new(x + 26.0, y), 7.0, h);
        let mut text = c.name.clone();
        if h == Health::Down && c.player {
            let [ok, ko] = c.death_saves.map(usize::from);
            text += &format!("  {}{} {}{}", "✔".repeat(ok), "○".repeat(3 - ok.min(3)), "✖".repeat(ko), "○".repeat(3 - ko.min(3)));
        }
        let public: Vec<&str> = c.conditions.iter().filter(|k| k.public).map(|k| k.name.as_str()).collect();
        if !public.is_empty() {
            text += &format!("  · {}", public.join(", "));
        }
        let color = if current { Color32::WHITE } else { Color32::from_gray(210) };
        painter.text(Pos2::new(x + 42.0, y), egui::Align2::LEFT_CENTER, text, font.clone(), color);
    }
}
