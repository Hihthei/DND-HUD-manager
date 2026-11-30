//! Dessins à chaud et gabarits de sorts (sans dépendance à egui). Coordonnées en pixels de carte.
use crate::model::Grid;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShapeKind {
    Free,
    Circle,
    Cone,
    Line,
    Cube,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; 5] = [Self::Free, Self::Circle, Self::Cone, Self::Line, Self::Cube];
    pub fn label(self) -> &'static str {
        match self {
            Self::Free => "Main levée",
            Self::Circle => "Cercle",
            Self::Cone => "Cône",
            Self::Line => "Ligne",
            Self::Cube => "Cube",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub enum Shape {
    Free(Vec<[f32; 2]>),
    Circle { center: [f32; 2], radius: f32 },
    /// Cône 5e : largeur à l'extrémité = longueur.
    Cone { origin: [f32; 2], tip: [f32; 2] },
    Line { from: [f32; 2], to: [f32; 2], width: f32 },
    /// Carré aligné sur la grille, un coin sur l'origine.
    Cube { origin: [f32; 2], corner: [f32; 2] },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Drawing {
    pub shape: Shape,
    pub color: [u8; 3],
    /// Visible des joueurs par défaut (ce sont des « dessins de zone »), masquable.
    pub hidden: bool,
}

impl Default for Drawing {
    fn default() -> Self {
        Self { shape: Shape::Free(Vec::new()), color: [240, 90, 40], hidden: false }
    }
}

fn len(a: [f32; 2], b: [f32; 2]) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// Longueur arrondie à la case (au moins une) : les sorts se comptent en cases.
fn snap_len(d: f32, cell: f32) -> f32 {
    (d / cell).round().max(1.0) * cell
}

/// Point à distance `d` de `a` dans la direction de `b` (vers la droite si `b == a`).
fn toward(a: [f32; 2], b: [f32; 2], d: f32) -> [f32; 2] {
    let l = len(a, b);
    let (ux, uy) = if l > 0.0 { ((b[0] - a[0]) / l, (b[1] - a[1]) / l) } else { (1.0, 0.0) };
    [a[0] + ux * d, a[1] + uy * d]
}

impl Shape {
    pub fn start(kind: ShapeKind, p: [f32; 2], grid: &Grid) -> Self {
        let mut s = match kind {
            ShapeKind::Free => Self::Free(vec![p]),
            ShapeKind::Circle => Self::Circle { center: p, radius: 0.0 },
            ShapeKind::Cone => Self::Cone { origin: p, tip: p },
            ShapeKind::Line => Self::Line { from: p, to: p, width: grid.px_per_cell },
            ShapeKind::Cube => Self::Cube { origin: p, corner: p },
        };
        s.drag_to(p, grid);
        s
    }

    /// Met à jour la forme pendant le glisser ; tailles arrondies à la case sauf main levée.
    pub fn drag_to(&mut self, p: [f32; 2], grid: &Grid) {
        let cell = grid.px_per_cell;
        match self {
            Self::Free(pts) => {
                if pts.last().is_none_or(|&l| len(l, p) > 2.0) {
                    pts.push(p);
                }
            }
            Self::Circle { center, radius } => *radius = snap_len(len(*center, p), cell),
            Self::Cone { origin, tip } => *tip = toward(*origin, p, snap_len(len(*origin, p), cell)),
            Self::Line { from, to, .. } => *to = toward(*from, p, snap_len(len(*from, p), cell)),
            Self::Cube { origin, corner } => {
                let (dx, dy) = (p[0] - origin[0], p[1] - origin[1]);
                let side = snap_len(dx.abs().max(dy.abs()), cell);
                *corner = [origin[0] + side.copysign(dx), origin[1] + side.copysign(dy)];
            }
        }
    }

    /// Contour convexe (cône, ligne, cube) ou tracé ouvert (main levée). Vide pour le cercle.
    pub fn outline(&self) -> Vec<[f32; 2]> {
        match *self {
            Self::Free(ref pts) => pts.clone(),
            Self::Circle { .. } => Vec::new(),
            Self::Cone { origin, tip } => {
                let half = len(origin, tip) / 2.0;
                let (nx, ny) = perp(origin, tip);
                vec![origin, [tip[0] + nx * half, tip[1] + ny * half], [tip[0] - nx * half, tip[1] - ny * half]]
            }
            Self::Line { from, to, width } => {
                let (nx, ny) = perp(from, to);
                let (ox, oy) = (nx * width / 2.0, ny * width / 2.0);
                vec![[from[0] + ox, from[1] + oy], [to[0] + ox, to[1] + oy], [to[0] - ox, to[1] - oy], [from[0] - ox, from[1] - oy]]
            }
            Self::Cube { origin: a, corner: b } => vec![a, [b[0], a[1]], b, [a[0], b[1]]],
        }
    }

    /// Ex. « Cercle r 6 m ».
    pub fn label(&self, grid: &Grid, unit: &str) -> String {
        let m = |px: f32| distance(px / grid.px_per_cell * grid.meters_per_cell, unit);
        match *self {
            Self::Free(_) => "Main levée".into(),
            Self::Circle { radius, .. } => format!("Cercle r {}", m(radius)),
            Self::Cone { origin, tip } => format!("Cône {}", m(len(origin, tip))),
            Self::Line { from, to, .. } => format!("Ligne {}", m(len(from, to))),
            Self::Cube { origin, corner } => format!("Cube {}", m((corner[0] - origin[0]).abs())),
        }
    }
}

/// Normale unitaire au segment `a → b`.
fn perp(a: [f32; 2], b: [f32; 2]) -> (f32, f32) {
    let l = len(a, b).max(f32::EPSILON);
    (-(b[1] - a[1]) / l, (b[0] - a[0]) / l)
}

/// « 4,5 m », « 30 ft ».
pub fn distance(v: f32, unit: &str) -> String {
    let s = format!("{v:.1}");
    format!("{} {unit}", s.strip_suffix(".0").unwrap_or(&s).replace('.', ","))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Grid {
        Grid { px_per_cell: 50.0, meters_per_cell: 1.5, ..Default::default() }
    }

    #[test]
    fn templates_snap_to_whole_cells() {
        let g = grid();
        let mut c = Shape::start(ShapeKind::Circle, [0.0, 0.0], &g);
        assert_eq!(c, Shape::Circle { center: [0.0, 0.0], radius: 50.0 }); // au moins une case
        c.drag_to([0.0, 140.0], &g);
        assert_eq!(c.label(&g, "m"), "Cercle r 4,5 m");
        let mut cube = Shape::start(ShapeKind::Cube, [0.0, 0.0], &g);
        cube.drag_to([-90.0, 30.0], &g);
        assert_eq!(cube.outline()[2], [-100.0, 100.0]);
    }

    #[test]
    fn cone_is_as_wide_as_long() {
        let g = grid();
        let mut c = Shape::start(ShapeKind::Cone, [0.0, 0.0], &g);
        c.drag_to([310.0, 0.0], &g);
        let o = c.outline();
        assert_eq!(o[0], [0.0, 0.0]);
        assert_eq!((o[1][0], (o[1][1] - o[2][1]).abs()), (300.0, 300.0));
        assert_eq!(c.label(&g, "ft"), "Cône 9 ft");
    }

    #[test]
    fn json_format_is_hand_editable() {
        let d: Drawing = serde_json::from_str(r#"{"shape":{"Circle":{"center":[1,2],"radius":3}}}"#).unwrap();
        assert_eq!(d.shape, Shape::Circle { center: [1.0, 2.0], radius: 3.0 });
        assert!(!d.hidden);
    }

    #[test]
    fn line_has_its_width() {
        let g = grid();
        let mut l = Shape::start(ShapeKind::Line, [0.0, 0.0], &g);
        l.drag_to([0.0, 200.0], &g);
        let o = l.outline();
        assert_eq!(len(o[0], o[3]), 50.0);
        assert_eq!(len(o[0], o[1]), 200.0);
    }
}
