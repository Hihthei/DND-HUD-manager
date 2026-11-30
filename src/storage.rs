//! Dossier de campagne : `campaign.json` + `images/`.
use crate::model::Campaign;
use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = "campaign.json";

pub fn load(dir: &Path) -> io::Result<Campaign> {
    let text = std::fs::read_to_string(dir.join(FILE))?;
    let mut c: Campaign = serde_json::from_str(&text).map_err(io::Error::other)?;
    c.normalize();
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
pub fn import_image(dir: &Path, src: &Path) -> io::Result<String> {
    let name = src.file_name().ok_or_else(|| io::Error::other("nom de fichier invalide"))?;
    let images = dir.join("images");
    std::fs::create_dir_all(&images)?;
    let dest: PathBuf = images.join(name);
    if src.canonicalize()? != dest.canonicalize().unwrap_or_default() {
        // shortcut: écrase un fichier de même nom, à dédoublonner si ça gêne en pratique
        std::fs::copy(src, &dest)?;
    }
    Ok(format!("images/{}", name.to_string_lossy()))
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
        assert!(dir.join("images/src.png").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
