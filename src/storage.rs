//! Dossier de campagne : `campaign.json` + `images/`.
use crate::model::Campaign;
use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = "campaign.json";

pub fn load(dir: &Path) -> io::Result<Campaign> {
    let text = std::fs::read_to_string(dir.join(FILE))?;
    let mut c: Campaign = serde_json::from_str(&text).map_err(io::Error::other)?;
    c.normalize();
    // shortcut: taille du fichier, pas de la texture (différente seulement au-delà de la taille max GPU, ~16k px)
    c.migrate_layer_images(|s| {
        let size = s.image.as_ref().and_then(|rel| image::image_dimensions(dir.join(rel)).ok());
        size.map_or(crate::render::BLANK.into(), |(w, h)| [w as f32, h as f32])
    });
    Ok(c)
}

/// Écriture atomique : un crash pendant la sauvegarde ne tronque jamais `campaign.json`.
pub fn save(dir: &Path, c: &Campaign) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, serde_json::to_string_pretty(c).map_err(io::Error::other)?)?;
    std::fs::rename(tmp, dir.join(FILE))
}

/// Copie une image dans `images/` et renvoie son chemin relatif au dossier de campagne.
/// Une autre image du même nom n'est jamais écrasée : la nouvelle reçoit un suffixe (« carte-2.png »).
pub fn import_image(dir: &Path, src: &Path) -> io::Result<String> {
    let name = Path::new(src.file_name().ok_or_else(|| io::Error::other("nom de fichier invalide"))?);
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    let ext = name.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let images = dir.join("images");
    std::fs::create_dir_all(&images)?;
    let bytes = std::fs::read(src)?;
    for n in 1.. {
        let file = if n == 1 { format!("{stem}{ext}") } else { format!("{stem}-{n}{ext}") };
        let dest: PathBuf = images.join(&file);
        match std::fs::read(&dest) {
            Ok(existing) if existing == bytes => return Ok(format!("images/{file}")), // déjà importée
            Ok(_) => continue,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                std::fs::write(&dest, &bytes)?;
                return Ok(format!("images/{file}"));
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_load_and_import() {
        let dir = std::env::temp_dir().join(format!("dndhud-test-{}", std::process::id()));
        let mut c = Campaign::default();
        c.name = "Test".into();
        save(&dir, &c).unwrap();
        save(&dir, &c).unwrap(); // réécriture par-dessus
        assert_eq!(load(&dir).unwrap(), c);

        let src = dir.join("src.png");
        std::fs::write(&src, b"x").unwrap();
        assert_eq!(import_image(&dir, &src).unwrap(), "images/src.png");
        assert_eq!(import_image(&dir, &src).unwrap(), "images/src.png"); // réimport identique
        std::fs::write(&src, b"autre").unwrap();
        assert_eq!(import_image(&dir, &src).unwrap(), "images/src-2.png"); // même nom, autre image
        assert_eq!(std::fs::read(dir.join("images/src.png")).unwrap(), b"x"); // l'ancienne est intacte
        // une image déjà dans images/ se réutilise telle quelle
        assert_eq!(import_image(&dir, &dir.join("images/src.png")).unwrap(), "images/src.png");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
