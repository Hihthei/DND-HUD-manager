//! Régie (fenêtre principale) + écran joueurs (2ᵉ fenêtre, même état, rendu filtré).
use crate::model::{Campaign, Scene, SceneKind, Token};
use crate::render::{View, draw_scene};
use crate::storage;
use eframe::egui::{self, Color32, Key, KeyboardShortcut, Modifiers, Sense, Stroke, TextureHandle, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const UNDO_LIMIT: usize = 200;

struct Session {
    /// `Some` = écran joueurs figé sur cet instantané.
    frozen: Option<Scene>,
    blackout: bool,
    monitor: usize,
    fullscreen: bool,
}

/// Textures chargées depuis le dossier de campagne ; `None` = échec de chargement (non réessayé).
#[derive(Default)]
struct Textures(HashMap<String, Option<TextureHandle>>);

impl Textures {
    fn get(&mut self, ctx: &egui::Context, dir: Option<&Path>, rel: Option<&str>) -> Option<TextureHandle> {
        let (dir, rel) = (dir?, rel?);
        self.0
            .entry(rel.to_owned())
            .or_insert_with(|| {
                let img = image::open(dir.join(rel)).map_err(|e| eprintln!("image {rel} : {e}")).ok()?;
                // les GPU refusent les textures trop grandes : on réduit en gardant les proportions
                let max = ctx.input(|i| i.max_texture_side) as u32;
                let img = if img.width() > max || img.height() > max { img.thumbnail(max, max) } else { img };
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                Some(ctx.load_texture(rel, egui::ColorImage::from_rgba_unmultiplied(size, &rgba), Default::default()))
            })
            .clone()
    }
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
    token: Option<usize>,
    dragging: Option<usize>,
    textures: Textures,
    session: Option<Session>,
    status: String,
}

impl App {
    pub fn new(dir: Option<PathBuf>, campaign: Campaign, status: String) -> Self {
        Self {
            dir,
            committed: campaign.clone(),
            campaign,
            undo: Vec::new(),
            redo: Vec::new(),
            selected: 0,
            token: None,
            dragging: None,
            textures: Textures::default(),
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

    fn scene(&mut self) -> &mut Scene {
        &mut self.campaign.scenes[self.selected]
    }

    fn texture(&mut self, ctx: &egui::Context, scene: usize) -> Option<TextureHandle> {
        let rel = self.campaign.scenes.get(scene)?.image.as_deref();
        self.textures.get(ctx, self.dir.as_deref(), rel)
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
                    self.dir = Some(d);
                    self.textures = Textures::default();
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
                self.session = Some(Session { frozen: None, blackout: false, monitor: 0, fullscreen: false });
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
                self.selected = i;
                self.token = None;
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (label, kind) in [("+ Carte", SceneKind::Map), ("+ Image", SceneKind::Image)] {
                if ui.button(label).clicked() {
                    let n = self.campaign.scenes.len() + 1;
                    self.campaign.scenes.insert(self.selected + 1, Scene::new(&format!("Scène {n}"), kind));
                    if !self.in_session() {
                        self.selected += 1; // en session, on ne bascule pas l'écran joueurs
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
                self.selected = self.selected.min(n - 2);
                self.token = None;
            }
        });
    }

    fn session_panel(&mut self, ui: &mut egui::Ui) {
        let next = self.selected + 1;
        let has_next = next < self.campaign.scenes.len();
        if ui.add_enabled(has_next, egui::Button::new("Scène suivante ▶")).clicked() {
            self.selected = next;
            self.token = None;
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
            let tex = self.texture(ui.ctx(), next);
            let view = View::for_scene(rect, tex.as_ref());
            draw_scene(ui.painter(), view, &self.campaign.scenes[next], tex.as_ref(), false);
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let dir = self.dir.clone();
        let in_session = self.in_session();
        let has_tex = self.texture(ui.ctx(), self.selected).is_some();
        let scene = self.scene();
        ui.heading("Scène");
        ui.text_edit_singleline(&mut scene.name);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut scene.kind, SceneKind::Map, "🗺 Carte");
            ui.selectable_value(&mut scene.kind, SceneKind::Image, "🖼 Image");
        });
        ui.horizontal(|ui| {
            if ui.button("Image…").clicked() {
                match &dir {
                    None => self.status = "Enregistrez d'abord la campagne (« Enregistrer sous… »).".into(),
                    Some(d) => {
                        let file = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg", "webp"]).pick_file();
                        if let Some(f) = file {
                            match storage::import_image(d, &f) {
                                Ok(rel) => {
                                    self.textures.0.remove(&rel); // recharger si remplacée
                                    self.campaign.scenes[self.selected].image = Some(rel);
                                }
                                Err(e) => self.status = format!("⚠ Import impossible : {e}"),
                            }
                        }
                    }
                }
            }
            let scene = &self.campaign.scenes[self.selected];
            match &scene.image {
                Some(p) if !has_tex => ui.colored_label(Color32::LIGHT_RED, format!("{p} introuvable")),
                Some(p) => ui.label(p),
                None => ui.label("(aucune)"),
            };
        });
        let scene = &mut self.campaign.scenes[self.selected];
        if scene.kind == SceneKind::Image {
            return;
        }

        ui.separator();
        ui.heading("Grille");
        let g = &mut scene.grid;
        ui.checkbox(&mut g.show, "Afficher");
        ui.add(egui::DragValue::new(&mut g.px_per_cell).range(5.0..=500.0).speed(0.5).suffix(" px / case"));
        ui.add(egui::DragValue::new(&mut g.meters_per_cell).range(0.1..=100.0).speed(0.05).suffix(" m / case"));
        ui.horizontal(|ui| {
            ui.label("Décalage");
            ui.add(egui::DragValue::new(&mut g.offset[0]).speed(0.5).prefix("x "));
            ui.add(egui::DragValue::new(&mut g.offset[1]).speed(0.5).prefix("y "));
        });

        ui.separator();
        ui.heading("Jetons");
        ui.label("Clic droit sur la carte : ajouter un jeton.");
        if in_session {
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
        let t = &mut scene.tokens[i];
        ui.text_edit_singleline(&mut t.name);
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(&mut t.color);
            ui.add(egui::DragValue::new(&mut t.size).range(0.5..=6.0).speed(0.05).suffix(" case(s)"));
        });
        ui.checkbox(&mut t.hidden, "Masqué pour les joueurs");
        if ui.button("🗑 Supprimer le jeton").clicked() {
            scene.tokens.remove(i);
            self.token = None;
        }
    }

    fn map_editor(&mut self, ui: &mut egui::Ui) {
        let tex = self.texture(ui.ctx(), self.selected);
        let in_session = self.in_session();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let view = View::for_scene(resp.rect, tex.as_ref());
        let scene = &mut self.campaign.scenes[self.selected];

        if scene.kind == SceneKind::Map {
            let hit = |scene: &Scene, p| {
                let p = view.to_map(p);
                let r = scene.grid.px_per_cell * 0.5;
                // le plus haut (dernier dessiné) en priorité
                scene.tokens.iter().rposition(|t| {
                    (t.pos[0] - p[0]).hypot(t.pos[1] - p[1]) < r * t.size
                })
            };
            let pointer = resp.interact_pointer_pos();
            if let Some(p) = pointer.filter(|_| resp.drag_started() || resp.clicked()) {
                self.token = hit(scene, p);
                self.dragging = self.token.filter(|_| resp.drag_started());
            }
            if let (Some(i), Some(p)) = (self.dragging, pointer) {
                scene.tokens[i].pos = view.to_map(p);
            }
            if resp.drag_stopped() {
                if let Some(i) = self.dragging.take() {
                    scene.tokens[i].pos = scene.grid.snap(scene.tokens[i].pos);
                }
            }
            if let Some(p) = pointer.filter(|_| resp.secondary_clicked()) {
                let n = scene.tokens.len() + 1;
                scene.tokens.push(Token::new(&format!("Jeton {n}"), scene.grid.snap(view.to_map(p)), in_session));
                self.token = Some(scene.tokens.len() - 1);
            }
        }

        draw_scene(&painter, view, scene, tex.as_ref(), true);
        if let Some(t) = self.token.and_then(|i| scene.tokens.get(i)) {
            let r = scene.grid.px_per_cell * t.size * view.scale * 0.5 + 3.0;
            painter.circle_stroke(view.to_screen(t.pos), r, Stroke::new(2.0, Color32::YELLOW));
        }
    }

    fn player_window(&mut self, ctx: &egui::Context) {
        let Some(s) = &self.session else { return };
        let scene = s.frozen.clone().unwrap_or_else(|| self.campaign.scenes[self.selected].clone());
        let blackout = s.blackout;
        let mut vb = egui::ViewportBuilder::default().with_title("Écran joueurs").with_inner_size([900.0, 650.0]);
        if s.fullscreen {
            vb = vb.with_monitor(s.monitor).with_fullscreen(true);
        }
        let tex = self.textures.get(ctx, self.dir.as_deref(), scene.image.as_deref());
        let mut closed = false;
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("players"), vb, |ui, _| {
            let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::hover());
            painter.rect_filled(resp.rect, 0.0, Color32::BLACK);
            if !blackout {
                draw_scene(&painter, View::for_scene(resp.rect, tex.as_ref()), &scene, tex.as_ref(), false);
            }
            closed = ui.ctx().input(|i| i.viewport().close_requested());
        });
        if closed {
            self.session = None;
        }
    }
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
        // l'historique ou une suppression peuvent invalider les index
        self.selected = self.selected.min(self.campaign.scenes.len() - 1);
        self.token = self.token.filter(|&i| i < self.campaign.scenes[self.selected].tokens.len());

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
        egui::Panel::right("inspector").default_size(240.0).show(ui, |ui| {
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
