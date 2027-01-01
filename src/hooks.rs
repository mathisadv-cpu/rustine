//! Branchements dans Windows : touches, protocoles, dossiers et types de fichiers.
//!
//! Tout est écrit pour l'utilisateur courant, sans droits d'administrateur, et se retire.
//! Windows réserve à l'utilisateur le choix des applications par défaut : quand il en reste
//! un à faire, `Hook::pending` le signale et `Hook::finish` ouvre la bonne page.

use crate::system;
use std::collections::{BTreeSet, HashMap};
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
    Weather,
    Clock,
}

const CLASSES: &str = r"Software\Classes";
/// Formats que l'installateur de Rustalgia déclare à Windows.
const MEDIA_FORMATS: &str = r"Software\Rustalgia\Capabilities\FileAssociations";
const MEDIA: &str = "Rustalgia.Media";
/// Ce que valaient les formats avant Rustine, pour les rendre.
const BACKUP: &str = r"Software\Rustine\Formats";
/// Types des autres apps que Rustine a retirés de la course.
const MASKS: &str = r"Software\Rustine\Masques";
/// Valeur documentée par Microsoft : ce type n'est plus proposé d'office pour ouvrir un format.
const MASK: &str = "NoOpenWith";
const FILE_EXTS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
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

/// Formats que Rustine confie à Rustalgia. Ceux d'une app choisie par l'utilisateur, comme VLC, n'en sont pas.
fn taken(root: &Key, ext: &str) -> bool {
    fallback(root, ext) == MEDIA || system::opened_by_windows(ext)
}

fn value_names(root: &Key, path: &str) -> Vec<String> {
    root.open(path).and_then(|k| k.values().map(|v| v.map(|(name, _)| name).collect())).unwrap_or_default()
}

/// Types que les programmes installés déclarent à Windows, par format.
fn declared(root: &Key) -> HashMap<String, Vec<String>> {
    let mut all: HashMap<_, Vec<_>> = HashMap::new();
    for hive in [root, LOCAL_MACHINE] {
        for app in value_names(hive, r"Software\RegisteredApplications") {
            let path = format!(r"{}\FileAssociations", read(hive, r"Software\RegisteredApplications", &app));
            for ext in value_names(hive, &path) {
                let id = read(hive, &path, &ext);
                all.entry(ext.to_lowercase()).or_default().push(id);
            }
        }
    }
    all
}

/// Types qui disputent un format à Rustalgia : tant qu'il en reste un, Windows demande quelle app prendre.
fn rivals(root: &Key) -> Vec<String> {
    let declared = declared(root);
    let types = |ext: &str| {
        let mut ids = value_names(LOCAL_MACHINE, &format!(r"{CLASSES}\{ext}\OpenWithProgids"));
        ids.extend(value_names(root, &format!(r"{CLASSES}\{ext}\OpenWithProgids")));
        ids.extend(value_names(root, &format!(r"{FILE_EXTS}\{ext}\OpenWithProgids")));
        ids.push(read(LOCAL_MACHINE, &format!(r"{CLASSES}\{ext}"), ""));
        ids.extend(declared.get(ext).cloned().unwrap_or_default());
        ids
    };
    // Un navigateur, ou une app que l'utilisateur a choisie pour un autre format, garde toute sa place.
    let (ours, theirs): (Vec<_>, Vec<_>) = media_formats(root).into_iter().partition(|e| taken(root, e));
    let mut kept: BTreeSet<String> = theirs.iter().map(|e| system::default_app(e)).collect();
    kept.extend([".html", ".htm"].into_iter().flat_map(types));
    let known = |id: &String| [root, LOCAL_MACHINE].iter().any(|h| h.open(format!(r"{CLASSES}\{id}")).is_ok());
    let found: BTreeSet<_> = ours.iter().flat_map(|e| types(e)).collect();
    found.into_iter().filter(|id| !id.is_empty() && id != MEDIA && !id.contains('\\') && !kept.contains(id) && known(id)).collect()
}

fn masked(root: &Key, id: &str) -> bool {
    root.open(format!(r"{CLASSES}\{id}")).is_ok_and(|k| k.get_value(MASK).is_ok())
}

fn mask_rivals(root: &Key) -> Result<()> {
    for id in rivals(root) {
        if !masked(root, &id) {
            set(root, MASKS, &id, "")?;
            set(root, &format!(r"{CLASSES}\{id}"), MASK, "")?;
        }
    }
    Ok(())
}

fn unmask(root: &Key) {
    for id in value_names(root, MASKS) {
        let path = format!(r"{CLASSES}\{id}");
        let Ok(key) = root.options().read().write().open(&path) else { continue };
        _ = key.remove_value(MASK);
        // Une clé créée seulement pour le masque ne laisse rien derrière elle.
        if key.keys().is_ok_and(|mut k| k.next().is_none()) && key.values().is_ok_and(|mut v| v.next().is_none()) {
            _ = root.remove_tree(&path);
        }
    }
    _ = root.remove_tree(MASKS);
}

impl Hook {
    pub fn apply(self, exe: &str) -> Result<()> {
        self.apply_in(CURRENT_USER, exe)?;
        if matches!(self, Hook::Weather | Hook::Clock) {
            // Sans effet si l'app tourne déjà.
            system::open(exe, "--background");
        }
        Ok(())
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
                mask_rivals(root)
            }
            Hook::Weather => set(root, RUN, "Rustral", &format!("\"{exe}\" --background")),
            // Une alarme ne sonne que si l'app tourne : elle démarre avec Windows.
            Hook::Clock => {
                set(root, RUN, "RustAlarme", &format!("\"{exe}\" --background"))?;
                protocol(root, "ms-clock", exe)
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
            Hook::Media => {
                media_formats(root).iter().all(|e| fallback(root, e) == MEDIA || !system::opened_by_windows(e))
                    && rivals(root).iter().all(|id| masked(root, id))
            }
            Hook::Weather => read(root, RUN, "Rustral").to_lowercase().contains("rustral.exe"),
            // Le démarrage avec Windows se coupe dans RustAlarme : ce choix n'est pas une panne.
            Hook::Clock => protocol_is(root, "ms-clock", exe),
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
                unmask(root);
            }
            Hook::Weather => drop_value(RUN, "Rustral"),
            Hook::Clock => {
                drop_value(RUN, "RustAlarme");
                drop_tree(r"Software\Classes\ms-clock");
            }
            Hook::Browser | Hook::TaskManager => {}
        }
    }

    /// Le dernier geste que Windows réserve à l'utilisateur, s'il reste à faire.
    pub fn pending(self) -> Option<&'static str> {
        let default = |what: &str, id: &str| same(&system::default_app(what), id);
        match self {
            Hook::Text if !default(".txt", "RustNote.Document") => Some("Le Bloc-notes ouvre encore les fichiers texte"),
            Hook::Media if media_formats(CURRENT_USER).iter().any(|e| {
                !default(e, MEDIA) && !default(e, "Unknown") && system::opened_by_windows(e)
            }) => Some("Windows ouvre encore certaines photos ou vidéos"),
            Hook::Weather if crate::catalog::find("rustral").is_some_and(|a| a.packages.iter().any(|p| system::has_package(p))) => {
                Some("La météo de Windows est encore là")
            }
            Hook::Browser if !default("https", "RustiqueURL") => {
                Some("Un clic : « Définir par défaut », en haut de la page")
            },
            Hook::TaskManager if !read(LOCAL_MACHINE, TASKMGR, "Debugger").to_lowercase().contains("argus") => {
                Some("Dans Argus : Paramètres, puis « Remplacer le Gestionnaire des tâches »")
            }
            _ => None,
        }
    }

    /// Formats pour lesquels Windows demandera une fois quelle app prendre, car une autre sait les ouvrir.
    pub fn asked(self) -> Vec<String> {
        let unknown = |e: &String| same(&system::default_app(e), "Unknown");
        if self == Hook::Media { media_formats(CURRENT_USER).into_iter().filter(unknown).collect() } else { Vec::new() }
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
        let exe = r"C:\Apps\rustyfiles\rustral.exe";
        for hook in [Hook::Calculator, Hook::Snip, Hook::Text, Hook::Folders, Hook::Weather, Hook::Clock] {
            assert!(!hook.applied_in(&root, exe), "{hook:?} avant");
            hook.apply_in(&root, exe).unwrap();
            assert!(hook.applied_in(&root, exe), "{hook:?} posé");
            hook.remove_in(&root);
            assert!(!hook.applied_in(&root, exe), "{hook:?} retiré");
            assert!(value_names(&root, RUN).is_empty(), "{hook:?} ne démarre plus avec Windows");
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
        // « Rival » dispute un format ; « Navigateur » ouvre aussi les pages web et garde sa place.
        for id in ["Rival", "Navigateur"] {
            set(&root, r"Software\Classes\.rustine-a\OpenWithProgids", id, "").unwrap();
        }
        set(&root, r"Software\Classes\.html\OpenWithProgids", "Navigateur", "").unwrap();
        set(&root, r"Software\Classes\Navigateur", "", "Page").unwrap();
        root.create(r"Software\Classes\Rival").unwrap();
        assert!(!Hook::Media.applied_in(&root, exe));
        Hook::Media.apply_in(&root, exe).unwrap();
        assert!(Hook::Media.applied_in(&root, exe));
        assert!(masked(&root, "Rival") && !masked(&root, "Navigateur"));
        assert_eq!(fallback(&root, ".rustine-b"), MEDIA);
        Hook::Media.remove_in(&root);
        assert!(!masked(&root, "Rival") && root.open(MASKS).is_err());
        assert_eq!((fallback(&root, ".rustine-a").as_str(), fallback(&root, ".rustine-b").as_str()), ("", "avant"));
        Hook::Browser.apply_in(&root, exe).unwrap();
        assert!(Hook::Browser.applied_in(&root, exe));
        CURRENT_USER.remove_tree(&path).unwrap();
        let _ = CURRENT_USER.remove_tree(r"Software\RustineTest");
    }
}
