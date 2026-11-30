//! Données de campagne : sérialisables, sans dépendance à egui.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Campaign {
    pub name: String,
    pub scenes: Vec<Scene>,
}

impl Default for Campaign {
    fn default() -> Self {
        Self { name: "Nouvelle campagne".into(), scenes: vec![Scene::new("Scène 1", SceneKind::Map)] }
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
    pub kind: SceneKind,
    /// Chemin relatif au dossier de campagne (ex. "images/taverne.png").
    pub image: Option<String>,
    pub grid: Grid,
    pub tokens: Vec<Token>,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new("Scène", SceneKind::Map)
    }
}

impl Scene {
    pub fn new(name: &str, kind: SceneKind) -> Self {
        Self { name: name.into(), kind, image: None, grid: Grid::default(), tokens: Vec::new() }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Grid {
    pub show: bool,
    pub px_per_cell: f32,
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
}

impl Default for Token {
    fn default() -> Self {
        Self { name: "Jeton".into(), pos: [0.0, 0.0], color: [200, 60, 60], size: 1.0, hidden: false }
    }
}

impl Token {
    /// Règle « Studio OBS » : ce qui est ajouté en session naît masqué.
    pub fn new(name: &str, pos: [f32; 2], in_session: bool) -> Self {
        Self { name: name.into(), pos, hidden: in_session, ..Default::default() }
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
    }

    #[test]
    fn session_tokens_are_born_hidden() {
        assert!(Token::new("Gobelin", [0.0, 0.0], true).hidden);
        assert!(!Token::new("Gobelin", [0.0, 0.0], false).hidden);
    }

    #[test]
    fn json_roundtrip_and_missing_fields() {
        let c = Campaign::default();
        let back: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(c, back);
        // une campagne d'une version antérieure (champs absents) reste lisible
        let old: Campaign = serde_json::from_str(r#"{"scenes":[{"name":"A"}]}"#).unwrap();
        assert_eq!(old.scenes[0].grid, Grid::default());
    }
}
