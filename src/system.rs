//! Accès à Windows : programmes installés, lancement, apps du Store.

use crate::catalog::App;
use std::path::{Path, PathBuf};
use windows::{
    Management::Deployment::{DeploymentOptions, PackageManager},
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, ERROR_CANCELLED, GetLastError},
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW},
        System::Console::{ATTACH_PARENT_PROCESS, AttachConsole},
        System::Threading::{CreateMutexW, GetExitCodeProcess, INFINITE, WaitForSingleObject},
        UI::{
            Shell::{
                ASSOCF_NONE, ASSOCSTR, ASSOCSTR_APPID, ASSOCSTR_PROGID, AssocQueryStringW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHCNE_ASSOCCHANGED,
                SHCNF_IDLIST, SHChangeNotify, SHELLEXECUTEINFOW, ShellExecuteExW, ShellExecuteW,
            },
            WindowsAndMessaging::{FindWindowW, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow},
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

fn expand(path: &str) -> Option<PathBuf> {
    let Some((var, tail)) = path.strip_prefix('%').and_then(|r| r.split_once('%')) else { return Some(path.into()) };
    Some(PathBuf::from(std::env::var_os(var)?).join(tail.trim_start_matches('\\')))
}

/// Exécutable de l'app, si elle est installée.
pub fn locate(app: &App) -> Option<PathBuf> {
    let usual = app.exes.iter().filter_map(|p| expand(p)).find(|p| p.is_file());
    usual.or_else(|| {
        let names: Vec<_> = app.exes.iter().filter_map(|p| Path::new(p).file_name()).collect();
        let key = |base: &str| format!(r"{base}\Microsoft\Windows\CurrentVersion\Uninstall\{}", app.uninstall);
        [(CURRENT_USER, "Software"), (LOCAL_MACHINE, "SOFTWARE"), (LOCAL_MACHINE, r"SOFTWARE\WOW6432Node")]
            .into_iter()
            .filter(|_| !app.uninstall.is_empty())
            .filter_map(|(root, base)| root.open(key(base)).ok()?.get_string("InstallLocation").ok())
            .flat_map(|dir| names.iter().map(move |n| Path::new(dir.trim_matches('"')).join(n)).collect::<Vec<_>>())
            .find(|p| p.is_file())
    })
}

/// Version inscrite dans l'exécutable : celle du registre est fausse quand l'app s'est mise à jour seule.
pub fn file_version(path: &Path) -> Option<String> {
    let name = HSTRING::from(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(&name, None);
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&name, None, size, data.as_mut_ptr().cast()).ok()?;
        let (mut info, mut len) = (std::ptr::null_mut(), 0);
        if !VerQueryValueW(data.as_ptr().cast(), w!("\\"), &mut info, &mut len).as_bool() || info.is_null() {
            return None;
        }
        let v = info.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        Some(format!("{}.{}.{}", v.dwFileVersionMS >> 16, v.dwFileVersionMS & 0xffff, v.dwFileVersionLS >> 16))
    }
}

/// Type (ProgID) que Windows ouvre pour une extension ou un protocole.
pub fn default_app(what: &str) -> String {
    association(what, ASSOCSTR_PROGID)
}

/// Vrai si le type est encore ouvert par une app de Microsoft, ou par rien. Une app que
/// l'utilisateur a choisie lui-même (VLC, IrfanView…) n'est pas à remplacer.
pub fn opened_by_windows(what: &str) -> bool {
    const LEGACY: [&str; 13] = [
        "pbrush", "jpegfile", "pjpegfile", "pngfile", "giffile", "icofile", "wdpfile", "svgfile", "ddsfile", "rlefile", "unknown", "paint.picture", "tifimage.document",
    ];
    let id = default_app(what).to_lowercase();
    if id.starts_with("appx") {
        return association(what, ASSOCSTR_APPID).starts_with("Microsoft.");
    }
    id.is_empty() || id.starts_with("wmp11.") || id.starts_with("photoviewer.") || LEGACY.contains(&id.as_str())
}

fn association(what: &str, kind: ASSOCSTR) -> String {
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let found = unsafe {
        AssocQueryStringW(ASSOCF_NONE, kind, &HSTRING::from(what), PCWSTR::null(), Some(PWSTR(buf.as_mut_ptr())), &mut len)
    };
    if found.is_err() {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(0)])
}

pub fn open(target: &str, args: &str) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), &HSTRING::from(args), None, SW_SHOWNORMAL) };
}

/// Faux si Rustine est déjà ouverte : sa fenêtre passe alors devant.
pub fn claim_instance() -> bool {
    unsafe {
        // La poignée vit aussi longtemps que le programme.
        let first = CreateMutexW(None, false, w!("Rustine.Instance")).is_ok() && GetLastError() != ERROR_ALREADY_EXISTS;
        if !first && let Ok(window) = FindWindowW(None, w!("Rustine")) {
            let _ = ShowWindow(window, SW_RESTORE);
            let _ = SetForegroundWindow(window);
        }
        first
    }
}

/// Permet à la ligne de commande d'écrire dans le terminal qui l'a lancée.
pub fn attach_console() {
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// Prévient l'Explorateur que des associations ont changé.
pub fn refresh_shell() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Lance un installateur (Windows demande l'autorisation s'il en faut une) et attend sa fin.
pub fn run(path: &Path, args: &str) -> Result<(), String> {
    let (file, args) = (HSTRING::from(path), HSTRING::from(args));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info).map_err(|e| match e.code() == ERROR_CANCELLED.to_hresult() {
            true => "autorisation refusée".to_owned(),
            false => format!("lancement impossible : {}", e.message()),
        })?;
        if info.hProcess.is_invalid() {
            return Err("installateur introuvable après son lancement".into());
        }
        let mut code = 1;
        WaitForSingleObject(info.hProcess, INFINITE);
        let read = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        read.map_err(|e| e.message())?;
        // 3010 et 1641 : réussi, un redémarrage terminera.
        if matches!(code, 0 | 3010 | 1641) { Ok(()) } else { Err(format!("l'installateur a échoué (code {code})")) }
    }
}

fn packages(manager: &PackageManager, family: &str) -> windows::core::Result<Vec<HSTRING>> {
    let found = manager.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(family))?;
    found.into_iter().map(|p| p.Id()?.FullName()).collect()
}

pub fn has_package(family: &str) -> bool {
    PackageManager::new().and_then(|m| packages(&m, family)).is_ok_and(|p| !p.is_empty())
}

/// Désinstalle une app du Store pour l'utilisateur courant.
pub fn remove_package(family: &str) -> Result<(), String> {
    let work = || -> windows::core::Result<()> {
        let manager = PackageManager::new()?;
        for name in packages(&manager, family)? {
            manager.RemovePackageAsync(&name)?.join()?.ExtendedErrorCode()?.ok()?;
        }
        Ok(())
    };
    work().map_err(|e| format!("Windows a refusé : {}", e.message()))
}

/// Remet une app du Store : depuis la copie que Windows garde, sinon par sa page du Store.
/// Faux si l'utilisateur doit encore cliquer sur « Obtenir ».
pub fn restore_package(family: &str) -> bool {
    if has_package(family) {
        return true;
    }
    let work = || -> windows::core::Result<()> {
        let manager = PackageManager::new()?;
        manager
            .RegisterPackageByFamilyNameAndOptionalPackagesAsync(&HSTRING::from(family), None, DeploymentOptions::None, None, None)?
            .join()?
            .ExtendedErrorCode()?
            .ok()
    };
    if work().is_ok() && has_package(family) {
        return true;
    }
    open(&format!("ms-windows-store://pdp/?PFN={family}"), "");
    false
}

/// Le Bloc-notes garde ici ses onglets, dont les textes jamais enregistrés.
pub fn notepad_has_tabs() -> bool {
    let dir = expand(r"%LOCALAPPDATA%\Packages\Microsoft.WindowsNotepad_8wekyb3d8bbwe\LocalState\TabState");
    dir.and_then(|d| std::fs::read_dir(d).ok()).is_some_and(|mut d| d.next().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions_and_associations_of_windows() {
        let notepad = expand(r"%SystemRoot%\System32\notepad.exe").unwrap();
        assert!(file_version(&notepad).is_some());
        assert!(file_version(Path::new(r"C:\absent.exe")).is_none());
        assert!(!default_app(".exe").is_empty());
        assert!(!default_app(".rustine-inconnu").contains("Rust"));
        assert!(!has_package("Inconnue.App_8wekyb3d8bbwe"));
    }

    #[test]
    fn waits_for_programs_and_reports_their_failure() {
        let cmd = expand(r"%SystemRoot%\System32\cmd.exe").unwrap();
        assert!(run(&cmd, "/c exit 0").is_ok());
        assert!(run(&cmd, "/c exit 5").unwrap_err().contains('5'));
        assert!(run(Path::new(r"C:\absent.exe"), "").is_err());
    }
}
