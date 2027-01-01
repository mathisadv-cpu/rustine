//! Les applications que Rustine sait poser, et ce que chacune remplace dans Windows.

use crate::hooks::Hook;

/// Façon de lancer l'installateur sans fenêtre.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Setup {
    Inno,
    /// Inno Setup qui demanderait sinon « pour moi ou pour tous ».
    InnoUser,
    Nsis,
    Velopack,
}

impl Setup {
    pub fn args(self) -> &'static str {
        match self {
            Setup::Inno => "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-",
            Setup::InnoUser => "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /CURRENTUSER",
            Setup::Nsis => "/S",
            Setup::Velopack => "--silent",
        }
    }
}

pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    pub repo: &'static str,
    /// Début et fin du nom de l'installateur dans la version publiée.
    pub asset: (&'static str, &'static str),
    pub setup: Setup,
    /// L'installateur demande une autorisation d'administrateur.
    pub admin: bool,
    /// Emplacements habituels, le plus récent d'abord.
    pub exes: &'static [&'static str],
    /// Clé de désinstallation, pour retrouver l'app posée ailleurs.
    pub uninstall: &'static str,
    /// Ce que l'app remplace, ou ce qu'elle apporte si elle ne remplace rien.
    pub role: &'static str,
    /// Pictogramme de l'app Windows (police Segoe Fluent Icons).
    pub glyph: &'static str,
    pub hook: Option<Hook>,
    /// L'app travaille fenêtre fermée : Rustine la lance avec `--background` une fois posée.
    pub background: bool,
    /// Apps du Store à désinstaller une fois la remplaçante en place.
    pub packages: &'static [&'static str],
}

impl App {
    pub fn replaces(&self) -> bool {
        !self.glyph.is_empty()
    }
}

const BASE: App = App {
    id: "", name: "", repo: "", asset: ("", ""), setup: Setup::Inno, admin: false, exes: &[], uninstall: "",
    role: "", glyph: "", hook: None, background: false, packages: &[],
};

pub const APPS: &[App] = &[
    App {
        id: "rustcalc", name: "RustCalc", repo: "mathisadv-cpu/rustcalc", asset: ("rustcalc-setup", ".exe"),
        exes: &[r"%LOCALAPPDATA%\Programs\RustCalc\rustcalc.exe", r"%LOCALAPPDATA%\Programs\Calcurust\calcurust.exe"],
        uninstall: "{6B0E3C52-8D5B-4E0B-9C1D-2F6A7C1E9A41}_is1",
        role: "Calculatrice", glyph: "\u{E8EF}", hook: Some(Hook::Calculator),
        packages: &["Microsoft.WindowsCalculator_8wekyb3d8bbwe"], ..BASE
    },
    App {
        id: "rustsnap", name: "RustSnap", repo: "mathisadv-cpu/RustSnap", asset: ("RustSnap-Setup", ".exe"),
        exes: &[r"%LOCALAPPDATA%\Programs\RustSnap\RustSnap.exe"], uninstall: "RustSnap",
        role: "Outil Capture d'écran", glyph: "\u{E722}", hook: Some(Hook::Snip),
        packages: &["Microsoft.ScreenSketch_8wekyb3d8bbwe"], ..BASE
    },
    App {
        id: "rustnote", name: "RustNote", repo: "mathisadv-cpu/rustnote", asset: ("rustnote-setup", ".exe"),
        setup: Setup::InnoUser,
        exes: &[r"%LOCALAPPDATA%\Programs\RustNote\rustnote.exe", r"%ProgramFiles%\RustNote\rustnote.exe"],
        uninstall: "{7C1E5D0A-93B4-4F0E-9A57-2D6B8E41C3F9}_is1",
        role: "Bloc-notes", glyph: "\u{E70B}", hook: Some(Hook::Text),
        packages: &["Microsoft.WindowsNotepad_8wekyb3d8bbwe"], ..BASE
    },
    App {
        id: "rustyfiles", name: "rustyfiles", repo: "gelenmedya/rustyfiles", asset: ("rustyfiles-win-Setup", ".exe"),
        setup: Setup::Velopack,
        exes: &[r"%LOCALAPPDATA%\rustyfiles\current\rustyfiles.exe"], uninstall: "rustyfiles",
        role: "Explorateur de fichiers", glyph: "\u{EC50}", hook: Some(Hook::Folders), ..BASE
    },
    App {
        id: "argus", name: "Argus", repo: "Ray-lea/Argus", asset: ("Argus_", "_x64-setup.exe"),
        setup: Setup::Nsis, admin: true,
        exes: &[r"%ProgramFiles%\Argus\argus.exe"], uninstall: "Argus",
        role: "Gestionnaire des tâches", glyph: "\u{E9D9}", hook: Some(Hook::TaskManager), ..BASE
    },
    App {
        id: "rustalgia", name: "Rustalgia", repo: "mathisadv-cpu/rustalgia", asset: ("rustalgia-", "-setup.exe"),
        exes: &[r"%LOCALAPPDATA%\Programs\Rustalgia\rustalgia.exe"],
        uninstall: "{7C1B6E0A-5E0B-4B5C-9C8E-2F9D7A3B61C4}_is1",
        role: "Photos et Lecteur multimédia", glyph: "\u{E91B}", hook: Some(Hook::Media),
        packages: &["Microsoft.Windows.Photos_8wekyb3d8bbwe", "Microsoft.ZuneMusic_8wekyb3d8bbwe"], ..BASE
    },
    App {
        id: "rustique", name: "Rustique", repo: "mathisadv-cpu/rustique", asset: ("rustique-setup", ".exe"),
        exes: &[r"%LOCALAPPDATA%\Programs\Rustique\rustique.exe"],
        uninstall: "{6E0B7C52-3A0F-4B7E-9C64-5B1D2F8A9E31}_is1",
        role: "Microsoft Edge", glyph: "\u{E774}", hook: Some(Hook::Browser), ..BASE
    },
    App {
        id: "rustral", name: "Rustral", repo: "mathisadv-cpu/rustral", asset: ("rustral-setup", ".exe"),
        exes: &[r"%LOCALAPPDATA%\Programs\Rustral\rustral.exe"],
        uninstall: "{4B8D2F61-5C0E-4E0A-8F3B-A17C96D2E054}_is1",
        role: "Météo et Widgets", glyph: "\u{E706}", hook: Some(Hook::Weather), background: true,
        packages: &["Microsoft.BingWeather_8wekyb3d8bbwe", "MicrosoftWindows.Client.WebExperience_cw5n1h2txyewy"], ..BASE
    },
    App {
        id: "rustalarme", name: "RustAlarme", repo: "mathisadv-cpu/rustalarme", asset: ("rustalarme-setup", ".exe"),
        exes: &[r"%LOCALAPPDATA%\Programs\RustAlarme\rustalarme.exe"],
        uninstall: "{872143EB-5461-47D5-A408-003BB4FB514A}_is1",
        role: "Horloge", glyph: "\u{E823}", hook: Some(Hook::Clock), background: true,
        packages: &["Microsoft.WindowsAlarms_8wekyb3d8bbwe"], ..BASE
    },
    // Rien à brancher : RustFind a son propre raccourci. Arrêter l'indexation de Windows reste une option chez lui.
    App {
        id: "rustfind", name: "RustFind", repo: "mathisadv-cpu/rustfind", asset: ("rustfind-setup", ".exe"),
        exes: &[r"%LOCALAPPDATA%\Programs\RustFind\rustfind.exe"],
        uninstall: "{FD5636A4-16AA-4E04-AE58-35C39866952A}_is1",
        role: "Recherche Windows", glyph: "\u{E721}", background: true, ..BASE
    },
    App {
        id: "multiapp", name: "Multi App", repo: "mathisadv-cpu/multi-app", asset: ("RustMultiApp_", "_x64-setup.exe"),
        setup: Setup::Nsis,
        exes: &[r"%LOCALAPPDATA%\Rust Multi App\multi-app.exe", r"%LOCALAPPDATA%\Multi App\multi-app.exe"], uninstall: "Multi App",
        role: "YouTube, Netflix, Twitch et les autres au même endroit", ..BASE
    },
    App {
        id: "rusttiktok", name: "Rust TikTok", repo: "mathisadv-cpu/rust-tiktok", asset: ("RustTikTok-Setup-", ".exe"),
        exes: &[r"%LOCALAPPDATA%\Programs\Rust TikTok\tiktok-rust.exe", r"%LOCALAPPDATA%\Programs\TikTok Rust\tiktok-rust.exe"],
        uninstall: "{7D3B9A52-61C4-4E0B-9C27-5F1E8A64D0B3}_is1", role: "TikTok sur le Bureau", ..BASE
    },
    App {
        id: "anirust", name: "AniRust", repo: "mathisadv-cpu/anirust", asset: ("AniRust-Setup", ".exe"),
        exes: &[r"%LOCALAPPDATA%\Programs\AniRust\anirust.exe"], uninstall: "AniRust_is1",
        role: "Découvrir et suivre ses animés", ..BASE
    },
    App {
        id: "rustoff", name: "Rustoff", repo: "mathisadv-cpu/rustoff", asset: ("Rustoff-setup", ".exe"), setup: Setup::InnoUser,
        exes: &[r"%LOCALAPPDATA%\Programs\Rustoff\rustoff.exe", r"%ProgramFiles%\Rustoff\rustoff.exe"],
        uninstall: "{6D0B6C0E-3B0F-4C57-9E0B-5B7C5A2E91D4}_is1", role: "Libère la RAM et la VRAM oubliées", ..BASE
    },
    App {
        id: "rustavox", name: "Rustavox", repo: "mathisadv-cpu/rustavox", asset: ("Rustavox_", "_x64-setup.exe"), setup: Setup::Nsis,
        exes: &[r"%LOCALAPPDATA%\Rustavox\Rustavox.exe"], uninstall: "Rustavox",
        role: "Un micro propre pour Discord et les jeux", ..BASE
    },
    App {
        id: "rustyassistant", name: "Rusty Assistant", repo: "mathisadv-cpu/rusty-assistant", asset: ("Rusty-Assistant-Installation", ".exe"),
        setup: Setup::Nsis,
        exes: &[r"%LOCALAPPDATA%\Rusty Assistant\rusty-assistant.exe"], uninstall: "Rusty Assistant",
        role: "Un robot à qui parler, sans cloud (garde 3 Go de RAM)", ..BASE
    },
    App {
        id: "diapason", name: "Diapason", repo: "mathisadv-cpu/diapason", asset: ("Diapason_", "_x64-setup.exe"), setup: Setup::Nsis,
        exes: &[r"%LOCALAPPDATA%\Diapason\diapason.exe"], uninstall: "Diapason",
        role: "Trouve la meilleure IA locale pour ce PC", ..BASE
    },
    App {
        id: "filon", name: "Filon", repo: "mathisadv-cpu/filon", asset: ("Filon_", "_x64-setup.exe"), setup: Setup::Nsis,
        exes: &[r"%LOCALAPPDATA%\Filon\filon.exe"], uninstall: "Filon",
        role: "Trouve ce que ce PC a intérêt à miner", ..BASE
    },
    App {
        id: "trouvaille", name: "Trouvaille", repo: "mathisadv-cpu/Trouvaille", asset: ("Trouvaille-Setup", ".exe"),
        exes: &[r"%LOCALAPPDATA%\Programs\Trouvaille\Trouvaille.exe"], uninstall: "",
        role: "Skills, plugins et MCP pour Claude (écrite en Python)", ..BASE
    },
];

pub fn find(id: &str) -> Option<&'static App> {
    APPS.iter().find(|a| a.id.eq_ignore_ascii_case(id))
}
