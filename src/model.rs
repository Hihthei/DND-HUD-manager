//! Données de campagne : sérialisables, sans dépendance à egui.
use crate::character::{Character, Thresholds};
use crate::combat::Combat;
use crate::drawing::Drawing;
use crate::fog::{Fog, Zone};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Campaign {
    pub name: String,
    pub scenes: Vec<Scene>,
    /// Fiches des personnages, monstres et PNJ (partagées par toutes les scènes).
    pub characters: Vec<Character>,
    pub combat: Option<Combat>,
    pub thresholds: Thresholds,
    pub settings: Settings,
}

/// Réglages de la campagne (fenêtre « Réglages »).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    /// Unité affichée pour les distances (« m », « ft »…).
    pub unit: String,
    /// Grille des nouvelles scènes.
    pub default_grid: Grid,
    /// Écran joueurs à l'ouverture d'une session.
    pub monitor: usize,
    pub fullscreen: bool,
    pub ruler_public: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { unit: "m".into(), default_grid: Grid::default(), monitor: 0, fullscreen: false, ruler_public: false }
    }
}

impl Default for Campaign {
    fn default() -> Self {
        Self {
            name: "Nouvelle campagne".into(),
            scenes: vec![Scene::new("Scène 1", SceneKind::Map)],
            characters: Vec::new(),
            combat: None,
            thresholds: Thresholds::default(),
            settings: Settings::default(),
        }
    }
}

impl Campaign {
    pub fn character(&self, id: u32) -> Option<&Character> {
        self.characters.iter().find(|c| c.id == id)
    }

    /// Ajoute une fiche avec un identifiant neuf et le renvoie.
    pub fn add_character(&mut self, mut c: Character) -> u32 {
        c.id = self.characters.iter().map(|c| c.id + 1).max().unwrap_or(1);
        self.characters.push(c);
        self.characters.last().unwrap().id
    }

    /// Supprime une fiche, la détache des jetons et la retire de l'initiative.
    pub fn remove_character(&mut self, id: u32) {
        self.characters.retain(|c| c.id != id);
        for t in self.scenes.iter_mut().flat_map(|s| s.tokens.iter_mut()) {
            if t.character == Some(id) {
                t.character = None;
            }
        }
        if let Some(combat) = &mut self.combat {
            while let Some(i) = combat.entries.iter().position(|e| e.character == id) {
                combat.remove(i);
            }
        }
    }

    /// Range la scène `i` à la fin du dossier `folder` (en fin de liste si le dossier n'existe pas) et renvoie sa nouvelle position.
    pub fn move_to_folder(&mut self, i: usize, folder: &str) -> usize {
        let mut scene = self.scenes.remove(i);
        scene.folder = folder.into();
        let at = self.scenes.iter().rposition(|s| s.folder == folder).map_or(self.scenes.len(), |j| j + 1);
        self.scenes.insert(at, scene);
        at
    }

    /// Renomme un dossier, sauf vers un nom vide ou déjà pris (les dossiers ne fusionnent pas).
    pub fn rename_folder(&mut self, old: &str, new: &str) -> bool {
        if new.is_empty() || self.scenes.iter().any(|s| s.folder == new) {
            return false;
        }
        self.scenes.iter_mut().filter(|s| s.folder == old).for_each(|s| s.folder = new.into());
        true
    }

    /// v1 → v2 : l'image plein cadre d'un calque devient un décor de la taille de la carte (`map_size` en pixels).
    pub fn migrate_layer_images(&mut self, map_size: impl Fn(&Scene) -> [f32; 2]) {
        for scene in &mut self.scenes {
            let [w, h] = map_size(scene);
            for li in (0..scene.layers.len()).rev() {
                let Some(image) = scene.layers[li].image.take() else { continue };
                let name = image.rsplit('/').next().unwrap_or("Décor").to_owned();
                let size = w / scene.grid.px_per_cell;
                let t = Token { name, pos: [w / 2.0, h / 2.0], size, layer: li, image: Some(image), decor: true, ..Default::default() };
                scene.tokens.insert(0, t); // sous les jetons du calque, comme avant
            }
        }
    }

    /// Répare ce qu'un fichier édité à la main pourrait casser : au moins une scène, un calque par scène.
    pub fn normalize(&mut self) {
        if self.scenes.is_empty() {
            self.scenes.push(Scene::default());
        }
        for s in &mut self.scenes {
            if s.layers.is_empty() {
                s.layers.push(Layer::new("Jetons", false));
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SceneKind {
    /// Image plein écran (taverne, portrait, ambiance).
    Image,
    /// Carte avec grille et jetons.
    #[default]
    Map,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Scene {
    pub name: String,
    /// Dossier de rangement (« Session 1 »…) ; vide = hors dossier. Les scènes d'un dossier se suivent.
    pub folder: String,
    pub kind: SceneKind,
    /// Chemin relatif au dossier de campagne (ex. "images/taverne.png").
    pub image: Option<String>,
    pub grid: Grid,
    /// Dessinés dans l'ordre (le dernier au-dessus). Toujours au moins un.
    pub layers: Vec<Layer>,
    pub tokens: Vec<Token>,
    pub zones: Vec<Zone>,
    pub fog: Fog,
    /// Dessins et gabarits, au-dessus des jetons, sous le brouillard.
    pub drawings: Vec<Drawing>,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new("Scène", SceneKind::Map)
    }
}

impl Scene {
    pub fn new(name: &str, kind: SceneKind) -> Self {
        Self {
            name: name.into(),
            folder: String::new(),
            kind,
            image: None,
            grid: Grid::default(),
            layers: vec![Layer::new("Jetons", false)],
            tokens: Vec::new(),
            zones: Vec::new(),
            fog: Fog::default(),
            drawings: Vec::new(),
        }
    }

    /// Visible sur l'écran joueurs : ni masqué, ni sur un calque masqué (ou inconnu).
    pub fn token_visible_to_players(&self, t: &Token) -> bool {
        !t.hidden && self.layers.get(t.layer).is_some_and(|l| l.players)
    }

    /// Une créature n'apparaît dans l'initiative des joueurs que si l'un de ses jetons leur est visible ici.
    pub fn character_visible_to_players(&self, id: u32) -> bool {
        self.tokens.iter().any(|t| t.character == Some(id) && self.token_visible_to_players(t))
    }

    /// Échange deux calques en gardant chaque jeton sur son calque.
    pub fn swap_layers(&mut self, a: usize, b: usize) {
        self.layers.swap(a, b);
        for t in &mut self.tokens {
            t.layer = if t.layer == a { b } else if t.layer == b { a } else { t.layer };
        }
    }

    /// Supprime un calque et ses jetons (comme un logiciel d'image). Garde au moins un calque.
    pub fn remove_layer(&mut self, i: usize) {
        if self.layers.len() <= 1 {
            return;
        }
        self.layers.remove(i);
        self.tokens.retain(|t| t.layer != i);
        for t in &mut self.tokens {
            if t.layer > i {
                t.layer -= 1;
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Layer {
    pub name: String,
    /// Affiché dans la régie.
    pub gm: bool,
    /// Affiché sur l'écran joueurs.
    pub players: bool,
    /// Ancienne image de décor plein cadre (v1), convertie en jeton décor au chargement.
    #[serde(skip_serializing)]
    pub image: Option<String>,
}

impl Default for Layer {
    fn default() -> Self {
        Self::new("Calque", false)
    }
}

impl Layer {
    /// Règle « Studio OBS » : un calque créé en session naît masqué pour les joueurs.
    pub fn new(name: &str, in_session: bool) -> Self {
        Self { name: name.into(), gm: true, players: !in_session, image: None }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Grid {
    pub show: bool,
    pub px_per_cell: f32,
    /// Distance représentée par une case, dans l'unité des réglages (nom historique).
    pub meters_per_cell: f32,
    /// Décalage de la grille en pixels de carte, pour l'aligner sur une grille dessinée.
    pub offset: [f32; 2],
}

impl Default for Grid {
    fn default() -> Self {
        Self { show: true, px_per_cell: 50.0, meters_per_cell: 1.0, offset: [0.0, 0.0] }
    }
}

impl Grid {
    /// Centre de la case contenant `p` (pixels de carte).
    pub fn snap(&self, p: [f32; 2]) -> [f32; 2] {
        let c = self.px_per_cell;
        let f = |v: f32, o: f32| ((v - o) / c).floor().mul_add(c, o) + c / 2.0;
        [f(p[0], self.offset[0]), f(p[1], self.offset[1])]
    }

    /// Distance en cases selon la règle 5e : une diagonale compte pour une case.
    pub fn cells_between(&self, a: [f32; 2], b: [f32; 2]) -> f32 {
        ((b[0] - a[0]).abs().max((b[1] - a[1]).abs()) / self.px_per_cell).round()
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Token {
    pub name: String,
    /// Centre du jeton, en pixels de carte.
    pub pos: [f32; 2],
    pub color: [u8; 3],
    /// Taille en cases (1 = moyenne, 2 = grande…).
    pub size: f32,
    /// Masqué = invisible sur l'écran joueurs.
    pub hidden: bool,
    /// Index du calque dans `Scene::layers`.
    pub layer: usize,
    /// Fiche liée (`Character::id`) : nom, PV et pastille viennent de la fiche.
    pub character: Option<u32>,
    /// Aide-mémoire MJ (« ce coffre contient… »), jamais montré aux joueurs.
    pub notes: String,
    /// Image (chemin relatif au dossier de campagne) : portrait rond, ou décor rectangulaire.
    pub image: Option<String>,
    /// Décor : image posée librement (proportions gardées, largeur = `size` cases), sans nom ni pastille.
    pub decor: bool,
}

impl Default for Token {
    fn default() -> Self {
        Self { name: "Jeton".into(), pos: [0.0, 0.0], color: [200, 60, 60], size: 1.0, hidden: false, layer: 0, character: None, notes: String::new(), image: None, decor: false }
    }
}

impl Token {
    /// Règle « Studio OBS » : ce qui est ajouté en session naît masqué.
    pub fn new(name: &str, pos: [f32; 2], layer: usize, in_session: bool) -> Self {
        Self { name: name.into(), pos, layer, hidden: in_session, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_to_cell_center() {
        let g = Grid { px_per_cell: 50.0, offset: [10.0, 0.0], ..Default::default() };
        assert_eq!(g.snap([12.0, 49.0]), [35.0, 25.0]);
        assert_eq!(g.snap([5.0, 51.0]), [-15.0, 75.0]);
        assert_eq!(g.cells_between([35.0, 25.0], [185.0, 125.0]), 3.0); // 3 cases en x, 2 en y
    }

    #[test]
    fn folders_stay_contiguous() {
        let mut c = Campaign::default();
        for (n, f) in [("A", "S1"), ("B", "S2"), ("C", "S1")] {
            c.scenes.push(Scene { name: n.into(), folder: f.into(), ..Default::default() });
        }
        // [Scène 1, A(S1), B(S2), C(S1)] : C rejoint la fin de S1
        assert_eq!(c.move_to_folder(3, "S1"), 3 - 1);
        let names: Vec<_> = c.scenes.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Scène 1", "A", "C", "B"]);
        assert_eq!(c.move_to_folder(0, "S3"), 3); // nouveau dossier : en fin de liste
        assert!(!c.rename_folder("S1", "S2")); // pas de fusion
        assert!(c.rename_folder("S1", "Session 1"));
        assert_eq!(c.scenes.iter().filter(|s| s.folder == "Session 1").count(), 2);
    }

    #[test]
    fn layer_image_becomes_decor() {
        let mut c = Campaign::default();
        c.scenes[0].tokens.push(Token::default());
        c.scenes[0].layers[0].image = Some("images/murs.png".into());
        c.migrate_layer_images(|_| [1000.0, 500.0]);
        let s = &c.scenes[0];
        assert_eq!(s.layers[0].image, None);
        let d = &s.tokens[0];
        assert!(d.decor && d.image.as_deref() == Some("images/murs.png"));
        assert_eq!((d.pos, d.size, d.name.as_str()), ([500.0, 250.0], 20.0, "murs.png"));
        assert!(serde_json::to_string(&s.layers[0]).unwrap().find("image").is_none());
    }

    #[test]
    fn session_tokens_are_born_hidden() {
        assert!(Token::new("Gobelin", [0.0, 0.0], 0, true).hidden);
        assert!(!Token::new("Gobelin", [0.0, 0.0], 0, false).hidden);
        assert!(!Layer::new("Embuscade", true).players);
    }

    #[test]
    fn characters_link_tokens_and_combat() {
        let mut c = Campaign::default();
        let a = c.add_character(Character::new(0, "Gobelin", false));
        let b = c.add_character(Character::new(0, "Gobelin 2", false));
        assert_ne!(a, b);
        let scene = &mut c.scenes[0];
        scene.tokens.push(Token { character: Some(a), ..Default::default() });
        scene.tokens.push(Token { character: Some(b), hidden: true, ..Default::default() });
        assert!(scene.character_visible_to_players(a));
        assert!(!scene.character_visible_to_players(b)); // jeton masqué : absent de l'initiative joueurs
        let mut combat = Combat::default();
        combat.add(a);
        combat.add(b);
        c.combat = Some(combat);
        c.remove_character(a);
        assert_eq!(c.scenes[0].tokens[0].character, None);
        assert_eq!(c.combat.unwrap().entries.len(), 1);
    }

    #[test]
    fn layers_keep_their_tokens() {
        let mut s = Scene::new("A", SceneKind::Map);
        s.layers.push(Layer::new("Ennemis", false));
        s.layers.push(Layer::new("Décor", false));
        s.tokens = (0..3).map(|l| Token::new(&format!("t{l}"), [0.0; 2], l, false)).collect();
        s.swap_layers(0, 2);
        assert_eq!(s.tokens.iter().map(|t| t.layer).collect::<Vec<_>>(), [2, 1, 0]);
        s.remove_layer(1); // « Ennemis » et son jeton t1
        assert_eq!(s.tokens.iter().map(|t| (t.name.as_str(), t.layer)).collect::<Vec<_>>(), [("t0", 1), ("t2", 0)]);
        s.layers[1].players = false;
        assert!(!s.token_visible_to_players(&s.tokens[0]));
        assert!(s.token_visible_to_players(&s.tokens[1]));
        s.remove_layer(0);
        s.remove_layer(0); // le dernier calque reste
        assert_eq!(s.layers.len(), 1);
    }

    #[test]
    fn json_roundtrip_and_missing_fields() {
        let c = Campaign::default();
        let back: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(c, back);
        // une campagne d'une version antérieure (champs absents) reste lisible
        let old: Campaign = serde_json::from_str(r#"{"scenes":[{"name":"A"}]}"#).unwrap();
        assert_eq!(old.scenes[0].grid, Grid::default());
        assert_eq!(old.scenes[0].layers.len(), 1); // les scènes M1 reçoivent un calque par défaut
        let mut broken: Campaign = serde_json::from_str(r#"{"scenes":[]}"#).unwrap();
        broken.normalize();
        assert_eq!(broken.scenes.len(), 1);
    }
}
