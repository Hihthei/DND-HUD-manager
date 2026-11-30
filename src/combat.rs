//! Initiative saisie à la main, tours et rounds (sans dépendance à egui).
use crate::character::Character;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Combat {
    pub round: u32,
    /// Index dans `entries` de la créature dont c'est le tour.
    pub turn: usize,
    /// Ordre de passage (initiative décroissante après `sort`).
    pub entries: Vec<Entry>,
}

impl Default for Combat {
    fn default() -> Self {
        Self { round: 1, turn: 0, entries: Vec::new() }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Entry {
    /// `Character::id`.
    pub character: u32,
    pub initiative: i32,
}

impl Combat {
    pub fn add(&mut self, character: u32) {
        if !self.entries.iter().any(|e| e.character == character) {
            self.entries.push(Entry { character, initiative: 0 });
        }
    }

    pub fn remove(&mut self, i: usize) {
        self.entries.remove(i);
        if i < self.turn {
            self.turn -= 1;
        }
        if self.turn >= self.entries.len() {
            self.turn = 0;
        }
    }

    /// Trie par initiative décroissante (ordre de saisie conservé en cas d'égalité) sans changer de tour.
    pub fn sort(&mut self) {
        let current = self.entries.get(self.turn).map(|e| e.character);
        self.entries.sort_by_key(|e| std::cmp::Reverse(e.initiative));
        self.turn = current.and_then(|c| self.entries.iter().position(|e| e.character == c)).unwrap_or(0);
    }

    /// Passe au tour suivant (nouveau round en fin de liste) et décompte les effets de la créature qui commence.
    pub fn next_turn(&mut self, chars: &mut [Character]) {
        if self.entries.is_empty() {
            return;
        }
        self.turn += 1;
        if self.turn >= self.entries.len() {
            self.turn = 0;
            self.round += 1;
        }
        let id = self.entries[self.turn].character;
        if let Some(c) = chars.iter_mut().find(|c| c.id == id) {
            c.start_turn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::Condition;

    fn combat(inits: &[i32]) -> Combat {
        let entries = inits.iter().enumerate().map(|(i, &initiative)| Entry { character: i as u32, initiative }).collect();
        Combat { entries, ..Default::default() }
    }

    #[test]
    fn sort_keeps_current_turn() {
        let mut c = combat(&[5, 18, 12]);
        c.turn = 2; // créature 2
        c.sort();
        assert_eq!(c.entries.iter().map(|e| e.character).collect::<Vec<_>>(), [1, 2, 0]);
        assert_eq!(c.turn, 1);
    }

    #[test]
    fn turns_rounds_and_durations() {
        let mut c = combat(&[18, 12]);
        let mut chars = vec![Character::new(0, "A", true), Character::new(1, "B", false)];
        chars[1].conditions.push(Condition { name: "Effrayé".into(), rounds: Some(1), public: true });
        c.add(1); // déjà présent : ignoré
        assert_eq!(c.entries.len(), 2);
        c.next_turn(&mut chars);
        assert_eq!((c.round, c.turn), (1, 1));
        assert!(chars[1].conditions.is_empty()); // expiré au début de son tour
        c.next_turn(&mut chars);
        assert_eq!((c.round, c.turn), (2, 0));
    }

    #[test]
    fn remove_adjusts_turn() {
        let mut c = combat(&[3, 2, 1]);
        c.turn = 2;
        c.remove(0);
        assert_eq!(c.turn, 1);
        c.remove(1);
        assert_eq!(c.turn, 0);
        c.remove(0);
        c.next_turn(&mut []); // liste vide : rien ne panique
    }
}
