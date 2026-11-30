// Pas de console noire derrière la fenêtre sous Windows (version publiée).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod character;
mod combat;
mod drawing;
mod fog;
mod model;
mod render;
mod sheet;
mod storage;

use std::path::PathBuf;

fn main() -> eframe::Result {
    // usage : dnd-hud-manager [DOSSIER_DE_CAMPAGNE]
    let (dir, campaign, status) = match std::env::args_os().nth(1).map(PathBuf::from) {
        None => (None, model::Campaign::default(), "Nouvelle campagne (non enregistrée).".into()),
        Some(d) if !d.join("campaign.json").exists() => {
            let c = model::Campaign::default();
            let status = match storage::save(&d, &c) {
                Ok(()) => format!("Nouvelle campagne créée dans {}", d.display()),
                Err(e) => format!("⚠ {e}"),
            };
            (Some(d), c, status)
        }
        Some(d) => match storage::load(&d) {
            Ok(c) => (Some(d), c, "Campagne ouverte.".into()),
            // pas de dossier associé : la sauvegarde auto n'écrasera pas un fichier illisible
            Err(e) => (None, model::Campaign::default(), format!("⚠ Lecture de {} impossible : {e}", d.display())),
        },
    };
    eframe::run_native(
        "DND-HUD-manager — Régie",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]),
            ..Default::default()
        },
        Box::new(|_| Ok(Box::new(app::App::new(dir, campaign, status)))),
    )
}
