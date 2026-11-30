//! Fiches de créatures (structure D&D 5e 2024 fixe + champs libres), sans dépendance à egui.
use serde::{Deserialize, Serialize};

pub const ABILITIES: [&str; 6] = ["FOR", "DEX", "CON", "INT", "SAG", "CHA"];
const DEX: usize = 1;

/// Compétences 5e et caractéristique associée.
pub const SKILLS: [(&str, usize); 18] = [
    ("Acrobaties", 1),
    ("Arcanes", 3),
    ("Athlétisme", 0),
    ("Discrétion", 1),
    ("Dressage", 4),
    ("Escamotage", 1),
    ("Histoire", 3),
    ("Intimidation", 5),
    ("Intuition", 4),
    ("Investigation", 3),
    ("Médecine", 4),
    ("Nature", 3),
    ("Perception", 4),
    ("Persuasion", 5),
    ("Religion", 3),
    ("Représentation", 5),
    ("Survie", 4),
    ("Tromperie", 5),
];
const PERCEPTION: usize = 12;

/// États 5e (2024) + concentration, proposés dans la régie ; tout autre texte est accepté.
pub const CONDITIONS: [&str; 16] = [
    "À terre",
    "Agrippé",
    "Assourdi",
    "Aveuglé",
    "Charmé",
    "Concentration",
    "Effrayé",
    "Empoisonné",
    "Entravé",
    "Épuisement",
    "Étourdi",
    "Inconscient",
    "Invisible",
    "Neutralisé",
    "Paralysé",
    "Pétrifié",
];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Character {
    /// Identifiant stable (référencé par les jetons et l'initiative).
    pub id: u32,
    pub name: String,
    /// Personnage joueur (jets contre la mort) ou monstre / PNJ.
    pub player: bool,
    /// Ex. « Guerrière humaine niv. 3 » ou « Humanoïde, FP 1/4 ».
    pub summary: String,
    pub ac: i32,
    pub hp: i32,
    pub hp_max: i32,
    pub temp_hp: i32,
    /// En mètres.
    pub speed: f32,
    pub proficiency: i32,
    pub abilities: [i32; 6],
    pub saves: [bool; 6],
    pub skills: [bool; 18],
    pub inventory: Vec<Item>,
    /// Champs libres : [intitulé, valeur].
    pub fields: Vec<[String; 2]>,
    pub notes: String,
    pub conditions: Vec<Condition>,
    /// [réussites, échecs], de 0 à 3.
    pub death_saves: [u8; 2],
    /// Mort : uniquement décidé par le MJ.
    pub dead: bool,
}

impl Default for Character {
    fn default() -> Self {
        Self {
            id: 0,
            name: "Créature".into(),
            player: false,
            summary: String::new(),
            ac: 10,
            hp: 10,
            hp_max: 10,
            temp_hp: 0,
            speed: 9.0,
            proficiency: 2,
            abilities: [10; 6],
            saves: [false; 6],
            skills: [false; 18],
            inventory: Vec::new(),
            fields: Vec::new(),
            notes: String::new(),
            conditions: Vec::new(),
            death_saves: [0, 0],
            dead: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Item {
    pub name: String,
    pub qty: u32,
}

impl Default for Item {
    fn default() -> Self {
        Self { name: "Objet".into(), qty: 1 }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Condition {
    pub name: String,
    /// Tours restants ; décompté au début de chaque tour de la créature, retiré à 0.
    pub rounds: Option<u32>,
    /// Affiché sur l'écran joueurs.
    pub public: bool,
}

impl Default for Condition {
    fn default() -> Self {
        Self { name: String::new(), rounds: None, public: true }
    }
}

/// Pastille d'état montrée aux joueurs à la place des PV.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Health {
    Healthy,
    Wounded,
    Critical,
    Down,
    Dead,
}

impl Health {
    pub fn label(self) -> &'static str {
        match self {
            Self::Healthy => "Bonne santé",
            Self::Wounded => "Blessé",
            Self::Critical => "Grièvement blessé",
            Self::Down => "Au sol",
            Self::Dead => "Mort",
        }
    }
}

/// Seuils des pastilles, en fraction des PV max.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Thresholds {
    /// À partir de ce seuil (inclus) : bonne santé.
    pub healthy: f32,
    /// À partir de ce seuil (inclus) : blessé ; en dessous : grièvement blessé.
    pub wounded: f32,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self { healthy: 0.75, wounded: 0.25 }
    }
}

pub fn modifier(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

/// « +2 », « −1 ».
pub fn signed(v: i32) -> String {
    if v < 0 { format!("−{}", -v) } else { format!("+{v}") }
}

impl Character {
    pub fn new(id: u32, name: &str, player: bool) -> Self {
        Self { id, name: name.into(), player, ..Default::default() }
    }

    pub fn initiative_bonus(&self) -> i32 {
        modifier(self.abilities[DEX])
    }

    pub fn save_bonus(&self, a: usize) -> i32 {
        modifier(self.abilities[a]) + if self.saves[a] { self.proficiency } else { 0 }
    }

    pub fn skill_bonus(&self, s: usize) -> i32 {
        modifier(self.abilities[SKILLS[s].1]) + if self.skills[s] { self.proficiency } else { 0 }
    }

    pub fn passive_perception(&self) -> i32 {
        10 + self.skill_bonus(PERCEPTION)
    }

    pub fn health(&self, th: &Thresholds) -> Health {
        if self.dead {
            return Health::Dead;
        }
        if self.hp <= 0 {
            return Health::Down;
        }
        let ratio = self.hp as f32 / self.hp_max.max(1) as f32;
        if ratio >= th.healthy {
            Health::Healthy
        } else if ratio >= th.wounded {
            Health::Wounded
        } else {
            Health::Critical
        }
    }

    /// Saisie rapide des PV : « -7 » dégâts (PV temporaires d'abord), « +3 » soins, « 12 » valeur exacte.
    pub fn apply_hp(&mut self, input: &str) -> Result<(), String> {
        let s = input.trim().replace('−', "-");
        let num = |t: &str| t.trim().parse::<i32>().map_err(|_| format!("« {input} » : attendu -7, +3 ou 12"));
        let was_down = self.hp <= 0;
        if let Some(t) = s.strip_prefix('-') {
            let mut dmg = num(t)?.max(0);
            let absorbed = dmg.min(self.temp_hp);
            self.temp_hp -= absorbed;
            dmg -= absorbed;
            self.hp = (self.hp - dmg).max(0);
            // règle 5e : un personnage au sol qui subit des dégâts rate un jet contre la mort
            if was_down && dmg > 0 && self.player {
                self.death_saves[1] = (self.death_saves[1] + 1).min(3);
            }
        } else if let Some(t) = s.strip_prefix('+') {
            self.hp = (self.hp + num(t)?.max(0)).min(self.hp_max);
        } else {
            self.hp = num(&s)?.clamp(0, self.hp_max);
        }
        if self.hp > 0 {
            self.death_saves = [0, 0];
        }
        Ok(())
    }

    /// Début du tour de la créature : les durées diminuent, les effets expirés disparaissent.
    pub fn start_turn(&mut self) {
        for c in &mut self.conditions {
            c.rounds = c.rounds.map(|r| r.saturating_sub(1));
        }
        self.conditions.retain(|c| c.rounds != Some(0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const WIS: usize = 4;

    fn hp(hp: i32, max: i32) -> Character {
        Character { hp, hp_max: max, ..Default::default() }
    }

    #[test]
    fn health_thresholds_follow_the_rules() {
        let th = Thresholds::default();
        assert_eq!(hp(40, 40).health(&th), Health::Healthy);
        assert_eq!(hp(30, 40).health(&th), Health::Healthy); // 75 % pile = vert
        assert_eq!(hp(29, 40).health(&th), Health::Wounded);
        assert_eq!(hp(10, 40).health(&th), Health::Wounded); // 25 % pile = orange
        assert_eq!(hp(9, 40).health(&th), Health::Critical);
        assert_eq!(hp(0, 40).health(&th), Health::Down);
        assert_eq!(Character { dead: true, ..hp(40, 40) }.health(&th), Health::Dead);
    }

    #[test]
    fn hp_input() {
        let mut c = Character { temp_hp: 5, player: true, ..hp(20, 30) };
        c.apply_hp("-7").unwrap();
        assert_eq!((c.hp, c.temp_hp), (18, 0)); // 5 absorbés par les PV temporaires
        c.apply_hp("+50").unwrap();
        assert_eq!(c.hp, 30);
        c.apply_hp("− 40").unwrap();
        assert_eq!(c.hp, 0);
        c.apply_hp("-3").unwrap();
        assert_eq!(c.death_saves, [0, 1]); // dégâts au sol = un échec
        c.apply_hp("12").unwrap();
        assert_eq!((c.hp, c.death_saves), (12, [0, 0]));
        assert!(c.apply_hp("beaucoup").is_err());
        assert_eq!(c.hp, 12);
    }

    #[test]
    fn modifiers_and_bonuses() {
        assert_eq!((modifier(10), modifier(9), modifier(15), modifier(1)), (0, -1, 2, -5));
        let mut c = Character::default();
        c.abilities[WIS] = 14;
        c.skills[PERCEPTION] = true;
        assert_eq!(c.passive_perception(), 14);
        assert_eq!(signed(-1), "−1");
    }

    #[test]
    fn conditions_expire() {
        let cond = |name: &str, rounds| Condition { name: name.into(), rounds, public: true };
        let mut c = Character { conditions: vec![cond("À terre", None), cond("Effrayé", Some(2))], ..Default::default() };
        c.start_turn();
        assert_eq!(c.conditions[1].rounds, Some(1));
        c.start_turn();
        assert_eq!(c.conditions.len(), 1);
        assert_eq!(c.conditions[0].name, "À terre");
    }
}
