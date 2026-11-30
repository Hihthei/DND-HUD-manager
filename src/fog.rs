//! Zones de salle et brouillard de guerre manuel (sans dépendance à egui).
use serde::{Deserialize, Serialize};

/// Zone de salle : polygone en pixels de carte. Sert au brouillard (v1), aux notes (M5) et à la perception (v3).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Zone {
    pub name: String,
    pub points: Vec<[f32; 2]>,
    pub revealed: bool,
    /// Aide-mémoire MJ (trouvailles possibles…), jamais montré aux joueurs.
    pub notes: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Fog {
    pub enabled: bool,
    /// Zones dévoilées au pinceau : cercles `[x, y, rayon]` en pixels de carte.
    pub brush: Vec<[f32; 3]>,
}

/// Point dans un polygone (lancer de rayon).
pub fn contains(poly: &[[f32; 2]], p: [f32; 2]) -> bool {
    let mut inside = false;
    let mut j = poly.len().wrapping_sub(1);
    for (i, a) in poly.iter().enumerate() {
        let b = poly[j];
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Zone sous le point `p` (la dernière dessinée en priorité).
pub fn zone_at(zones: &[Zone], p: [f32; 2]) -> Option<usize> {
    zones.iter().rposition(|z| contains(&z.points, p))
}

/// Opacité du brouillard (255 = caché, 0 = dévoilé) sur une grille `w`×`h`
/// dont chaque pixel couvre `k`×`k` pixels de carte. Coût proportionnel à la surface dévoilée.
pub fn mask(zones: &[Zone], brush: &[[f32; 3]], w: usize, h: usize, k: f32) -> Vec<u8> {
    let mut a = vec![255u8; w * h];
    let mut clear = |min: [f32; 2], max: [f32; 2], inside: &dyn Fn([f32; 2]) -> bool| {
        let i0 = ((min[0] / k).floor().max(0.0) as usize).min(w);
        let i1 = ((max[0] / k).ceil().max(0.0) as usize).min(w);
        let j0 = ((min[1] / k).floor().max(0.0) as usize).min(h);
        let j1 = ((max[1] / k).ceil().max(0.0) as usize).min(h);
        for j in j0..j1 {
            for i in i0..i1 {
                if inside([(i as f32 + 0.5) * k, (j as f32 + 0.5) * k]) {
                    a[j * w + i] = 0;
                }
            }
        }
    };
    for z in zones.iter().filter(|z| z.revealed && z.points.len() >= 3) {
        let min = z.points.iter().fold([f32::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
        let max = z.points.iter().fold([f32::MIN; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
        clear(min, max, &|p| contains(&z.points, p));
    }
    for &[x, y, r] in brush {
        clear([x - r, y - r], [x + r, y + r], &|p| (p[0] - x).hypot(p[1] - y) <= r);
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: [[f32; 2]; 4] = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];

    #[test]
    fn point_in_polygon() {
        assert!(contains(&SQUARE, [5.0, 5.0]));
        assert!(!contains(&SQUARE, [15.0, 5.0]));
        assert!(!contains(&[], [0.0, 0.0]));
        let zones = [Zone { points: SQUARE.to_vec(), ..Default::default() }];
        assert_eq!(zone_at(&zones, [1.0, 1.0]), Some(0));
        assert_eq!(zone_at(&zones, [-1.0, 1.0]), None);
    }

    #[test]
    fn mask_reveals_only_revealed_zones_and_brush() {
        let z = |revealed| Zone { points: SQUARE.to_vec(), revealed, ..Default::default() };
        // carte 20×20, 1 pixel de masque = 1 pixel de carte
        assert!(mask(&[z(false)], &[], 20, 20, 1.0).iter().all(|&v| v == 255));
        let m = mask(&[z(true)], &[], 20, 20, 1.0);
        assert_eq!(m[5 * 20 + 5], 0);
        assert_eq!(m[15 * 20 + 15], 255);
        let m = mask(&[], &[[15.0, 15.0, 3.0]], 20, 20, 1.0);
        assert_eq!(m[15 * 20 + 15], 0);
        assert_eq!(m[5 * 20 + 5], 255);
        // un pinceau hors carte ne panique pas
        mask(&[], &[[-50.0, 500.0, 3.0]], 20, 20, 1.0);
    }
}
