//! Remplacement d'une ou de toutes les apps : télécharger, installer, brancher, retirer l'ancienne.

use crate::{
    catalog::App,
    github::{self, Installer},
    hooks::Hook,
    system,
};
use std::{path::PathBuf, sync::mpsc, thread};
use windows_registry::CURRENT_USER;

/// État réel, relu dans Windows à chaque fois : rien n'est supposé.
#[derive(Clone, Debug, Default)]
pub struct Status {
    pub exe: Option<PathBuf>,
    pub version: String,
    /// Les branchements que Rustine fait seule sont en place.
    pub hooked: bool,
    /// L'app Windows remplacée est encore installée.
    pub original: bool,
    /// Dernier geste réservé à l'utilisateur.
    pub pending: Option<&'static str>,
    /// Formats pour lesquels Windows demandera une fois quelle app prendre.
    pub asked: Vec<String>,
    /// Apps Windows que Rustine ne remplace pas, mais qui causent cette question.
    pub editors: Vec<&'static str>,
}

/// Retirées seulement si l'utilisateur le demande : aucune app Rust ne les remplace.
const EDITORS: [(&str, &str); 2] =
    [("Paint", "Microsoft.Paint_8wekyb3d8bbwe"), ("Clipchamp", "Clipchamp.Clipchamp_yxz26nhyzhsrt")];
const REMOVED: &str = r"Software\Rustine\Retirees";

impl Status {
    pub fn in_place(&self) -> bool {
        self.exe.is_some() && self.hooked && !self.removable()
    }

    /// Désinstaller l'app Windows suffirait à finir le remplacement, sans passer par les Paramètres.
    pub fn removable(&self) -> bool {
        self.original && self.pending.is_some()
    }
}

pub fn status(app: &App) -> Status {
    let exe = system::locate(app);
    let path = exe.as_ref().map(|e| e.display().to_string()).unwrap_or_default();
    let asked = app.hook.filter(|_| exe.is_some()).map(Hook::asked).unwrap_or_default();
    let editors = EDITORS.iter().filter(|(_, p)| !asked.is_empty() && system::has_package(p)).map(|(name, _)| *name).collect();
    Status {
        version: exe.as_deref().and_then(system::file_version).unwrap_or_default(),
        hooked: exe.is_some() && app.hook.is_none_or(|h| h.applied(&path)),
        original: app.packages.iter().any(|p| system::has_package(p)),
        pending: app.hook.filter(|_| exe.is_some()).and_then(Hook::pending),
        exe,
        asked,
        editors,
    }
}

/// Désinstalle Paint et Clipchamp, pour que Windows n'hésite plus entre eux et Rustalgia.
pub fn remove_editors() -> Result<(), String> {
    for (_, family) in EDITORS.iter().filter(|(_, p)| system::has_package(p)) {
        system::remove_package(family)?;
        _ = CURRENT_USER.create(REMOVED).and_then(|k| k.set_string(family, ""));
    }
    system::refresh_shell();
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Waiting,
    Downloading(f32),
    Installing,
    Removing,
    /// Terminé, avec une remarque éventuelle.
    Done(Option<String>),
    Failed(String),
}

/// Télécharge l'installateur, ou rien si la version installée est la dernière.
fn fetch(app: &App, report: &dyn Fn(Event)) -> Result<Option<Installer>, String> {
    let exe = system::locate(app);
    let release = match github::latest(app.repo, app.asset) {
        Ok(r) => r,
        // Sans réseau, une app déjà installée peut quand même être branchée.
        Err(_) if exe.is_some() => return Ok(None),
        Err(e) => return Err(e),
    };
    let current = exe.as_deref().and_then(system::file_version).unwrap_or_default();
    if exe.is_some() && !github::newer(&release.version, &current) {
        return Ok(None);
    }
    report(Event::Downloading(0.0));
    github::download(&release, |p| report(Event::Downloading(p))).map(Some)
}

fn finish(app: &App, installer: Option<Installer>, remove: bool, report: &dyn Fn(Event)) -> Result<Option<String>, String> {
    report(Event::Installing);
    if let Some(file) = installer {
        system::run(&file.path, app.setup.args())?;
    }
    let exe = system::locate(app).ok_or("l'installateur a fini, mais l'app est introuvable")?;
    let connect = || match app.hook {
        Some(hook) => hook.apply(&exe.display().to_string()).map_err(|e| format!("branchement refusé : {}", e.message())),
        None => Ok(()),
    };
    // Avant de retirer quoi que ce soit : si le branchement échoue, l'app Windows reste.
    connect()?;
    let mut note = None;
    for family in app.packages.iter().filter(|f| remove && system::has_package(f)) {
        if app.hook == Some(Hook::Text) && system::notepad_has_tabs() {
            note = Some("Bloc-notes conservé : il garde des onglets ouverts".to_owned());
        } else {
            report(Event::Removing);
            // L'app Rust est en place : un refus ici n'annule rien.
            if let Err(e) = system::remove_package(family) {
                note = Some(format!("{} conservé. {e}", app.role));
            }
        }
    }
    // Windows efface les protocoles et formats d'une app qu'il désinstalle, les nôtres compris.
    connect()?;
    if app.background {
        // Sans effet si l'app tourne déjà.
        system::open(&exe.display().to_string(), "--background");
    }
    system::refresh_shell();
    Ok(note)
}

/// Télécharge tout en parallèle et installe une app à la fois, celles qui demandent une autorisation d'abord.
pub fn replace(apps: &[&'static App], remove: bool, report: impl Fn(&'static App, Event) + Send + Sync) {
    let mut queue = apps.to_vec();
    queue.sort_by_key(|a| !a.admin);
    let (tx, rx) = mpsc::channel();
    let report = &report;
    thread::scope(|s| {
        for app in &queue {
            report(app, Event::Waiting);
            let (app, tx) = (*app, tx.clone());
            s.spawn(move || _ = tx.send((app, fetch(app, &|e| report(app, e)))));
        }
        drop(tx);
        let mut ready: Vec<_> = Vec::new();
        for app in &queue {
            // Les demandes d'autorisation restent groupées au début ; le reste suit l'ordre des téléchargements.
            let next = loop {
                let wanted = |a: &App| if app.admin { a.id == app.id } else { !a.admin };
                if let Some(i) = ready.iter().position(|(a, _): &(&App, _)| wanted(a)) {
                    break ready.swap_remove(i);
                }
                match rx.recv() {
                    Ok(r) => ready.push(r),
                    Err(_) => return,
                }
            };
            let (app, file) = next;
            let done = file.and_then(|f| finish(app, f, remove, &|e| report(app, e)));
            report(app, done.map_or_else(Event::Failed, Event::Done));
        }
    });
}

/// Débranche l'app Rust et remet celle de Windows. L'app Rust reste installée.
pub fn restore(app: &App) -> Option<String> {
    if let Some(hook) = app.hook {
        hook.remove();
    }
    let mut packages = app.packages.to_vec();
    if app.hook == Some(Hook::Media) {
        packages.extend(EDITORS.iter().map(|(_, p)| *p).filter(|p| CURRENT_USER.open(REMOVED).is_ok_and(|k| k.get_value(p).is_ok())));
        _ = CURRENT_USER.remove_tree(REMOVED);
    }
    let back = packages.iter().filter(|p| !system::restore_package(p)).count() == 0;
    system::refresh_shell();
    (!back).then(|| "Cliquez sur « Obtenir » dans le Microsoft Store".to_owned())
}
