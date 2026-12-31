//! Mise à jour de Rustine elle-même.

use crate::github::{self, Installer};
use std::{env, fs, process::Command};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "mathisadv-cpu/rustine";

pub struct Ready {
    pub version: String,
    installer: Installer,
}

/// Seule une copie posée par l'installateur peut se remplacer.
fn supported() -> bool {
    env::current_exe().is_ok_and(|e| e.with_file_name("unins000.exe").exists())
}

/// Cherche une version plus récente, la télécharge et la vérifie.
pub fn fetch() -> Result<Option<Ready>, String> {
    if !supported() {
        return Ok(None);
    }
    let release = github::latest(REPO, ("Rustine-Setup", ".exe"))?;
    // Version déjà tentée sans succès : ne pas recommencer à chaque fermeture.
    let tried = fs::read_to_string(github::data_dir().join("tentative")).is_ok_and(|v| v == release.version);
    if tried || !github::newer(&release.version, CURRENT) {
        return Ok(None);
    }
    let installer = github::download(&release, |_| {})?;
    Ok(Some(Ready { version: release.version, installer }))
}

impl Ready {
    /// Lance l'installateur en silence ; Rustine doit quitter aussitôt.
    pub fn install(self, relaunch: bool) -> std::io::Result<()> {
        fs::write(github::data_dir().join("tentative"), &self.version)?;
        let mut cmd = Command::new(&self.installer.path);
        cmd.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]);
        if relaunch {
            cmd.arg("/RELAUNCH=1");
        }
        cmd.spawn()?;
        // Le fichier doit survivre à Rustine : le prochain démarrage l'effacera.
        std::mem::forget(self.installer);
        Ok(())
    }
}
