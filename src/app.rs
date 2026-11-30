//! Régie (fenêtre principale) + écran joueurs (2ᵉ fenêtre, même état, rendu filtré).
use crate::character::{Character, signed};
use crate::combat::Combat;
use crate::drawing::{Drawing, ShapeKind};
use crate::fog::{self, Zone};
use crate::model::{Campaign, Layer, Scene, SceneKind, Token};
use crate::render::{decor_rect, Assets, Overlay, PING_SECONDS, Roster, View, draw_initiative, draw_overlay, draw_scene, health_dot};
use crate::sheet;
use crate::storage;
use eframe::egui::{self, Color32, Key, KeyboardShortcut, Modifiers, PointerButton, Pos2, Sense, Shape, Stroke, Vec2};
use std::collections::HashMap;
use std::path::PathBuf;

const UNDO_LIMIT: usize = 200;

/// Instantané montré aux joueurs pendant que la régie prépare en coulisses.
struct Frozen {
    scene: Scene,
    characters: Vec<Character>,
    combat: Option<Combat>,
}

struct Session {
    /// `Some` = écran joueurs figé sur cet instantané.
    frozen: Option<Frozen>,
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
    /// Fiche affichée dans la fenêtre « Fiches ».
    sheet: Option<u32>,
    sheet_open: bool,
    settings_open: bool,
    /// Saisie rapide des PV en cours, par fiche.
    hp_input: HashMap<u32, String>,
    /// Renommage en cours du dossier de la scène sélectionnée.
    folder_name: Option<String>,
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
            sheet: None,
            sheet_open: false,
            settings_open: false,
            hp_input: HashMap::new(),
            folder_name: None,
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
        // le calque actif de l'ancienne scène peut ne pas exister dans la nouvelle
        self.layer = self.layer.min(self.campaign.scenes[i].layers.len() - 1);
        self.folder_name = None;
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
                let st = &self.campaign.settings;
                let (monitor, fullscreen, ruler_public) = (st.monitor, st.fullscreen, st.ruler_public);
                self.session = Some(Session { frozen: None, blackout: false, monitor, fullscreen, ruler_public });
            }
            ui.separator();
            if ui.selectable_label(self.sheet_open, "📜 Fiches").clicked() {
                self.sheet_open = !self.sheet_open;
            }
            if ui.selectable_label(self.settings_open, "⚙ Réglages").clicked() {
                self.settings_open = !self.settings_open;
            }
            ui.separator();
            ui.label(&self.status);
        });
    }

    fn scene_list(&mut self, ui: &mut egui::Ui) {
        ui.heading(if self.in_session() { "Scènes (clic = en direct)" } else { "Scènes" });
        // les scènes d'un dossier se suivent : chaque série de même dossier forme un groupe
        let mut i = 0;
        while i < self.campaign.scenes.len() {
            let folder = self.campaign.scenes[i].folder.clone();
            let end = (i..self.campaign.scenes.len()).find(|&j| self.campaign.scenes[j].folder != folder).unwrap_or(self.campaign.scenes.len());
            if folder.is_empty() {
                (i..end).for_each(|j| self.scene_row(ui, j));
            } else {
                egui::CollapsingHeader::new(format!("📁 {folder}"))
                    .id_salt(("folder", &folder))
                    .default_open(true)
                    .show(ui, |ui| (i..end).for_each(|j| self.scene_row(ui, j)));
            }
            i = end;
        }
        ui.horizontal_wrapped(|ui| {
            let folder = self.campaign.scenes[self.selected].folder.clone();
            for (label, kind) in [("+ Carte", SceneKind::Map), ("+ Image", SceneKind::Image)] {
                if ui.button(label).on_hover_text("Nouvelle scène après la sélection, dans le même dossier").clicked() {
                    self.add_scene(self.selected + 1, kind, &folder);
                }
            }
            if ui.button("+ 📁").on_hover_text("Nouveau dossier (avec une scène vierge), en fin de liste").clicked() {
                let names: Vec<&str> = self.campaign.scenes.iter().map(|s| s.folder.as_str()).collect();
                let name = (1..).map(|n| format!("Session {n}")).find(|f| !names.contains(&f.as_str())).unwrap();
                self.add_scene(self.campaign.scenes.len(), SceneKind::Map, &name);
            }
            // on ne déplace une scène qu'à l'intérieur de son dossier
            let same = |j: usize| self.campaign.scenes.get(j).is_some_and(|s| s.folder == folder);
            let (up, down) = (self.selected > 0 && same(self.selected - 1), same(self.selected + 1));
            if ui.add_enabled(up, egui::Button::new("↑")).clicked() {
                self.campaign.scenes.swap(self.selected, self.selected - 1);
                self.selected -= 1;
            }
            if ui.add_enabled(down, egui::Button::new("↓")).clicked() {
                self.campaign.scenes.swap(self.selected, self.selected + 1);
                self.selected += 1;
            }
            if ui.button("🗑").on_hover_text("Supprimer la scène (la dernière est remplacée par une scène vierge)").clicked() {
                self.campaign.scenes.remove(self.selected);
                if self.campaign.scenes.is_empty() {
                    self.add_scene(0, SceneKind::Map, "");
                }
                self.select_scene(self.selected.min(self.campaign.scenes.len() - 1));
            }
        });
    }

    fn scene_row(&mut self, ui: &mut egui::Ui, i: usize) {
        let s = &self.campaign.scenes[i];
        let icon = if s.kind == SceneKind::Map { "🗺" } else { "🖼" };
        let live = if self.in_session() && i == self.selected { "🔴 " } else { "" };
        if ui.selectable_label(i == self.selected, format!("{live}{icon} {}", s.name)).clicked() {
            self.select_scene(i);
        }
    }

    fn add_scene(&mut self, at: usize, kind: SceneKind, folder: &str) {
        let n = self.campaign.scenes.len() + 1;
        let mut scene = Scene::new(&format!("Scène {n}"), kind);
        scene.grid = self.campaign.settings.default_grid.clone();
        scene.folder = folder.into();
        self.campaign.scenes.insert(at, scene);
        // en session, on ne bascule pas l'écran joueurs (sauf s'il n'y a plus rien à montrer)
        if !self.in_session() || self.campaign.scenes.len() == 1 {
            self.select_scene(at);
        } else if at <= self.selected {
            self.selected += 1;
        }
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
            s.frozen = freeze.then(|| Frozen {
                scene: self.campaign.scenes[self.selected].clone(),
                characters: self.campaign.characters.clone(),
                combat: self.campaign.combat.clone(),
            });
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
            let roster = Roster { chars: &self.campaign.characters, thresholds: &self.campaign.thresholds };
            draw_scene(&ui.painter_at(rect), view, scene, roster, &mut self.assets, false);
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading("Scène");
        let scene = &mut self.campaign.scenes[self.selected];
        ui.text_edit_singleline(&mut scene.name);
        self.folder_ui(ui);
        let scene = &mut self.campaign.scenes[self.selected];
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
            let unit = self.campaign.settings.unit.clone();
            let g = &mut self.campaign.scenes[self.selected].grid;
            ui.checkbox(&mut g.show, "Afficher");
            ui.add(egui::DragValue::new(&mut g.px_per_cell).range(5.0..=500.0).speed(0.5).suffix(" px / case"));
            ui.add(egui::DragValue::new(&mut g.meters_per_cell).range(0.1..=100.0).speed(0.05).suffix(format!(" {unit} / case")));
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

    fn folder_ui(&mut self, ui: &mut egui::Ui) {
        let current = self.campaign.scenes[self.selected].folder.clone();
        let mut folders: Vec<String> = Vec::new();
        for s in &self.campaign.scenes {
            if !s.folder.is_empty() && !folders.contains(&s.folder) {
                folders.push(s.folder.clone());
            }
        }
        ui.horizontal(|ui| {
            let mut target = current.clone();
            let label = if current.is_empty() { "(aucun dossier)" } else { &current };
            egui::ComboBox::from_id_salt("scene-folder").selected_text(format!("📁 {label}")).show_ui(ui, |ui| {
                ui.selectable_value(&mut target, String::new(), "(aucun dossier)");
                for f in &folders {
                    ui.selectable_value(&mut target, f.clone(), f);
                }
            });
            if target != current {
                self.selected = self.campaign.move_to_folder(self.selected, &target);
            }
            if !current.is_empty() && self.folder_name.is_none() && ui.small_button("✏").on_hover_text("Renommer le dossier").clicked() {
                self.folder_name = Some(current.clone());
            }
        });
        let Some(mut name) = self.folder_name.take() else { return };
        let (mut ok, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            let edit = ui.add(egui::TextEdit::singleline(&mut name).desired_width(120.0));
            ok = ui.small_button("✔").clicked() || (edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
            cancel = ui.small_button("✖").clicked();
        });
        let new = name.trim();
        if ok && !(new == current || self.campaign.rename_folder(&current, new)) {
            self.status = format!("Dossier « {new} » : nom vide ou déjà pris.");
            ok = false;
        }
        if !ok && !cancel {
            self.folder_name = Some(name);
        }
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
        let hint = "Image posée sur le calque actif, au milieu de la carte. Outil Jetons : glisser pour la déplacer ; taille dans l'inspecteur du jeton.";
        if ui.button("+ Décor…").on_hover_text(hint).clicked() {
            if let Some(rel) = self.pick_image() {
                self.add_decor(ui.ctx(), rel);
            }
        }
    }

    fn add_decor(&mut self, ctx: &egui::Context, rel: String) {
        let in_session = self.in_session();
        let scene = &mut self.campaign.scenes[self.selected];
        let map = self.assets.map_size(ctx, scene);
        // taille d'origine en pixels de carte, réduite si elle dépasse la carte
        let img = self.assets.image(ctx, Some(&rel)).map_or(map, |t| t.size_vec2());
        let k = (map.x / img.x).min(map.y / img.y).min(1.0);
        let name = rel.rsplit('/').next().unwrap_or("Décor").to_owned();
        let mut t = Token::new(&name, (map / 2.0).into(), self.layer, in_session);
        t.size = img.x * k / scene.grid.px_per_cell;
        t.image = Some(rel);
        t.decor = true;
        scene.tokens.push(t);
        self.token = Some(scene.tokens.len() - 1);
        self.tool = Tool::Tokens;
    }

    fn tokens_ui(&mut self, ui: &mut egui::Ui) {
        let scene = &mut self.campaign.scenes[self.selected];
        ui.label("Outil Jetons : clic droit sur la carte pour en ajouter.");
        if self.session.is_some() {
            ui.label("En session, les ajouts naissent masqués.");
        }
        let chars = &self.campaign.characters;
        let name_of = |t: &Token| t.character.and_then(|id| chars.iter().find(|c| c.id == id)).map_or(t.name.clone(), |c| c.name.clone());
        let mut select = None;
        for (i, t) in scene.tokens.iter_mut().enumerate() {
            let name = if t.decor { format!("🖼 {}", t.name) } else { name_of(t) };
            ui.horizontal(|ui| {
                ui.checkbox(&mut t.hidden, "").on_hover_text("Masqué pour les joueurs");
                if ui.selectable_label(self.token == Some(i), name).clicked() {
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
            if t.decor {
                ui.add(egui::DragValue::new(&mut t.size).range(0.1..=500.0).speed(0.05).suffix(" case(s) de large"));
            } else {
                ui.color_edit_button_srgb(&mut t.color);
                ui.add(egui::DragValue::new(&mut t.size).range(0.5..=6.0).speed(0.05).suffix(" case(s)"));
            }
        });
        let current = names.get(t.layer).map_or("?", String::as_str);
        egui::ComboBox::from_id_salt("token-layer").selected_text(current).show_ui(ui, |ui| {
            for (l, name) in names.iter().enumerate() {
                ui.selectable_value(&mut t.layer, l, name);
            }
        });
        ui.checkbox(&mut t.hidden, "Masqué pour les joueurs");
        ui.add(egui::TextEdit::multiline(&mut t.notes).desired_rows(2).hint_text("📝 Notes MJ (jamais montrées aux joueurs)"));
        let (decor, image) = (t.decor, t.image.clone());
        let mut action = None;
        ui.horizontal(|ui| {
            let label = if decor { "Changer l'image…" } else { "Image…" };
            if ui.button(label).on_hover_text("Portrait rond pour un jeton, image libre pour un décor").clicked() {
                action = Some("image");
            }
            if !decor && image.is_some() && ui.small_button("✖").on_hover_text("Retirer l'image").clicked() {
                action = Some("no-image");
            }
            if decor && ui.button("Ajuster à la carte").on_hover_text("Centre le décor et lui donne la largeur de la carte").clicked() {
                action = Some("fit");
            }
        });
        self.image_label(ui, image);
        let ctx = ui.ctx().clone();
        match action {
            Some("image") => {
                if let Some(rel) = self.pick_image() {
                    self.campaign.scenes[self.selected].tokens[i].image = Some(rel);
                }
            }
            Some("no-image") => self.campaign.scenes[self.selected].tokens[i].image = None,
            Some(_) => {
                let scene = &mut self.campaign.scenes[self.selected];
                let map = self.assets.map_size(&ctx, scene);
                let t = &mut scene.tokens[i];
                t.pos = (map / 2.0).into();
                t.size = map.x / scene.grid.px_per_cell;
            }
            None => {}
        }
        let scene = &mut self.campaign.scenes[self.selected];
        let chars = &self.campaign.characters;
        let t = &mut scene.tokens[i];

        // fiche liée : nom, PV et pastille viennent de la fiche
        let linked = t.character;
        let current = linked.and_then(|id| chars.iter().find(|c| c.id == id)).map_or("(aucune fiche)".to_owned(), |c| c.name.clone());
        let mut link = linked;
        if !decor {
            egui::ComboBox::from_id_salt("token-sheet").selected_text(current).show_ui(ui, |ui| {
                ui.selectable_value(&mut link, None, "(aucune fiche)");
                for c in chars {
                    ui.selectable_value(&mut link, Some(c.id), &c.name);
                }
            });
        }
        t.character = link;
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            match linked {
                None if !decor && ui.button("Créer une fiche").clicked() => action = Some("create"),
                Some(id) if ui.button("Ouvrir la fiche").clicked() => {
                    self.sheet = Some(id);
                    self.sheet_open = true;
                }
                _ => {}
            }
            if ui.button("Dupliquer").on_hover_text("Copie le jeton (et la fiche d'un monstre, avec ses propres PV)").clicked() {
                action = Some("duplicate");
            }
            if ui.button(if decor { "🗑 Supprimer le décor" } else { "🗑 Supprimer le jeton" }).clicked() {
                action = Some("delete");
            }
        });
        let in_session = self.session.is_some();
        match action {
            Some("create") => {
                let name = self.campaign.scenes[self.selected].tokens[i].name.clone();
                let id = self.campaign.add_character(Character::new(0, &name, false));
                self.campaign.scenes[self.selected].tokens[i].character = Some(id);
                self.sheet = Some(id);
                self.sheet_open = true;
            }
            Some("duplicate") => {
                let mut copy = self.campaign.scenes[self.selected].tokens[i].clone();
                copy.pos[0] += self.campaign.scenes[self.selected].grid.px_per_cell;
                copy.hidden |= in_session; // règle « Studio OBS »
                let monster = copy.character.and_then(|id| self.campaign.character(id)).filter(|c| !c.player).cloned();
                if let Some(mut c) = monster {
                    c.name = format!("{} {}", c.name, self.campaign.characters.len() + 1);
                    c.hp = c.hp_max;
                    c.conditions.clear();
                    c.dead = false;
                    copy.character = Some(self.campaign.add_character(c));
                }
                let tokens = &mut self.campaign.scenes[self.selected].tokens;
                tokens.push(copy);
                self.token = Some(tokens.len() - 1);
            }
            Some(_) => {
                self.campaign.scenes[self.selected].tokens.remove(i);
                self.token = None;
            }
            None => {}
        }
    }

    fn sheets_window(&mut self, ctx: &egui::Context) {
        let mut open = self.sheet_open;
        egui::Window::new("📜 Fiches").open(&mut open).default_width(420.0).vscroll(true).show(ctx, |ui| {
            let c = &mut self.campaign;
            ui.horizontal_wrapped(|ui| {
                let current = self.sheet.and_then(|id| c.character(id)).map_or("Choisir…".to_owned(), |c| c.name.clone());
                egui::ComboBox::from_id_salt("sheet-pick").selected_text(current).show_ui(ui, |ui| {
                    for ch in &c.characters {
                        let tag = if ch.player { "🧝" } else { "👹" };
                        ui.selectable_value(&mut self.sheet, Some(ch.id), format!("{tag} {}", ch.name));
                    }
                });
                if ui.button("+ Joueur").clicked() {
                    self.sheet = Some(c.add_character(Character::new(0, "Personnage", true)));
                }
                if ui.button("+ Monstre / PNJ").clicked() {
                    self.sheet = Some(c.add_character(Character::new(0, "Créature", false)));
                }
                if let Some(id) = self.sheet.filter(|&id| c.character(id).is_some()) {
                    if ui.button("🗑").on_hover_text("Supprimer la fiche (détachée des jetons et de l'initiative)").clicked() {
                        c.remove_character(id);
                        self.sheet = None;
                    }
                }
            });
            ui.separator();
            match self.sheet.and_then(|id| c.characters.iter_mut().find(|ch| ch.id == id)) {
                Some(ch) => sheet::sheet_ui(ui, ch),
                None => {
                    ui.label("Aucune fiche sélectionnée.");
                }
            }
        });
        self.sheet_open = open;
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.settings_open;
        egui::Window::new("⚙ Réglages").open(&mut open).default_width(360.0).show(ctx, |ui| {
            let Campaign { settings: st, thresholds: th, .. } = &mut self.campaign;
            ui.heading("Distances");
            ui.horizontal(|ui| {
                ui.label("Unité");
                ui.selectable_value(&mut st.unit, "m".to_owned(), "mètres");
                ui.selectable_value(&mut st.unit, "ft".to_owned(), "pieds");
            });
            ui.label("Grille des nouvelles scènes (en 5e, une case = 1,5 m = 5 ft) :");
            ui.horizontal(|ui| {
                let g = &mut st.default_grid;
                ui.add(egui::DragValue::new(&mut g.px_per_cell).range(5.0..=500.0).speed(0.5).suffix(" px / case"));
                ui.add(egui::DragValue::new(&mut g.meters_per_cell).range(0.1..=100.0).speed(0.05).suffix(format!(" {} / case", st.unit)));
            });
            ui.separator();
            ui.heading("Pastilles d'état");
            let pct = |v: f64, _| format!("{:.0} %", v * 100.0);
            ui.horizontal(|ui| {
                ui.label("🟢 à partir de");
                ui.add(egui::DragValue::new(&mut th.healthy).range(0.0..=1.0).speed(0.01).custom_formatter(pct));
                ui.label("🟠 à partir de");
                ui.add(egui::DragValue::new(&mut th.wounded).range(0.0..=th.healthy).speed(0.01).custom_formatter(pct));
            });
            ui.label("En dessous : 🔴 ; 0 PV : gris ; mort : noir (manuel).");
            ui.separator();
            ui.heading("Écran joueurs (à l'ouverture de la session)");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut st.monitor).range(0..=8).prefix("écran n° "));
                ui.checkbox(&mut st.fullscreen, "Plein écran");
            });
            ui.checkbox(&mut st.ruler_public, "Règle de mesure visible des joueurs");
        });
        self.settings_open = open;
    }

    fn combat_panel(&mut self, ui: &mut egui::Ui) {
        let Campaign { scenes, characters, combat, thresholds, .. } = &mut self.campaign;
        let scene = &scenes[self.selected];
        let Some(fight) = combat else {
            ui.horizontal(|ui| {
                ui.strong("⚔ Combat");
                if ui.button("Démarrer avec les jetons de la scène").clicked() {
                    let mut fight = Combat::default();
                    scene.tokens.iter().filter_map(|t| t.character).for_each(|id| fight.add(id));
                    *combat = Some(fight);
                }
                ui.label("Les jetons doivent être liés à une fiche (inspecteur → Jetons).");
            });
            return;
        };
        let mut end = false;
        ui.horizontal(|ui| {
            ui.strong(format!("⚔ Round {}", fight.round));
            if ui.button("Tour suivant ▶").clicked() {
                fight.next_turn(characters);
            }
            if ui.button("Trier").on_hover_text("Par initiative décroissante").clicked() {
                fight.sort();
            }
            let mut add = None;
            egui::ComboBox::from_id_salt("combat-add").selected_text("+ Ajouter").show_ui(ui, |ui| {
                for c in characters.iter().filter(|c| !fight.entries.iter().any(|e| e.character == c.id)) {
                    if ui.selectable_label(false, &c.name).clicked() {
                        add = Some(c.id);
                    }
                }
            });
            if let Some(id) = add {
                fight.add(id);
            }
            if ui.button("Fin du combat").clicked() {
                end = true;
            }
        });
        let mut remove = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("initiative").num_columns(8).striped(true).show(ui, |ui| {
                for (i, e) in fight.entries.iter_mut().enumerate() {
                    let Some(c) = characters.iter_mut().find(|c| c.id == e.character) else { continue };
                    ui.label(if i == fight.turn { "▶" } else { "" });
                    ui.add(egui::DragValue::new(&mut e.initiative).range(-10..=50))
                        .on_hover_text(format!("Bonus d'initiative {}", signed(c.initiative_bonus())));
                    ui.horizontal(|ui| {
                        health_dot(ui.painter(), ui.cursor().min + Vec2::new(7.0, 9.0), 6.0, c.health(thresholds));
                        ui.add_space(16.0);
                        if ui.link(&c.name).on_hover_text(c.health(thresholds).label()).clicked() {
                            self.sheet = Some(c.id);
                            self.sheet_open = true;
                        }
                        if !scene.character_visible_to_players(c.id) {
                            ui.weak("(masqué)").on_hover_text("Aucun jeton visible des joueurs dans cette scène");
                        }
                    });
                    ui.horizontal(|ui| {
                        let temp = if c.temp_hp > 0 { format!(" +{}", c.temp_hp) } else { String::new() };
                        ui.label(format!("PV {}/{}{temp}", c.hp, c.hp_max));
                        let buf = self.hp_input.entry(c.id).or_default();
                        let r = ui.add(egui::TextEdit::singleline(buf).desired_width(50.0).hint_text("-7 / +3"));
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            match c.apply_hp(buf) {
                                Ok(()) => buf.clear(),
                                Err(err) => self.status = err,
                            }
                        }
                    });
                    ui.label(format!("CA {}", c.ac));
                    ui.vertical(|ui| sheet::conditions_ui(ui, c));
                    sheet::death_ui(ui, c);
                    if ui.small_button("✖").on_hover_text("Retirer du combat").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(i) = remove {
            fight.remove(i);
        }
        if end {
            *combat = None;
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
            let title = if z.notes.is_empty() { "📝 Notes" } else { "📝 Notes ✓" };
            egui::CollapsingHeader::new(title).id_salt(("zone-notes", i)).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut z.notes).desired_rows(3).hint_text("Trouvailles possibles, pièges… (MJ uniquement)"));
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
        let unit = &self.campaign.settings.unit;
        let mut remove = None;
        for (i, d) in scene.drawings.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.hidden, "").on_hover_text("Masqué pour les joueurs");
                ui.color_edit_button_srgb(&mut d.color);
                ui.label(d.shape.label(&grid, unit));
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
                    let started = resp.drag_started_by(PointerButton::Primary);
                    if let Some(p) = pointer.filter(|_| started || resp.clicked()) {
                        self.token = token_at(scene, view, p, &mut self.assets, &ctx);
                        self.dragging = self.token.filter(|_| started);
                        // règle automatique : du point de départ du jeton à la case visée
                        self.ruler = self.dragging.filter(|&i| !scene.tokens[i].decor).map(|i| [scene.tokens[i].pos; 2]);
                    }
                    if let (Some(i), Some(p)) = (self.dragging, pointer) {
                        scene.tokens[i].pos = view.to_map(p);
                        if let Some(r) = &mut self.ruler {
                            r[1] = scene.grid.snap(scene.tokens[i].pos);
                        }
                    }
                    if resp.drag_stopped_by(PointerButton::Primary) {
                        if let Some(i) = self.dragging.take() {
                            let t = &mut scene.tokens[i];
                            if !t.decor {
                                t.pos = scene.grid.snap(t.pos); // un décor se pose librement
                            }
                            self.ruler = None;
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
                        scene.zones.push(Zone { name, points: std::mem::take(&mut self.draft), ..Default::default() });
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

        let roster = Roster { chars: &self.campaign.characters, thresholds: &self.campaign.thresholds };
        draw_scene(&painter, view, scene, roster, &mut self.assets, true);
        if let Some(t) = self.token.and_then(|i| scene.tokens.get(i)) {
            let r = scene.grid.px_per_cell * t.size * view.scale * 0.5 + 3.0;
            painter.circle_stroke(view.to_screen(t.pos), r, Stroke::new(2.0, Color32::YELLOW));
        }
        let unit = &self.campaign.settings.unit;
        draw_overlay(&painter, view, &scene.grid, unit, &overlay(self.ruler, self.ping, &ctx));
        // notes MJ sous le curseur (jeton d'abord, sinon zone) : régie uniquement
        if let Some(h) = resp.hover_pos().filter(|_| !ctx.input(|i| i.pointer.any_down())) {
            let token_note = token_at(scene, view, h, &mut self.assets, &ctx).map(|i| &scene.tokens[i].notes).filter(|n| !n.is_empty());
            let zone_note = || fog::zone_at(&scene.zones, view.to_map(h)).map(|i| &scene.zones[i].notes).filter(|n| !n.is_empty());
            if let Some(note) = token_note.or_else(zone_note) {
                note_box(&painter, resp.rect, h, note);
            }
        }
        if let Some(d) = self.drawing.and_then(|i| scene.drawings.get(i)) {
            let label = d.shape.label(&scene.grid, unit);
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
        let c = &self.campaign;
        let (scene, characters, combat) = match &s.frozen {
            Some(f) => (f.scene.clone(), f.characters.clone(), f.combat.clone()),
            None => (c.scenes[self.selected].clone(), c.characters.clone(), c.combat.clone()),
        };
        let thresholds = c.thresholds.clone();
        let unit = c.settings.unit.clone();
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
                let roster = Roster { chars: &characters, thresholds: &thresholds };
                draw_scene(&painter, view, &scene, roster, assets, false);
                draw_overlay(&painter, view, &scene.grid, &unit, &overlay);
                if let Some(combat) = &combat {
                    draw_initiative(&painter, resp.rect, combat, &scene, roster);
                }
            }
            closed = ui.ctx().input(|i| i.viewport().close_requested());
        });
        if closed {
            self.session = None;
        }
    }
}

/// Le jeton le plus haut sous `p` (écran), seulement sur les calques affichés en régie.
/// Élément sous le curseur. Un jeton passe avant un décor, même sur un calque plus bas (un grand décor ne le cache pas au clic).
fn token_at(scene: &Scene, view: View, p: Pos2, assets: &mut Assets, ctx: &egui::Context) -> Option<usize> {
    let m = view.to_map(p);
    let r = scene.grid.px_per_cell * 0.5;
    let shown = |t: &Token| scene.layers.get(t.layer).is_some_and(|l| l.gm);
    let mut under = |t: &Token| match t.decor {
        true => decor_rect(view, &scene.grid, t, assets.image(ctx, t.image.as_deref()).map(|t| t.size_vec2())).contains(p),
        false => (t.pos[0] - m[0]).hypot(t.pos[1] - m[1]) < r * t.size,
    };
    let hits = scene.tokens.iter().enumerate().filter(|(_, t)| shown(t) && under(t));
    hits.max_by_key(|&(i, t)| (!t.decor, t.layer, i)).map(|(i, _)| i)
}

/// Encadré de note près du curseur, gardé dans la zone visible.
fn note_box(painter: &egui::Painter, area: egui::Rect, at: Pos2, text: &str) {
    let galley = painter.layout(text.to_owned(), egui::FontId::proportional(15.0), Color32::WHITE, 320.0);
    let size = galley.size() + Vec2::splat(16.0);
    let mut min = at + Vec2::new(16.0, 16.0);
    min.x = min.x.min(area.right() - size.x).max(area.left());
    min.y = min.y.min(area.bottom() - size.y).max(area.top());
    let rect = egui::Rect::from_min_size(min, size);
    painter.rect_filled(rect, 6.0, Color32::from_rgba_unmultiplied(30, 25, 10, 235));
    painter.rect_stroke(rect, 6.0, Stroke::new(1.0, Color32::from_rgb(230, 190, 90)), egui::StrokeKind::Inside);
    painter.galley(rect.min + Vec2::splat(8.0), galley, Color32::WHITE);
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
        egui::Panel::bottom("combat").resizable(true).default_size(160.0).show(ui, |ui| self.combat_panel(ui));
        egui::CentralPanel::default().show(ui, |ui| self.map_editor(ui));
        self.sheets_window(&ctx);
        self.settings_window(&ctx);
        self.player_window(&ctx);

        // une modification n'est validée (historique + sauvegarde auto) qu'une fois la souris relâchée
        if self.campaign != self.committed && !ctx.input(|i| i.pointer.any_down()) {
            self.commit();
        }
    }
}
