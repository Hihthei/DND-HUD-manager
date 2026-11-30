//! Éditeur de fiche (régie uniquement).
use crate::character::{ABILITIES, CONDITIONS, Character, Condition, Item, SKILLS, modifier, signed};
use eframe::egui;

pub fn sheet_ui(ui: &mut egui::Ui, c: &mut Character) {
    egui::Grid::new("sheet-id").num_columns(2).show(ui, |ui| {
        ui.label("Nom");
        ui.text_edit_singleline(&mut c.name);
        ui.end_row();
        ui.label("Description");
        ui.add(egui::TextEdit::singleline(&mut c.summary).hint_text("Guerrière humaine niv. 3 / Humanoïde, FP 1/4"));
        ui.end_row();
    });
    ui.checkbox(&mut c.player, "Personnage joueur (jets contre la mort)");
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::DragValue::new(&mut c.ac).range(0..=40).prefix("CA "));
        ui.add(egui::DragValue::new(&mut c.hp).range(0..=c.hp_max.max(0)).prefix("PV "));
        ui.add(egui::DragValue::new(&mut c.hp_max).range(1..=2000).prefix("/ "));
        ui.add(egui::DragValue::new(&mut c.temp_hp).range(0..=500).prefix("temp. "));
        ui.add(egui::DragValue::new(&mut c.speed).range(0.0..=100.0).speed(0.5).prefix("vitesse ").suffix(" m"));
        ui.add(egui::DragValue::new(&mut c.proficiency).range(0..=10).prefix("maîtrise +"));
    });
    ui.label(format!(
        "Initiative {} · Perception passive {}",
        signed(c.initiative_bonus()),
        c.passive_perception()
    ));

    ui.separator();
    egui::Grid::new("sheet-abilities").num_columns(4).striped(true).show(ui, |ui| {
        ui.label("");
        ui.label("Valeur");
        ui.label("Mod.");
        ui.label("Sauvegarde");
        ui.end_row();
        for a in 0..6 {
            ui.label(ABILITIES[a]);
            ui.add(egui::DragValue::new(&mut c.abilities[a]).range(1..=30));
            ui.label(signed(modifier(c.abilities[a])));
            let bonus = c.save_bonus(a);
            ui.checkbox(&mut c.saves[a], signed(bonus)).on_hover_text("Maîtrise de la sauvegarde");
            ui.end_row();
        }
    });

    egui::CollapsingHeader::new("Compétences").show(ui, |ui| {
        egui::Grid::new("sheet-skills").num_columns(2).striped(true).show(ui, |ui| {
            for (s, (name, a)) in SKILLS.iter().enumerate() {
                let bonus = c.skill_bonus(s);
                ui.checkbox(&mut c.skills[s], format!("{name} ({})", ABILITIES[*a])).on_hover_text("Maîtrise");
                ui.label(signed(bonus));
                ui.end_row();
            }
        });
    });

    egui::CollapsingHeader::new(format!("Inventaire ({})", c.inventory.len())).default_open(true).show(ui, |ui| {
        let mut remove = None;
        for (i, item) in c.inventory.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut item.qty).range(0..=9999).prefix("×"));
                ui.text_edit_singleline(&mut item.name);
                if ui.small_button("🗑").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            c.inventory.remove(i);
        }
        if ui.button("+ Objet").clicked() {
            c.inventory.push(Item::default());
        }
    });

    egui::CollapsingHeader::new("Champs libres").show(ui, |ui| {
        let mut remove = None;
        for (i, [k, v]) in c.fields.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(k).desired_width(100.0).hint_text("Intitulé"));
                ui.text_edit_singleline(v);
                if ui.small_button("🗑").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            c.fields.remove(i);
        }
        if ui.button("+ Champ").clicked() {
            c.fields.push([String::new(), String::new()]);
        }
    });

    egui::CollapsingHeader::new("États").default_open(true).show(ui, |ui| conditions_ui(ui, c));
    death_ui(ui, c);
    ui.label("Notes");
    ui.add(egui::TextEdit::multiline(&mut c.notes).desired_rows(4).desired_width(f32::INFINITY));
}

/// États avec durée optionnelle (en tours de la créature) et visibilité joueurs.
pub fn conditions_ui(ui: &mut egui::Ui, c: &mut Character) {
    let mut remove = None;
    for (i, cond) in c.conditions.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.checkbox(&mut cond.public, "").on_hover_text("Visible des joueurs");
            ui.add(egui::TextEdit::singleline(&mut cond.name).desired_width(110.0));
            let mut timed = cond.rounds.is_some();
            if ui.checkbox(&mut timed, "durée").changed() {
                cond.rounds = timed.then_some(1);
            }
            if let Some(r) = &mut cond.rounds {
                ui.add(egui::DragValue::new(r).range(1..=100).suffix(" tour(s)"));
            }
            if ui.small_button("🗑").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        c.conditions.remove(i);
    }
    egui::ComboBox::from_id_salt(("add-condition", c.id)).selected_text("+ État").show_ui(ui, |ui| {
        for name in CONDITIONS.iter().copied().chain(["Autre…"]) {
            if ui.selectable_label(false, name).clicked() {
                let name = if name == "Autre…" { String::new() } else { name.to_owned() };
                c.conditions.push(Condition { name, ..Default::default() });
            }
        }
    });
}

/// Mort (décision du MJ) et jets de sauvegarde contre la mort quand la créature est au sol.
pub fn death_ui(ui: &mut egui::Ui, c: &mut Character) {
    ui.horizontal(|ui| {
        ui.checkbox(&mut c.dead, "Mort");
        if c.hp <= 0 && !c.dead {
            ui.label("Jets contre la mort :");
            ui.add(egui::DragValue::new(&mut c.death_saves[0]).range(0..=3).prefix("✔ "));
            ui.add(egui::DragValue::new(&mut c.death_saves[1]).range(0..=3).prefix("✖ "));
        }
    });
}
