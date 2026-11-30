//! Régie (fenêtre principale) + écran joueurs (2ᵉ fenêtre, même état, rendu filtré).
use crate::drawing::{Drawing, ShapeKind};
use crate::fog::{self, Zone};
use crate::model::{Campaign, Layer, Scene, SceneKind, Token};
use crate::render::{Assets, Overlay, PING_SECONDS, View, draw_overlay, draw_scene};
use crate::storage;
use eframe::egui::{self, Color32, Key, KeyboardShortcut, Modifiers, PointerButton, Pos2, Sense, Shape, Stroke, Vec2};
use std::path::PathBuf;

const UNDO_LIMIT: usize = 200;

struct Session {
    /// `Some` = écran joueurs figé sur cet instantané.
    frozen: Option<Scene>,
    blackout: bool,
    monitor: usize,
    fullscreen: bool,
    /// La règle de mesure apparaît aussi chez les joueurs (désactivé : mesurer vers un ennemi masqué le trahirait).
    ruler_public: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    /// Sélectionner / déplacer les jetons, clic droit = ajouter.
    Tokens,
    /// Dessiner une zone de salle point par point.
    Zone,
    /// Clic sur une zone = la dévoiler / recouvrir ; glisser = pinceau qui dévoile.
    Fog,
    /// Glisser = mesurer (non sauvegardé).
    Ruler,
    /// Glisser = dessin à main levée ou gabarit de sort.
    Draw,
    /// Clic = signal visible sur l'écran joueurs.
    Ping,
}

/// Vue de la régie : zoom et décalage (non sauvegardés).
struct Camera {
    scene: usize,
    zoom: f32,
    pan: Vec2,
}

pub struct App {
    dir: Option<PathBuf>,
    campaign: Campaign,
    /// Dernier état validé (base de l'historique et de la sauvegarde auto).
    committed: Campaign,
    undo: Vec<Campaign>,
    redo: Vec<Campaign>,
    /// Scène éditée ; en session, c'est aussi la scène en direct.
    selected: usize,
    /// Calque actif : reçoit les nouveaux jetons.
    layer: usize,
    token: Option<usize>,
    dragging: Option<usize>,
    tool: Tool,
    /// Zone en cours de dessin (pixels de carte).
    draft: Vec<[f32; 2]>,
    /// Rayon du pinceau de brouillard, en cases.
    brush_cells: f32,
    shape_kind: ShapeKind,
    draw_color: [u8; 3],
    /// Dessin en cours de tracé (index dans `Scene::drawings`).
    drawing: Option<usize>,
    ruler: Option<[[f32; 2]; 2]>,
    /// Position et instant (secondes egui) du dernier ping.
    ping: Option<([f32; 2], f64)>,
    cam: Camera,
    assets: Assets,
    session: Option<Session>,
    status: String,
}

impl App {
    pub fn new(dir: Option<PathBuf>, campaign: Campaign, status: String) -> Self {
        Self {
            assets: Assets::new(dir.clone()),
            dir,
            committed: campaign.clone(),
            campaign,
            undo: Vec::new(),
            redo: Vec::new(),
            selected: 0,
            layer: 0,
            token: None,
            dragging: None,
            tool: Tool::Tokens,
            draft: Vec::new(),
            brush_cells: 1.5,
            shape_kind: ShapeKind::Circle,
            draw_color: Drawing::default().color,
            drawing: None,
            ruler: None,
            ping: None,
            cam: Camera { scene: 0, zoom: 1.0, pan: Vec2::ZERO },
            session: None,
            status,
        }
    }

    fn save(&mut self) {
        let Some(dir) = &self.dir else {
            self.status = "Non enregistré : « Enregistrer sous… » pour activer la sauvegarde auto.".into();
            return;
        };
        self.status = match storage::save(dir, &self.campaign) {
            Ok(()) => format!("Enregistré dans {}", dir.display()),
            Err(e) => format!("⚠ Échec de la sauvegarde : {e}"),
        };
    }

    fn commit(&mut self) {
        self.undo.push(std::mem::replace(&mut self.committed, self.campaign.clone()));
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.save();
    }

    fn step_history(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(state) = from.pop() {
            to.push(std::mem::replace(&mut self.committed, state));
            self.campaign = self.committed.clone();
            self.save();
        }
    }

    fn open(&mut self, dir: PathBuf) {
        match storage::load(&dir) {
            Ok(c) => *self = Self::new(Some(dir), c, "Campagne ouverte.".into()),
            Err(e) => self.status = format!("⚠ Impossible d'ouvrir {} : {e}", dir.display()),
        }
    }

    fn in_session(&self) -> bool {
        self.session.is_some()
    }

    fn select_scene(&mut self, i: usize) {
        self.selected = i;
        self.token = None;
        self.draft.clear();
    }

    /// Choisit une image, la copie dans le dossier de campagne et renvoie son chemin relatif.
    fn pick_image(&mut self) -> Option<String> {
        let Some(dir) = self.dir.clone() else {
            self.status = "Enregistrez d'abord la campagne (« Enregistrer sous… »).".into();
            return None;
        };
        let file = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg", "webp"]).pick_file()?;
        match storage::import_image(&dir, &file) {
            Ok(rel) => {
                self.assets.forget(&rel); // recharger si remplacée
                Some(rel)
            }
            Err(e) => {
                self.status = format!("⚠ Import impossible : {e}");
                None
            }
        }
    }

    fn image_label(&mut self, ui: &mut egui::Ui, rel: Option<String>) {
        let loaded = self.assets.image(ui.ctx(), rel.as_deref()).is_some();
        match rel {
            Some(p) if !loaded => ui.colored_label(Color32::LIGHT_RED, format!("{p} introuvable")),
            Some(p) => ui.label(p),
            None => ui.label("(aucune)"),
        };
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("Ouvrir…").clicked() {
                if let Some(d) = rfd::FileDialog::new().set_title("Dossier de campagne").pick_folder() {
                    self.open(d);
                }
            }
            if ui.button("Enregistrer sous…").clicked() {
                if let Some(d) = rfd::FileDialog::new().set_title("Dossier de campagne").pick_folder() {
                    self.assets = Assets::new(Some(d.clone()));
                    self.dir = Some(d);
                    self.save();
                }
            }
            ui.separator();
            ui.add_enabled_ui(!self.undo.is_empty(), |ui| {
                if ui.button("↶").on_hover_text("Annuler (Ctrl+Z)").clicked() {
                    self.step_history(true);
                }
            });
            ui.add_enabled_ui(!self.redo.is_empty(), |ui| {
                if ui.button("↷").on_hover_text("Rétablir (Ctrl+Y)").clicked() {
                    self.step_history(false);
                }
            });
            ui.separator();
            ui.add(egui::TextEdit::singleline(&mut self.campaign.name).desired_width(180.0));
            ui.separator();
            if self.in_session() {
                if ui.button("■ Terminer la session").clicked() {
                    self.session = None;
                }
            } else if ui.button("▶ Lancer la session").clicked() {
                self.session = Some(Session { frozen: None, blackout: false, monitor: 0, fullscreen: false, ruler_public: false });
            }
            ui.separator();
            ui.label(&self.status);
        });
    }

    fn scene_list(&mut self, ui: &mut egui::Ui) {
        ui.heading(if self.in_session() { "Scènes (clic = en direct)" } else { "Scènes" });
        for i in 0..self.campaign.scenes.len() {
            let s = &self.campaign.scenes[i];
            let icon = if s.kind == SceneKind::Map { "🗺" } else { "🖼" };
            let live = if self.in_session() && i == self.selected { "🔴 " } else { "" };
            if ui.selectable_label(i == self.selected, format!("{live}{icon} {}", s.name)).clicked() {
                self.select_scene(i);
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (label, kind) in [("+ Carte", SceneKind::Map), ("+ Image", SceneKind::Image)] {
                if ui.button(label).clicked() {
                    let n = self.campaign.scenes.len() + 1;
                    self.campaign.scenes.insert(self.selected + 1, Scene::new(&format!("Scène {n}"), kind));
                    if !self.in_session() {
                        self.select_scene(self.selected + 1); // en session, on ne bascule pas l'écran joueurs
                    }
                }
            }
            let n = self.campaign.scenes.len();
            if ui.add_enabled(self.selected > 0, egui::Button::new("↑")).clicked() {
                self.campaign.scenes.swap(self.selected, self.selected - 1);
                self.selected -= 1;
            }
            if ui.add_enabled(self.selected + 1 < n, egui::Button::new("↓")).clicked() {
                self.campaign.scenes.swap(self.selected, self.selected + 1);
                self.selected += 1;
            }
            if ui.add_enabled(n > 1, egui::Button::new("🗑")).on_hover_text("Supprimer la scène").clicked() {
                self.campaign.scenes.remove(self.selected);
                self.select_scene(self.selected.min(n - 2));
            }
        });
    }

    fn session_panel(&mut self, ui: &mut egui::Ui) {
        let next = self.selected + 1;
        let has_next = next < self.campaign.scenes.len();
        if ui.add_enabled(has_next, egui::Button::new("Scène suivante ▶")).clicked() {
            self.select_scene(next);
        }
        let Some(s) = &mut self.session else { return };
        ui.checkbox(&mut s.blackout, "Écran noir");
        let mut freeze = s.frozen.is_some();
        if ui.checkbox(&mut freeze, "Figer l'écran joueurs").changed() {
            s.frozen = freeze.then(|| self.campaign.scenes[self.selected].clone());
        }
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut s.monitor).range(0..=8).prefix("écran n° "));
            ui.checkbox(&mut s.fullscreen, "Plein écran");
        });
        ui.separator();
        ui.label("Aperçu de la suivante :");
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 140.0), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
        if has_next {
            let scene = &self.campaign.scenes[next];
            let view = View::fit(rect, self.assets.map_size(ui.ctx(), scene), 1.0, Vec2::ZERO);
            draw_scene(&ui.painter_at(rect), view, scene, &mut self.assets, false);
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading("Scène");
        let scene = &mut self.campaign.scenes[self.selected];
        ui.text_edit_singleline(&mut scene.name);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut scene.kind, SceneKind::Map, "🗺 Carte");
            ui.selectable_value(&mut scene.kind, SceneKind::Image, "🖼 Image");
        });
        ui.horizontal(|ui| {
            if ui.button("Image de fond…").clicked() {
                if let Some(rel) = self.pick_image() {
                    self.campaign.scenes[self.selected].image = Some(rel);
                }
            }
            self.image_label(ui, self.campaign.scenes[self.selected].image.clone());
        });
        if self.campaign.scenes[self.selected].kind == SceneKind::Image {
            return;
        }
        egui::CollapsingHeader::new("Grille").show(ui, |ui| {
            let g = &mut self.campaign.scenes[self.selected].grid;
            ui.checkbox(&mut g.show, "Afficher");
            ui.add(egui::DragValue::new(&mut g.px_per_cell).range(5.0..=500.0).speed(0.5).suffix(" px / case"));
            ui.add(egui::DragValue::new(&mut g.meters_per_cell).range(0.1..=100.0).speed(0.05).suffix(" m / case"));
            ui.horizontal(|ui| {
                ui.label("Décalage");
                ui.add(egui::DragValue::new(&mut g.offset[0]).speed(0.5).prefix("x "));
                ui.add(egui::DragValue::new(&mut g.offset[1]).speed(0.5).prefix("y "));
            });
        });
        egui::CollapsingHeader::new("Calques").default_open(true).show(ui, |ui| self.layers_ui(ui));
        egui::CollapsingHeader::new("Jetons").default_open(true).show(ui, |ui| self.tokens_ui(ui));
        egui::CollapsingHeader::new("Zones & brouillard").default_open(true).show(ui, |ui| self.fog_ui(ui));
        egui::CollapsingHeader::new("Dessins").default_open(true).show(ui, |ui| self.drawings_ui(ui));
    }

    fn layers_ui(&mut self, ui: &mut egui::Ui) {
        let in_session = self.in_session();
        let scene = &mut self.campaign.scenes[self.selected];
        ui.label("Actif = reçoit les nouveaux jetons. Le plus haut est dessiné au-dessus.");
        // affichage façon logiciel d'image : le calque du dessus en premier
        for i in (0..scene.layers.len()).rev() {
            let l = &mut scene.layers[i];
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.layer, i, "").on_hover_text("Calque actif");
                ui.checkbox(&mut l.gm, "MJ").on_hover_text("Visible dans la régie");
                ui.checkbox(&mut l.players, "Joueurs").on_hover_text("Visible sur l'écran joueurs");
                ui.add(egui::TextEdit::singleline(&mut l.name).desired_width(90.0));
            });
        }
        let n = scene.layers.len();
        let i = self.layer;
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Calque").clicked() {
                scene.layers.push(Layer::new(&format!("Calque {}", n + 1), in_session));
                self.layer = n;
            }
            if ui.add_enabled(i + 1 < n, egui::Button::new("↑")).clicked() {
                scene.swap_layers(i, i + 1);
                self.layer += 1;
            }
            if ui.add_enabled(i > 0, egui::Button::new("↓")).clicked() {
                scene.swap_layers(i, i - 1);
                self.layer -= 1;
            }
            let del = ui.add_enabled(n > 1, egui::Button::new("🗑")).on_hover_text("Supprimer le calque et ses jetons");
            if del.clicked() {
                scene.remove_layer(i);
                self.layer = i.saturating_sub(1);
                self.token = None;
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Image de décor…").on_hover_text("Image posée sur toute la carte, sur le calque actif").clicked() {
                if let Some(rel) = self.pick_image() {
                    self.campaign.scenes[self.selected].layers[self.layer].image = Some(rel);
                }
            }
            let rel = self.campaign.scenes[self.selected].layers[self.layer].image.clone();
            if rel.is_some() && ui.small_button("✖").on_hover_text("Retirer l'image").clicked() {
                self.campaign.scenes[self.selected].layers[self.layer].image = None;
            }
            self.image_label(ui, rel);
        });
    }

    fn tokens_ui(&mut self, ui: &mut egui::Ui) {
        let scene = &mut self.campaign.scenes[self.selected];
        ui.label("Outil Jetons : clic droit sur la carte pour en ajouter.");
        if self.session.is_some() {
            ui.label("En session, les ajouts naissent masqués.");
        }
        let mut select = None;
        for (i, t) in scene.tokens.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut t.hidden, "").on_hover_text("Masqué pour les joueurs");
                if ui.selectable_label(self.token == Some(i), &t.name).clicked() {
                    select = Some(i);
                }
            });
        }
        if select.is_some() {
            self.token = select;
        }
        let Some(i) = self.token.filter(|&i| i < scene.tokens.len()) else { return };
        ui.separator();
        let names: Vec<String> = scene.layers.iter().map(|l| l.name.clone()).collect();
        let t = &mut scene.tokens[i];
        ui.text_edit_singleline(&mut t.name);
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(&mut t.color);
            ui.add(egui::DragValue::new(&mut t.size).range(0.5..=6.0).speed(0.05).suffix(" case(s)"));
        });
        let current = names.get(t.layer).map_or("?", String::as_str);
        egui::ComboBox::from_id_salt("token-layer").selected_text(current).show_ui(ui, |ui| {
            for (l, name) in names.iter().enumerate() {
                ui.selectable_value(&mut t.layer, l, name);
            }
        });
        ui.checkbox(&mut t.hidden, "Masqué pour les joueurs");
        if ui.button("🗑 Supprimer le jeton").clicked() {
            scene.tokens.remove(i);
            self.token = None;
        }
    }

    fn fog_ui(&mut self, ui: &mut egui::Ui) {
        let scene = &mut self.campaign.scenes[self.selected];
        ui.checkbox(&mut scene.fog.enabled, "Brouillard de guerre");
        ui.add(egui::DragValue::new(&mut self.brush_cells).range(0.25..=20.0).speed(0.05).prefix("pinceau ").suffix(" case(s)"));
        ui.label("Outil Zone : clics = points, clic droit / Entrée = fermer, Échap = annuler.");
        ui.label("Outil Brouillard : clic sur une zone = dévoiler / recouvrir, glisser = pinceau.");
        let mut remove = None;
        for (i, z) in scene.zones.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut z.revealed, "").on_hover_text("Dévoilée");
                ui.add(egui::TextEdit::singleline(&mut z.name).desired_width(120.0));
                if ui.small_button("🗑").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            scene.zones.remove(i);
        }
        if ui.button("Tout recouvrir").on_hover_text("Recouvre les zones et efface le pinceau").clicked() {
            scene.zones.iter_mut().for_each(|z| z.revealed = false);
            scene.fog.brush.clear();
        }
    }

    fn drawings_ui(&mut self, ui: &mut egui::Ui) {
        let scene = &mut self.campaign.scenes[self.selected];
        ui.label("Visibles des joueurs, sauf case cochée (masqué).");
        let grid = scene.grid.clone();
        let mut remove = None;
        for (i, d) in scene.drawings.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.hidden, "").on_hover_text("Masqué pour les joueurs");
                ui.color_edit_button_srgb(&mut d.color);
                ui.label(d.shape.label(&grid));
                if ui.small_button("🗑").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            scene.drawings.remove(i);
        }
        if !scene.drawings.is_empty() && ui.button("Tout effacer").clicked() {
            scene.drawings.clear();
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tool, Tool::Tokens, "✋ Jetons");
            ui.selectable_value(&mut self.tool, Tool::Zone, "⬠ Zone");
            ui.selectable_value(&mut self.tool, Tool::Fog, "☁ Brouillard");
            ui.selectable_value(&mut self.tool, Tool::Ruler, "📏 Règle");
            ui.selectable_value(&mut self.tool, Tool::Draw, "✏ Dessin");
            ui.selectable_value(&mut self.tool, Tool::Ping, "📍 Ping");
            ui.separator();
            if ui.button("Ajuster la vue").clicked() {
                self.cam.zoom = 1.0;
                self.cam.pan = Vec2::ZERO;
            }
            ui.label(format!("{:.0} % — molette : zoom, clic molette : déplacer", self.cam.zoom * 100.0));
        });
        match self.tool {
            Tool::Draw => {
                ui.horizontal(|ui| {
                    for k in ShapeKind::ALL {
                        ui.selectable_value(&mut self.shape_kind, k, k.label());
                    }
                    ui.color_edit_button_srgb(&mut self.draw_color);
                    ui.label("Tailles arrondies à la case.");
                });
            }
            Tool::Ruler => {
                ui.horizontal(|ui| {
                    ui.label("Glisser pour mesurer (une diagonale = une case).");
                    if let Some(s) = &mut self.session {
                        ui.checkbox(&mut s.ruler_public, "Visible des joueurs");
                    }
                });
            }
            _ => {}
        }
    }

    fn map_editor(&mut self, ui: &mut egui::Ui) {
        if self.campaign.scenes[self.selected].kind == SceneKind::Map {
            self.toolbar(ui);
        }
        let ctx = ui.ctx().clone();
        let in_session = self.in_session();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let scene = &mut self.campaign.scenes[self.selected];
        let size = self.assets.map_size(&ctx, scene);

        // vue : remise à zéro au changement de scène, déplacement au clic molette, zoom à la molette sous le curseur
        if self.cam.scene != self.selected {
            self.cam = Camera { scene: self.selected, zoom: 1.0, pan: Vec2::ZERO };
        }
        if resp.dragged_by(PointerButton::Middle) {
            self.cam.pan += resp.drag_delta();
        }
        let scroll = ctx.input(|i| i.smooth_scroll_delta().y);
        if let Some(h) = resp.hover_pos().filter(|_| scroll != 0.0) {
            let anchor = View::fit(resp.rect, size, self.cam.zoom, self.cam.pan).to_map(h);
            self.cam.zoom = (self.cam.zoom * (scroll * 0.002).exp()).clamp(0.2, 20.0);
            self.cam.pan += h - View::fit(resp.rect, size, self.cam.zoom, self.cam.pan).to_screen(anchor);
        }
        let view = View::fit(resp.rect, size, self.cam.zoom, self.cam.pan);

        let pointer = resp.interact_pointer_pos();
        let keys = !ctx.egui_wants_keyboard_input();
        if scene.kind == SceneKind::Map {
            match self.tool {
                Tool::Tokens => {
                    // le jeton le plus haut sous le curseur, seulement sur les calques affichés en régie
                    let hit = |scene: &Scene, p: Pos2| {
                        let p = view.to_map(p);
                        let r = scene.grid.px_per_cell * 0.5;
                        let shown = |t: &Token| scene.layers.get(t.layer).is_some_and(|l| l.gm);
                        let under = |t: &Token| (t.pos[0] - p[0]).hypot(t.pos[1] - p[1]) < r * t.size;
                        let hits = scene.tokens.iter().enumerate().filter(|(_, t)| shown(t) && under(t));
                        hits.max_by_key(|&(i, t)| (t.layer, i)).map(|(i, _)| i)
                    };
                    let started = resp.drag_started_by(PointerButton::Primary);
                    if let Some(p) = pointer.filter(|_| started || resp.clicked()) {
                        self.token = hit(scene, p);
                        self.dragging = self.token.filter(|_| started);
                    }
                    if let (Some(i), Some(p)) = (self.dragging, pointer) {
                        scene.tokens[i].pos = view.to_map(p);
                    }
                    if resp.drag_stopped_by(PointerButton::Primary) {
                        if let Some(i) = self.dragging.take() {
                            scene.tokens[i].pos = scene.grid.snap(scene.tokens[i].pos);
                        }
                    }
                    if let Some(p) = pointer.filter(|_| resp.secondary_clicked()) {
                        let n = scene.tokens.len() + 1;
                        let pos = scene.grid.snap(view.to_map(p));
                        scene.tokens.push(Token::new(&format!("Jeton {n}"), pos, self.layer, in_session));
                        self.token = Some(scene.tokens.len() - 1);
                    }
                }
                Tool::Zone => {
                    if let Some(p) = pointer.filter(|_| resp.clicked()) {
                        self.draft.push(view.to_map(p));
                    }
                    let close = resp.secondary_clicked() || (keys && ctx.input(|i| i.key_pressed(Key::Enter)));
                    if close && self.draft.len() >= 3 {
                        let name = format!("Zone {}", scene.zones.len() + 1);
                        scene.zones.push(Zone { name, points: std::mem::take(&mut self.draft), revealed: false });
                    }
                    if keys && ctx.input(|i| i.key_pressed(Key::Escape)) {
                        self.draft.clear();
                    }
                }
                Tool::Ruler => {
                    if let Some(p) = pointer.map(|p| scene.grid.snap(view.to_map(p))) {
                        if resp.drag_started_by(PointerButton::Primary) {
                            self.ruler = Some([p, p]);
                        } else if let Some(r) = &mut self.ruler {
                            r[1] = p;
                        }
                    }
                    if resp.drag_stopped() {
                        self.ruler = None;
                    }
                }
                Tool::Draw => {
                    if let Some(p) = pointer.map(|p| view.to_map(p)) {
                        if resp.drag_started_by(PointerButton::Primary) {
                            let shape = crate::drawing::Shape::start(self.shape_kind, p, &scene.grid);
                            scene.drawings.push(Drawing { shape, color: self.draw_color, hidden: false });
                            self.drawing = Some(scene.drawings.len() - 1);
                        } else if let Some(d) = self.drawing.and_then(|i| scene.drawings.get_mut(i)) {
                            d.shape.drag_to(p, &scene.grid);
                        }
                    }
                    if resp.drag_stopped() {
                        self.drawing = None;
                    }
                }
                Tool::Ping => {
                    if let Some(p) = pointer.filter(|_| resp.clicked()) {
                        self.ping = Some((view.to_map(p), ctx.input(|i| i.time)));
                    }
                }
                Tool::Fog => {
                    if let Some(p) = pointer.filter(|_| resp.clicked()) {
                        if let Some(z) = fog::zone_at(&scene.zones, view.to_map(p)) {
                            scene.zones[z].revealed = !scene.zones[z].revealed;
                        }
                    }
                    if let Some(p) = pointer.filter(|_| resp.dragged_by(PointerButton::Primary)) {
                        let [x, y] = view.to_map(p);
                        let r = self.brush_cells * scene.grid.px_per_cell;
                        // un cercle tous les demi-rayons suffit à couvrir le tracé
                        let far = scene.fog.brush.last().is_none_or(|b| (b[0] - x).hypot(b[1] - y) > r * 0.5);
                        if far {
                            scene.fog.brush.push([x, y, r]);
                        }
                    }
                }
            }
        }

        draw_scene(&painter, view, scene, &mut self.assets, true);
        if let Some(t) = self.token.and_then(|i| scene.tokens.get(i)) {
            let r = scene.grid.px_per_cell * t.size * view.scale * 0.5 + 3.0;
            painter.circle_stroke(view.to_screen(t.pos), r, Stroke::new(2.0, Color32::YELLOW));
        }
        draw_overlay(&painter, view, &scene.grid, &overlay(self.ruler, self.ping, &ctx));
        if let Some(d) = self.drawing.and_then(|i| scene.drawings.get(i)) {
            let label = d.shape.label(&scene.grid);
            if let Some(h) = resp.hover_pos() {
                painter.text(h + Vec2::new(14.0, -14.0), egui::Align2::LEFT_BOTTOM, label, egui::FontId::proportional(16.0), Color32::WHITE);
            }
        }
        let hover = resp.hover_pos();
        match self.tool {
            Tool::Zone if !self.draft.is_empty() => {
                let mut pts: Vec<Pos2> = self.draft.iter().map(|&p| view.to_screen(p)).collect();
                pts.extend(hover);
                painter.add(Shape::line(pts, Stroke::new(2.0, Color32::LIGHT_BLUE)));
            }
            Tool::Fog => {
                if let Some(h) = hover {
                    let r = self.brush_cells * scene.grid.px_per_cell * view.scale;
                    painter.circle_stroke(h, r, Stroke::new(1.0, Color32::WHITE));
                }
            }
            _ => {}
        }
    }

    fn player_window(&mut self, ctx: &egui::Context) {
        let mut overlay = overlay(self.ruler, self.ping, ctx);
        let Some(s) = &self.session else { return };
        if !s.ruler_public {
            overlay.ruler = None;
        }
        // figé = coulisses : rien d'éphémère ne passe chez les joueurs
        let overlay = if s.frozen.is_some() { Overlay::default() } else { overlay };
        let scene = s.frozen.clone().unwrap_or_else(|| self.campaign.scenes[self.selected].clone());
        let blackout = s.blackout;
        let mut vb = egui::ViewportBuilder::default().with_title("Écran joueurs").with_inner_size([900.0, 650.0]);
        if s.fullscreen {
            vb = vb.with_monitor(s.monitor).with_fullscreen(true);
        }
        let assets = &mut self.assets;
        let mut closed = false;
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("players"), vb, |ui, _| {
            let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::hover());
            painter.rect_filled(resp.rect, 0.0, Color32::BLACK);
            if !blackout {
                let view = View::fit(resp.rect, assets.map_size(ui.ctx(), &scene), 1.0, Vec2::ZERO);
                draw_scene(&painter, view, &scene, assets, false);
                draw_overlay(&painter, view, &scene.grid, &overlay);
            }
            closed = ui.ctx().input(|i| i.viewport().close_requested());
        });
        if closed {
            self.session = None;
        }
    }
}

/// Règle et ping en cours, avec l'âge du ping.
fn overlay(ruler: Option<[[f32; 2]; 2]>, ping: Option<([f32; 2], f64)>, ctx: &egui::Context) -> Overlay {
    let now = ctx.input(|i| i.time);
    Overlay { ruler, ping: ping.map(|(p, t)| (p, (now - t) as f32)) }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !ctx.egui_wants_keyboard_input() {
            let undo = ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Z)));
            let redo = ctx.input_mut(|i| {
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Y))
                    || i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z))
            });
            if undo || redo {
                self.step_history(undo);
            }
        }
        let now = ctx.input(|i| i.time);
        self.ping = self.ping.filter(|&(_, t)| now - t < PING_SECONDS as f64);
        if self.ping.is_some() {
            ctx.request_repaint(); // animation du ping
        }
        // l'historique ou une suppression peuvent invalider les index
        self.selected = self.selected.min(self.campaign.scenes.len() - 1);
        let scene = &self.campaign.scenes[self.selected];
        self.layer = self.layer.min(scene.layers.len() - 1);
        self.token = self.token.filter(|&i| i < scene.tokens.len());

        egui::Panel::top("top").show(ui, |ui| self.top_bar(ui));
        egui::Panel::left("scenes").default_size(220.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.scene_list(ui);
                if self.in_session() {
                    ui.separator();
                    self.session_panel(ui);
                }
            });
        });
        egui::Panel::right("inspector").default_size(260.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
        });
        egui::CentralPanel::default().show(ui, |ui| self.map_editor(ui));
        self.player_window(&ctx);

        // une modification n'est validée (historique + sauvegarde auto) qu'une fois la souris relâchée
        if self.campaign != self.committed && !ctx.input(|i| i.pointer.any_down()) {
            self.commit();
        }
    }
}
