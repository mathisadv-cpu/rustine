//! Versions publiées sur GitHub : consultation, puis téléchargement vérifié.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::Duration,
};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

const MAX_SIZE: u64 = 500 << 20;
const FILE_SHARE_READ: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Release {
    pub version: String,
    name: String,
    url: String,
    size: u64,
    sha256: String,
}

#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    /// « sha256:… », calculé par GitHub.
    digest: Option<String>,
}

pub fn parse(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

pub fn newer(candidate: &str, current: &str) -> bool {
    matches!((parse(candidate), parse(current)), (Some(a), Some(b)) if a > b)
}

fn agent() -> ureq::Agent {
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(1800)))
        .build()
        .into()
}

fn explain(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(404) => "aucune version publiée".into(),
        ureq::Error::StatusCode(403 | 429) => "GitHub limite les demandes, réessayez dans une heure".into(),
        ureq::Error::StatusCode(c) => format!("réponse {c} de GitHub"),
        _ => "connexion à GitHub impossible".into(),
    }
}

/// Dernière version publiée, avec l'installateur dont le nom commence et finit comme `asset`.
pub fn latest(repo: &str, asset: (&str, &str)) -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let mut request = agent().get(&url).header("User-Agent", "rustine");
    // Les machines d'essai partagent leur adresse, donc la limite de GitHub.
    if let Ok(token) = std::env::var("RUSTINE_JETON") {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    let body = request
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(8 << 20).read_to_vec())
        .map_err(explain)?;
    choose(repo, asset, serde_json::from_slice(&body).map_err(|_| "réponse de GitHub illisible")?)
}

/// Comme `latest`, mais garde la réponse 30 minutes : GitHub n'accepte que 60 demandes par heure.
/// Pour l'affichage seulement. Une installation redemande toujours à GitHub, car un autre
/// programme pourrait modifier ce fichier.
pub fn latest_shown(repo: &str, asset: (&str, &str), force: bool) -> Result<Release, String> {
    let path = data_dir().join("versions").join(format!("{}.json", repo.replace('/', "_")));
    let kept = || serde_json::from_slice::<Release>(&fs::read(&path).ok()?).ok();
    let age = fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    if !force && age.is_some_and(|a| a < Duration::from_secs(1800)) && let Some(release) = kept() {
        return Ok(release);
    }
    match latest(repo, asset) {
        Ok(release) => {
            _ = fs::create_dir_all(data_dir().join("versions"));
            _ = serde_json::to_vec(&release).map(|json| fs::write(&path, json));
            Ok(release)
        }
        Err(e) => kept().ok_or(e),
    }
}

fn choose(repo: &str, (start, end): (&str, &str), answer: Answer) -> Result<Release, String> {
    let a = answer
        .assets
        .into_iter()
        .find(|a| a.name.starts_with(start) && a.name.ends_with(end))
        .ok_or("installateur absent de la dernière version")?;
    if !a.browser_download_url.starts_with(&format!("https://github.com/{repo}/releases/download/")) {
        return Err("adresse de téléchargement inattendue".into());
    }
    let sha256 = a.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).ok_or("empreinte absente")?.to_owned();
    let version = answer.tag_name.trim_start_matches('v').to_owned();
    Ok(Release { version, name: a.name, url: a.browser_download_url, size: a.size, sha256 })
}

/// Installateur vérifié. Tant qu'il existe, aucun programme ne peut modifier le fichier.
pub struct Installer {
    pub path: PathBuf,
    lock: Option<File>,
}

impl Drop for Installer {
    fn drop(&mut self) {
        self.lock = None;
        if let Some(dir) = self.path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

pub fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Rustine")
}

pub fn download(release: &Release, progress: impl Fn(f32)) -> Result<Installer, String> {
    // Un dossier neuf à chaque fois : l'installateur ne doit y trouver aucune DLL déposée par un autre.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = data_dir().join("telechargements").join(format!("{stamp:x}-{}", &release.sha256[..release.sha256.len().min(8)]));
    fs::create_dir_all(&dir).map_err(|e| format!("dossier de téléchargement : {e}"))?;
    let name = Path::new(&release.name).file_name().ok_or("nom de fichier invalide")?;
    let mut installer = Installer { path: dir.join(name), lock: None };

    let mut response = agent().get(&release.url).header("User-Agent", "rustine").call().map_err(explain)?;
    let mut body = response.body_mut().with_config().limit(MAX_SIZE).reader();
    let mut file = File::create(&installer.path).map_err(|e| e.to_string())?;
    let mut buf = vec![0; 128 << 10];
    let (mut done, mut shown) = (0u64, -1f32);
    loop {
        let n = body.read(&mut buf).map_err(|_| "téléchargement interrompu")?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("écriture impossible : {e}"))?;
        done += n as u64;
        let ratio = (done as f32 / release.size.max(1) as f32).min(1.0);
        if ratio - shown >= 0.01 {
            shown = ratio;
            progress(ratio);
        }
    }
    drop(file);

    // On relit le fichier par la poignée qui le verrouille : ce qui est vérifié est ce qui sera lancé.
    let mut lock = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&installer.path)
        .map_err(|e| format!("installateur bloqué, peut-être par l'antivirus : {e}"))?;
    let mut hash = Sha256::new();
    loop {
        let n = lock.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    let found: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if !found.eq_ignore_ascii_case(&release.sha256) {
        return Err("le fichier téléchargé est abîmé".into());
    }
    installer.lock = Some(lock);
    Ok(installer)
}

/// Efface ce qu'une session interrompue aurait laissé.
pub fn clean() {
    let _ = fs::remove_dir_all(data_dir().join("telechargements"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(url: &str, digest: Option<&str>) -> Answer {
        let asset = |name: &str| Asset {
            name: name.into(),
            browser_download_url: url.into(),
            size: 3,
            digest: digest.map(Into::into),
        };
        Answer { tag_name: "v1.2.3".into(), assets: vec![asset("App.apk"), asset("App-1.2.3-setup.exe")] }
    }

    #[test]
    fn compares_versions_as_numbers() {
        assert!(newer("v1.10.0", "1.9.3"));
        assert!(!newer("1.1.0", "1.1.0"));
        assert!(!newer("v2.0.0-beta", "1.0.0"));
    }

    #[test]
    fn keeps_only_verified_files_of_the_right_repository() {
        let good = "https://github.com/a/b/releases/download/v1/x.exe";
        let r = choose("a/b", ("App-", "-setup.exe"), answer(good, Some("sha256:abc"))).unwrap();
        assert_eq!((r.version.as_str(), r.name.as_str()), ("1.2.3", "App-1.2.3-setup.exe"));
        assert!(choose("a/b", ("App-", "-setup.exe"), answer(good, None)).is_err());
        assert!(choose("a/b", ("Autre", ".exe"), answer(good, Some("sha256:abc"))).is_err());
        assert!(choose("a/c", ("App-", "-setup.exe"), answer(good, Some("sha256:abc"))).is_err());
    }

    /// Demande Internet : `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn every_app_of_the_catalog_has_an_installer() {
        let missing: Vec<_> = std::thread::scope(|s| {
            let all: Vec<_> = crate::catalog::APPS.iter().map(|a| (a.id, s.spawn(|| latest(a.repo, a.asset)))).collect();
            all.into_iter().filter_map(|(id, t)| t.join().unwrap().err().map(|e| (id, e))).collect()
        });
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    #[ignore]
    fn download_is_verified_locked_and_cleaned() {
        let app = crate::catalog::find("diapason").unwrap();
        let mut release = latest(app.repo, app.asset).unwrap();
        let file = download(&release, |_| {}).unwrap();
        assert!(OpenOptions::new().write(true).open(&file.path).is_err());
        let dir = file.path.parent().unwrap().to_owned();
        drop(file);
        assert!(!dir.exists());
        release.sha256 = "0".repeat(64);
        assert!(download(&release, |_| {}).is_err());
    }
}
