//! Branchements dans Windows : touches, protocoles, dossiers et types de fichiers.
//!
//! Tout est écrit pour l'utilisateur courant, sans droits d'administrateur, et se retire.
//! Windows réserve à l'utilisateur le choix des applications par défaut : quand il en reste
//! un à faire, `Hook::pending` le signale et `Hook::finish` ouvre la bonne page.

use crate::system;
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Result};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hook {
    Calculator,
    Snip,
    Text,
    Folders,
    TaskManager,
    Media,
    Browser,
}

const CLASSES: &str = r"Software\Classes";
/// Formats que l'installateur de Rustalgia déclare à Windows.
const MEDIA_FORMATS: &str = r"Software\Rustalgia\Capabilities\FileAssociations";
const MEDIA: &str = "Rustalgia.Media";
/// Ce que valaient les formats avant Rustine, pour les rendre.
const BACKUP: &str = r"Software\Rustine\Formats";
/// Touche « Calculatrice » des claviers.
const CALC_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\AppKey\18";
const WIN_E: &str = r"Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}";
const RECYCLE_BIN: &str = r"Software\Classes\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\open";
const THIS_PC: &str = r"Software\Classes\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\open";
const FOLDER_OPEN: &str = r"Software\Classes\Folder\shell\open";
const FOLDER_EXPLORE: &str = r"Software\Classes\Folder\shell\explore";
const DIRECTORY: &str = r"Software\Classes\Directory\shell";
const TASKMGR: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe";
const BROWSER: &str = r"Software\Clients\StartMenuInternet\Rustique";
const BROWSER_CLASS: &str = r"Software\Classes\RustiqueURL";

fn read(root: &Key, path: &str, name: &str) -> String {
    root.open(path).and_then(|k| k.get_string(name)).unwrap_or_default()
}

fn set(root: &Key, path: &str, name: &str, value: &str) -> Result<()> {
    root.create(path)?.set_string(name, value)
}

/// Commande d'un verbe de dossier. La valeur vide masque le gestionnaire que Windows y met.
fn verb(root: &Key, path: &str, command: &str) -> Result<()> {
    let path = format!(r"{path}\command");
    set(root, &path, "", command)?;
    set(root, &path, "DelegateExecute", "")
}

fn protocol(root: &Key, scheme: &str, exe: &str) -> Result<()> {
    let path = format!(r"{CLASSES}\{scheme}");
    set(root, &path, "", &format!("URL:{scheme}"))?;
    set(root, &path, "URL Protocol", "")?;
    set(root, &format!(r"{path}\shell\open\command"), "", &format!("\"{exe}\""))
}

fn protocol_is(root: &Key, scheme: &str, exe: &str) -> bool {
    read(root, &format!(r"{CLASSES}\{scheme}\shell\open\command"), "") == format!("\"{exe}\"")
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn media_formats(root: &Key) -> Vec<String> {
    let names = |k: Key| k.values().map(|v| v.map(|(name, _)| name).collect()).unwrap_or_default();
    root.open(MEDIA_FORMATS).map(names).unwrap_or_default()
}

/// Type que ce format ouvre quand l'utilisateur n'a rien choisi, ou que l'app choisie n'existe plus.
fn fallback(root: &Key, ext: &str) -> String {
    read(root, &format!(r"{CLASSES}\{ext}"), "")
}

impl Hook {
    pub fn apply(self, exe: &str) -> Result<()> {
        self.apply_in(CURRENT_USER, exe)
    }

    /// Vrai si tout ce que Rustine peut brancher seul est branché.
    pub fn applied(self, exe: &str) -> bool {
        self.applied_in(CURRENT_USER, exe)
    }

    pub fn remove(self) {
        self.remove_in(CURRENT_USER)
    }

    fn apply_in(self, root: &Key, exe: &str) -> Result<()> {
        let open = format!("\"{exe}\" \"%1\"");
        match self {
            Hook::Calculator => {
                set(root, CALC_KEY, "ShellExecute", exe)?;
                protocol(root, "ms-calculator", exe)
            }
            Hook::Snip => protocol(root, "ms-screenclip", exe),
            Hook::Text => {
                set(root, r"Software\Classes\.txt", "", "RustNote.Document")?;
                // « Nouveau > Document texte » disparaît sinon avec le Bloc-notes.
                set(root, r"Software\Classes\.txt\ShellNew", "NullFile", "")
            }
            Hook::Folders => {
                verb(root, FOLDER_OPEN, &open)?;
                verb(root, FOLDER_EXPLORE, &open)?;
                verb(root, &format!(r"{WIN_E}\shell\opennewwindow"), &format!("\"{exe}\""))?;
                verb(root, RECYCLE_BIN, &format!("\"{exe}\" \"shell:RecycleBinFolder\""))?;
                verb(root, THIS_PC, &format!("\"{exe}\" \"shell:MyComputerFolder\""))
            }
            Hook::Browser => {
                let icon = format!("{exe},0");
                set(root, BROWSER_CLASS, "", "Page web")?;
                set(root, BROWSER_CLASS, "URL Protocol", "")?;
                set(root, &format!(r"{BROWSER_CLASS}\DefaultIcon"), "", &icon)?;
                set(root, &format!(r"{BROWSER_CLASS}\shell\open\command"), "", &open)?;
                set(root, BROWSER, "", "Rustique")?;
                set(root, &format!(r"{BROWSER}\DefaultIcon"), "", &icon)?;
                set(root, &format!(r"{BROWSER}\shell\open\command"), "", &format!("\"{exe}\""))?;
                let caps = format!(r"{BROWSER}\Capabilities");
                set(root, &caps, "ApplicationName", "Rustique")?;
                set(root, &caps, "ApplicationDescription", "Navigateur web léger écrit en Rust")?;
                set(root, &caps, "ApplicationIcon", &icon)?;
                set(root, &format!(r"{caps}\StartMenu"), "StartMenuInternet", "Rustique")?;
                for scheme in ["http", "https"] {
                    set(root, &format!(r"{caps}\URLAssociations"), scheme, "RustiqueURL")?;
                }
                for ext in [".htm", ".html"] {
                    set(root, &format!(r"{caps}\FileAssociations"), ext, "RustiqueURL")?;
                }
                set(root, r"Software\RegisteredApplications", "Rustique", &caps)
            }
            // Windows revient à ce choix dès que l'app Photos n'est plus là.
            Hook::Media => {
                for ext in media_formats(root) {
                    let before = fallback(root, &ext);
                    if before == MEDIA || !system::opened_by_windows(&ext) {
                        continue;
                    }
                    set(root, BACKUP, &ext, &before)?;
                    set(root, &format!(r"{CLASSES}\{ext}"), "", MEDIA)?;
                }
                Ok(())
            }
            // Argus gère lui-même son branchement.
            Hook::TaskManager => Ok(()),
        }
    }

    fn applied_in(self, root: &Key, exe: &str) -> bool {
        match self {
            Hook::Calculator => same(&read(root, CALC_KEY, "ShellExecute"), exe) && protocol_is(root, "ms-calculator", exe),
            Hook::Snip => protocol_is(root, "ms-screenclip", exe),
            Hook::Text => read(root, r"Software\Classes\.txt", "") == "RustNote.Document",
            Hook::Folders => [FOLDER_OPEN, FOLDER_EXPLORE]
                .iter()
                .all(|v| same(&read(root, &format!(r"{v}\command"), ""), &format!("\"{exe}\" \"%1\""))),
            Hook::Browser => read(root, r"Software\RegisteredApplications", "Rustique").contains("Rustique"),
            Hook::Media => media_formats(root).iter().all(|e| fallback(root, e) == MEDIA || !system::opened_by_windows(e)),
            Hook::TaskManager => true,
        }
    }

    fn remove_in(self, root: &Key) {
        let command = |path: &str| read(root, &format!(r"{path}\command"), "").to_lowercase();
        let drop_tree = |path: &str| _ = root.remove_tree(path);
        let drop_value = |path: &str, name: &str| {
            _ = root.options().read().write().open(path).and_then(|k| k.remove_value(name));
        };
        match self {
            Hook::Calculator => {
                drop_value(CALC_KEY, "ShellExecute");
                drop_tree(r"Software\Classes\ms-calculator");
            }
            Hook::Snip => drop_tree(r"Software\Classes\ms-screenclip"),
            Hook::Text => {
                if read(root, r"Software\Classes\.txt", "") == "RustNote.Document" {
                    drop_value(r"Software\Classes\.txt", "");
                    drop_tree(r"Software\Classes\.txt\ShellNew");
                }
            }
            Hook::Folders => {
                // On ne retire que ce qui mène à rustyfiles : un autre gestionnaire garde sa place.
                for path in [FOLDER_OPEN, FOLDER_EXPLORE, RECYCLE_BIN, THIS_PC] {
                    if command(path).contains("rustyfiles") {
                        drop_tree(path);
                    }
                }
                if command(&format!(r"{WIN_E}\shell\opennewwindow")).contains("rustyfiles") {
                    drop_tree(WIN_E);
                }
                // rustyfiles ajoute ce verbe de lui-même quand il est le gestionnaire par défaut.
                if command(&format!(r"{DIRECTORY}\open")).contains("rustyfiles") {
                    drop_tree(&format!(r"{DIRECTORY}\open"));
                    if same(&read(root, DIRECTORY, ""), "open") {
                        drop_value(DIRECTORY, "");
                    }
                }
            }
            Hook::Media => {
                for ext in media_formats(root) {
                    if fallback(root, &ext) != MEDIA {
                        continue;
                    }
                    let (path, before) = (format!(r"{CLASSES}\{ext}"), read(root, BACKUP, &ext));
                    if before.is_empty() {
                        drop_value(&path, "");
                    } else {
                        _ = set(root, &path, "", &before);
                    }
                }
                drop_tree(BACKUP);
            }
            Hook::Browser | Hook::TaskManager => {}
        }
    }

    /// Le dernier geste que Windows réserve à l'utilisateur, s'il reste à faire.
    pub fn pending(self) -> Option<&'static str> {
        let default = |what: &str, id: &str| same(&system::default_app(what), id);
        let left = || media_formats(CURRENT_USER).into_iter().filter(|e| !default(e, MEDIA) && system::opened_by_windows(e));
        match self {
            Hook::Text if !default(".txt", "RustNote.Document") => Some("Le Bloc-notes ouvre encore les fichiers texte"),
            // Plus aucune app Windows par défaut, mais Paint ou Clipchamp savent aussi ouvrir ces formats.
            Hook::Media if left().next().is_some() && left().all(|e| same(&system::default_app(&e), "Unknown")) => {
                Some("À la première ouverture, choisissez Rustalgia puis « Toujours »")
            }
            Hook::Media if left().next().is_some() => Some("Windows ouvre encore certaines photos ou vidéos"),
            Hook::Browser if !default("https", "RustiqueURL") => {
                Some("Un clic : « Définir par défaut », en haut de la page")
            },
            Hook::TaskManager if !read(LOCAL_MACHINE, TASKMGR, "Debugger").to_lowercase().contains("argus") => {
                Some("Dans Argus : Paramètres, puis « Remplacer le Gestionnaire des tâches »")
            }
            _ => None,
        }
    }

    /// Ouvre l'endroit où faire ce dernier geste.
    pub fn finish(self, exe: &str) {
        match self {
            Hook::Text => system::open("ms-settings:defaultapps?registeredAppUser=RustNote", ""),
            Hook::Media => system::open("ms-settings:defaultapps?registeredAppUser=Rustalgia", ""),
            Hook::Browser => system::open("ms-settings:defaultapps?registeredAppUser=Rustique", ""),
            Hook::TaskManager => system::open(exe, ""),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Travaille dans une branche jetable du registre, jamais dans les vrais réglages.
    #[test]
    fn hooks_are_written_then_fully_removed() {
        let path = format!(r"Software\RustineTest\{}", std::process::id());
        let root = CURRENT_USER.create(&path).unwrap();
        let exe = r"C:\Apps\rustyfiles\app.exe";
        for hook in [Hook::Calculator, Hook::Snip, Hook::Text, Hook::Folders] {
            assert!(!hook.applied_in(&root, exe), "{hook:?} avant");
            hook.apply_in(&root, exe).unwrap();
            assert!(hook.applied_in(&root, exe), "{hook:?} posé");
            hook.remove_in(&root);
            assert!(!hook.applied_in(&root, exe), "{hook:?} retiré");
        }
        // Un autre gestionnaire de fichiers n'est pas touché.
        verb(&root, FOLDER_OPEN, r#""C:\Autre\fm.exe" "%1""#).unwrap();
        Hook::Folders.remove_in(&root);
        assert!(read(&root, &format!(r"{FOLDER_OPEN}\command"), "").contains("Autre"));
        // Les formats de photos passent à Rustalgia, puis retrouvent leur valeur.
        for ext in [".rustine-a", ".rustine-b"] {
            set(&root, MEDIA_FORMATS, ext, MEDIA).unwrap();
        }
        set(&root, r"Software\Classes\.rustine-b", "", "avant").unwrap();
        Hook::Media.apply_in(&root, exe).unwrap();
        assert!(Hook::Media.applied_in(&root, exe));
        assert_eq!(fallback(&root, ".rustine-b"), MEDIA);
        Hook::Media.remove_in(&root);
        assert_eq!((fallback(&root, ".rustine-a").as_str(), fallback(&root, ".rustine-b").as_str()), ("", "avant"));
        Hook::Browser.apply_in(&root, exe).unwrap();
        assert!(Hook::Browser.applied_in(&root, exe));
        CURRENT_USER.remove_tree(&path).unwrap();
        let _ = CURRENT_USER.remove_tree(r"Software\RustineTest");
    }
}
