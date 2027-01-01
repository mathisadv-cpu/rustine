#![windows_subsystem = "windows"]

mod catalog;
mod engine;
mod github;
mod hooks;
mod system;
mod update;

use catalog::{APPS, App as Entry};
use engine::{Event, Status};
use github::Release;
use hooks::Hook;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
    thread,
};

slint::include_modules!();

const WEBSITE: &str = "https://mathisadv-cpu.github.io/rustine/";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |a: &str| args.iter().any(|x| x == a);
    let after = |a: &str| args.iter().skip_while(|x| *x != a).nth(1).map(String::as_str);
    if has("--liste") || has("--remplacer") || has("--retablir") {
        std::process::exit(command_line(after("--remplacer"), after("--retablir"), !has("--garder"), has("--sans-paint")));
    }
    if !system::claim_instance() {
        return;
    }
    if let Err(e) = run() {
        eprintln!("Rustine n'a pas pu démarrer : {e}");
        std::process::exit(1);
    }
}

/// `--liste`, `--remplacer tout|id,id [--garder] [--sans-paint]`, `--retablir id`
fn command_line(replace: Option<&str>, restore: Option<&str>, remove: bool, editors: bool) -> i32 {
    system::attach_console();
    if let Some(app) = restore.and_then(catalog::find) {
        println!("{} : {}", app.role, engine::restore(app).unwrap_or("rétabli".into()));
        return 0;
    }
    let mut failed = false;
    if let Some(list) = replace {
        let apps: Vec<_> = match list {
            "tout" => APPS.iter().filter(|a| a.replaces()).collect(),
            ids => ids.split(',').filter_map(catalog::find).collect(),
        };
        let errors = Mutex::new(0);
        engine::replace(&apps, remove, |app, event| match event {
            Event::Done(note) => println!("{} : en place. {}", app.name, note.unwrap_or_default()),
            Event::Failed(e) => {
                *errors.lock().unwrap() += 1;
                println!("{} : échec, {e}", app.name)
            }
            _ => {}
        });
        failed = apps.is_empty() || *errors.lock().unwrap() > 0;
        if editors && let Err(e) = engine::remove_editors() {
            println!("Paint et Clipchamp : {e}");
            failed = true;
        }
    }
    println!();
    for app in APPS {
        let s = engine::status(app);
        println!("{:<11} {:<8} {}", app.id, s.version, describe(app, &s, None).0);
    }
    failed as i32
}

/// Texte, ton et bouton d'une ligne.
fn describe(app: &Entry, s: &Status, latest: Option<&Release>) -> (String, i32, &'static str) {
    if s.exe.is_none() {
        return ("Pas encore installée".into(), 0, if app.replaces() { "Remplacer" } else { "Installer" });
    }
    if let Some(r) = latest.filter(|r| github::newer(&r.version, &s.version)) {
        return (format!("{} installée, {} disponible", s.version, r.version), 0, "Mettre à jour");
    }
    if !s.hooked {
        return ("Installée, pas encore branchée".into(), 0, "Remplacer");
    }
    if let Some(step) = s.pending.filter(|_| s.removable()) {
        return (step.into(), 2, "Remplacer");
    }
    if let Some(step) = s.pending {
        return (step.into(), 2, "Terminer");
    }
    if !s.asked.is_empty() {
        let n = s.asked.len();
        let which = if n > 3 { format!("{n} formats") } else { s.asked.join(", ") };
        return (format!("En place. Windows demandera une fois pour {which}"), 2, "");
    }
    if s.original {
        return (format!("En place, {} aussi", app.role), 1, "");
    }
    (format!("{} {}", if app.replaces() { "En place" } else { "Installée" }, s.version).trim_end().into(), 1, "")
}

/// Ce que l'interface sait, partagé avec les tâches de fond.
#[derive(Default)]
struct State {
    status: HashMap<&'static str, Status>,
    latest: HashMap<&'static str, Release>,
    events: HashMap<&'static str, Event>,
    notes: HashMap<&'static str, String>,
    busy: bool,
    checked: bool,
}

type Shared = Arc<Mutex<State>>;

fn row(index: usize, app: &'static Entry, state: &State) -> Row {
    let s = state.status.get(app.id).cloned().unwrap_or_default();
    let (mut text, mut tone, mut action) =
        if state.checked { describe(app, &s, state.latest.get(app.id)) } else { ("Vérification…".into(), 0, "") };
    let mut progress = -1.0;
    let working = |t: &str| (t.to_owned(), 0, "");
    match state.events.get(app.id) {
        Some(Event::Waiting) => (text, tone, action) = working("En attente"),
        Some(Event::Downloading(p)) => {
            (text, tone, action) = working(&format!("Téléchargement {} %", (p * 100.0) as u32));
            progress = *p;
        }
        Some(Event::Installing) => {
            (text, tone, action) = working("Installation…");
            progress = 1.0;
        }
        Some(Event::Removing) => {
            (text, tone, action) = working("Retrait de l'app Windows…");
            progress = 1.0;
        }
        Some(Event::Failed(e)) => (text, tone, action) = (format!("Échec : {e}"), 3, "Réessayer"),
        Some(Event::Done(_)) | None => {
            if let Some(note) = state.notes.get(app.id).filter(|_| tone != 2 || s.removable()) {
                text = note.clone();
            }
        }
    }
    let removable = matches!(app.hook, Some(Hook::Calculator | Hook::Snip | Hook::Text | Hook::Folders | Hook::Clock));
    Row {
        id: app.id.into(),
        name: app.name.into(),
        role: app.role.into(),
        glyph: app.glyph.into(),
        icon: index as i32,
        status: text.into(),
        tone,
        progress,
        action: action.into(),
        can_restore: s.in_place() && (removable || !app.packages.is_empty() && !s.original),
        placed: s.in_place(),
    }
}

struct Models {
    replacements: Rc<VecModel<Row>>,
    extras: Rc<VecModel<Row>>,
}

thread_local! {
    static MODELS: RefCell<Option<Models>> = const { RefCell::new(None) };
}

fn show(ui: &App, state: &State) {
    MODELS.with_borrow(|models| {
        let Some(models) = models else { return };
        for (model, replaces) in [(&models.replacements, true), (&models.extras, false)] {
            let apps = APPS.iter().enumerate().filter(|(_, a)| a.replaces() == replaces);
            for (line, (index, app)) in apps.enumerate() {
                let new = row(index, app, state);
                // Ne réécrire que ce qui change garde l'animation et le focus clavier.
                use slint::Model;
                match model.row_data(line) {
                    Some(old) if old == new => {}
                    Some(_) => model.set_row_data(line, new),
                    None => model.push(new),
                }
            }
        }
    });
    let wanted: Vec<_> = APPS.iter().filter(|a| a.replaces()).collect();
    let missing: Vec<_> = wanted.iter().filter(|a| !state.status.get(a.id).is_some_and(Status::in_place)).collect();
    ui.set_total(wanted.len() as i32);
    ui.set_editors(state.status.values().flat_map(|s| s.editors.clone()).collect::<Vec<_>>().join(" et ").into());
    ui.set_placed((wanted.len() - missing.len()) as i32);
    let installs = |a: &&&&Entry| a.admin && state.status.get(a.id).is_none_or(|s| s.exe.is_none());
    ui.set_prompts(missing.iter().filter(installs).count() as i32);
    ui.set_busy(state.busy || !state.checked);
    let failures = state.events.values().filter(|e| matches!(e, Event::Failed(_))).count();
    let last = wanted.iter().filter(|a| state.status.get(a.id).is_some_and(|s| s.pending.is_some())).count();
    ui.set_message(match (state.checked, state.busy, failures, last, missing.len()) {
        (false, ..) => "Vérification de ce PC…".into(),
        (_, true, ..) => "Vous pouvez laisser Rustine travailler. Acceptez les autorisations de Windows.".into(),
        (_, _, f, ..) if f > 0 => format!("{f} échec{} : voir la liste.", if f > 1 { "s" } else { "" }).into(),
        (_, _, _, l, 0) if l > 0 => {
            format!("Reste {l} choix que Windows vous réserve : cliquez sur « Terminer ».").into()
        }
        _ => "".into(),
    });
}

fn post(ui: &slint::Weak<App>, state: &Shared) {
    let state = state.clone();
    let _ = ui.upgrade_in_event_loop(move |ui| show(&ui, &state.lock().unwrap()));
}

fn read_all(state: &Shared) {
    let status = APPS.iter().map(|a| (a.id, engine::status(a))).collect();
    state.lock().unwrap().status = status;
}

/// Relit l'état de Windows, puis demande à GitHub les dernières versions.
fn refresh(ui: slint::Weak<App>, state: Shared, force: bool) {
    thread::spawn(move || {
        read_all(&state);
        state.lock().unwrap().checked = true;
        post(&ui, &state);
        thread::scope(|s| {
            for app in APPS {
                let state = &state;
                s.spawn(move || {
                    if let Ok(release) = github::latest_shown(app.repo, app.asset, force) {
                        state.lock().unwrap().latest.insert(app.id, release);
                    }
                });
            }
        });
        post(&ui, &state);
    });
}

fn start(ui: &slint::Weak<App>, state: &Shared, apps: Vec<&'static Entry>, remove: bool) {
    {
        let mut s = state.lock().unwrap();
        if s.busy || apps.is_empty() {
            return;
        }
        s.busy = true;
        s.events.clear();
        s.notes.clear();
    }
    post(ui, state);
    let (ui, state) = (ui.clone(), state.clone());
    thread::spawn(move || {
        engine::replace(&apps, remove, |app, event| {
            let fresh = matches!(event, Event::Done(_) | Event::Failed(_)).then(|| engine::status(app));
            let mut s = state.lock().unwrap();
            if let Some(status) = fresh {
                s.status.insert(app.id, status);
            }
            if let Event::Done(Some(note)) = &event {
                s.notes.insert(app.id, note.clone());
            }
            s.events.insert(app.id, event);
            drop(s);
            post(&ui, &state);
        });
        state.lock().unwrap().busy = false;
        post(&ui, &state);
    });
}

fn run() -> Result<(), slint::PlatformError> {
    github::clean();
    let ui = App::new()?;
    ui.set_version(update::CURRENT.into());
    // Pour vérifier l'autre thème sans changer celui de Windows.
    #[cfg(debug_assertions)]
    if let Some(theme) = std::env::var_os("RUSTINE_THEME") {
        ui.global::<Theme>().set_dark(theme == "sombre");
    }
    let models = Models { replacements: Default::default(), extras: Default::default() };
    ui.set_replacements(ModelRc::from(models.replacements.clone()));
    ui.set_extras(ModelRc::from(models.extras.clone()));
    MODELS.set(Some(models));
    let state = Shared::default();
    show(&ui, &state.lock().unwrap());

    let missing = |state: &Shared| -> Vec<&'static Entry> {
        let s = state.lock().unwrap();
        APPS.iter().filter(|a| a.replaces() && !s.status.get(a.id).is_some_and(Status::in_place)).collect()
    };
    ui.on_replace_all({
        let (weak, state) = (ui.as_weak(), state.clone());
        move || start(&weak, &state, missing(&state), weak.unwrap().get_remove_originals())
    });
    ui.on_install_extras({
        let (weak, state) = (ui.as_weak(), state.clone());
        move || start(&weak, &state, APPS.iter().filter(|a| !a.replaces()).collect(), false)
    });
    ui.on_act({
        let (weak, state) = (ui.as_weak(), state.clone());
        move |id| {
            let Some(app) = catalog::find(&id) else { return };
            let status = state.lock().unwrap().status.get(app.id).cloned().unwrap_or_default();
            let outdated = state.lock().unwrap().latest.get(app.id).is_some_and(|r| github::newer(&r.version, &status.version));
            // Retirer l'app Windows finit le travail tout seul. Les Paramètres ne servent que si on la garde.
            let kept = state.lock().unwrap().notes.contains_key(app.id) || !weak.unwrap().get_remove_originals();
            let by_hand = !status.removable() || kept;
            match (app.hook, status.exe) {
                (Some(hook), Some(exe)) if hook != Hook::Weather && status.pending.is_some() && status.hooked && !outdated && by_hand => {
                    hook.finish(&exe.display().to_string())
                }
                _ => start(&weak, &state, vec![app], weak.unwrap().get_remove_originals()),
            }
        }
    });
    ui.on_restore({
        let (weak, state) = (ui.as_weak(), state.clone());
        move |id| {
            let Some(app) = catalog::find(&id) else { return };
            state.lock().unwrap().busy = true;
            post(&weak, &state);
            let (weak, state) = (weak.clone(), state.clone());
            thread::spawn(move || {
                let note = engine::restore(app);
                let status = engine::status(app);
                let mut s = state.lock().unwrap();
                s.events.remove(app.id);
                s.notes.remove(app.id);
                s.status.insert(app.id, status);
                if let Some(note) = note {
                    s.notes.insert(app.id, note);
                }
                s.busy = false;
                drop(s);
                post(&weak, &state);
            });
        }
    });
    ui.on_remove_editors({
        let (weak, state) = (ui.as_weak(), state.clone());
        move || {
            state.lock().unwrap().busy = true;
            post(&weak, &state);
            let (weak, state) = (weak.clone(), state.clone());
            thread::spawn(move || {
                let result = engine::remove_editors();
                read_all(&state);
                let mut s = state.lock().unwrap();
                if let Err(e) = result {
                    s.notes.insert("rustalgia", e);
                }
                s.busy = false;
                drop(s);
                post(&weak, &state);
            });
        }
    });
    ui.on_refresh({
        let (weak, state) = (ui.as_weak(), state.clone());
        move || {
            state.lock().unwrap().checked = false;
            post(&weak, &state);
            refresh(weak.clone(), state.clone(), true);
        }
    });
    ui.on_website(|| system::open(WEBSITE, ""));

    // Mise à jour de Rustine : proposée tout de suite, sinon posée à la fermeture.
    let ready: Arc<Mutex<Option<update::Ready>>> = Arc::default();
    ui.on_restart({
        let ready = ready.clone();
        move || {
            if ready.lock().unwrap().take().is_some_and(|r| r.install(true).is_ok()) {
                let _ = slint::quit_event_loop();
            }
        }
    });
    thread::spawn({
        let (weak, ready) = (ui.as_weak(), ready.clone());
        move || {
            if let Ok(Some(found)) = update::fetch() {
                let version = found.version.clone();
                *ready.lock().unwrap() = Some(found);
                let _ = weak.upgrade_in_event_loop(move |ui| ui.set_update(version.into()));
            }
        }
    });

    // Pendant une installation, fermer la fenêtre la réduit : couper un installateur en route casserait l'app.
    ui.window().on_close_requested({
        let (weak, state) = (ui.as_weak(), state.clone());
        move || {
            if state.lock().unwrap().busy {
                weak.unwrap().window().set_minimized(true);
                return slint::CloseRequestResponse::KeepWindowShown;
            }
            slint::CloseRequestResponse::HideWindow
        }
    });

    // Au retour des Paramètres de Windows, les choix faits là-bas se voient sans rien cliquer.
    let watch = slint::Timer::default();
    watch.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(3), {
        let (weak, state) = (ui.as_weak(), state.clone());
        move || {
            let s = state.lock().unwrap();
            if s.busy || !s.checked || !s.status.values().any(|s| s.pending.is_some()) {
                return;
            }
            drop(s);
            let (weak, state) = (weak.clone(), state.clone());
            thread::spawn(move || {
                let fresh: Vec<_> = APPS.iter().filter(|a| a.hook.is_some()).map(|a| (a.id, engine::status(a))).collect();
                let mut s = state.lock().unwrap();
                if !s.busy {
                    s.status.extend(fresh);
                }
                drop(s);
                post(&weak, &state);
            });
        }
    });

    // Au démarrage, Rustine regarde seulement : rien ne s'installe ni ne se retire sans un clic.
    refresh(ui.as_weak(), state.clone(), false);
    ui.run()?;
    if let Some(ready) = ready.lock().unwrap().take() {
        let _ = ready.install(false);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_follow_the_catalog() {
        let ui = include_str!("../ui/app.slint");
        let icons: Vec<_> = ui
            .lines()
            .filter_map(|l| l.trim().strip_prefix("@image-url(\"../assets/apps/")?.split('.').next())
            .collect();
        assert_eq!(icons, APPS.iter().map(|a| a.id).collect::<Vec<_>>());
    }

    #[test]
    fn a_line_tells_what_is_left_to_do() {
        let app = catalog::find("rustnote").unwrap();
        let mut s = Status::default();
        assert_eq!(describe(app, &s, None).2, "Remplacer");
        s = Status { exe: Some("x".into()), version: "1.1.0".into(), hooked: true, original: false, pending: Some("Choisir"), ..s };
        assert_eq!(describe(app, &s, None), ("Choisir".into(), 2, "Terminer"));
        s.pending = None;
        assert_eq!(describe(app, &s, None), ("En place 1.1.0".into(), 1, ""));
        // L'app Windows est encore là : Rustine peut finir seule.
        s = Status { original: true, pending: Some("Choisir"), ..s };
        assert_eq!(describe(app, &s, None).2, "Remplacer");
        assert!(!s.in_place());
        s.hooked = false;
        assert_eq!(describe(app, &s, None).2, "Remplacer");
        // Sans branchement à faire, l'app est en place dès qu'elle est installée.
        let app = catalog::find("rustfind").unwrap();
        assert!(app.replaces() && app.hook.is_none());
        assert_eq!(describe(app, &Status::default(), None).2, "Remplacer");
        s = Status { exe: Some("x".into()), version: "1.0.0".into(), hooked: true, ..Status::default() };
        assert_eq!(describe(app, &s, None), ("En place 1.0.0".into(), 1, ""));
        assert!(s.in_place());
    }
}
