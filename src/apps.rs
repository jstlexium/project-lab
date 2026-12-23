//! Applications proposées : versions publiées sur GitHub, installation, lancement.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

pub struct App {
    pub name: &'static str,
    pub tagline: &'static str,
    pub description: &'static str,
    /// Dépôt GitHub dont les releases contiennent `asset`.
    pub repo: &'static str,
    pub asset: &'static str,
    /// `AppId` de l'installateur Inno Setup.
    pub id: &'static str,
    pub exe: &'static str,
}

pub const APPS: [App; 2] = [
    App {
        name: "Track Anything",
        tagline: "Tes stats, tes parties et ta boutique",
        description: "Valorant et Fortnite au même endroit : boutique du jour, carrière, Tracker Live, et les réglages de ton PC.",
        repo: "jstlexium/track-anything",
        asset: "TrackAnything-Setup.exe",
        id: "{6E3B1C52-9A47-4D0B-B8F1-2C7E5D9A4F13}",
        exe: "TrackAnything.exe",
    },
    App {
        name: "Gamarium",
        tagline: "Tous tes jeux PC dans un seul launcher",
        description: "Steam, Epic, Riot, émulateurs et jeux ajoutés à la main, chacun avec sa vraie affiche.",
        repo: HUB.repo,
        asset: "Gamarium-Setup.exe",
        id: "{B7D2A6F4-3C18-4E5B-9A70-51F0C8E2D964}",
        exe: "Gamarium.exe",
    },
];

pub const HUB: App = App {
    name: "Project Lab",
    tagline: "",
    description: "",
    repo: "jstlexium/project-lab",
    asset: "ProjectLab-Setup.exe",
    id: "{E41F9C07-68AD-4B32-8D5E-0A9B73C6F215}",
    exe: "ProjectLab.exe",
};

#[derive(Clone, Deserialize)]
pub struct Release {
    tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    prerelease: bool,
    /// `AAAA-MM-JJThh:mm:ssZ`.
    pub published_at: String,
    assets: Vec<Asset>,
}

#[derive(Clone, Deserialize)]
pub struct Asset {
    name: String,
    pub size: u64,
    /// `sha256:…`, calculé par GitHub à l'envoi du fichier.
    digest: Option<String>,
    browser_download_url: String,
}

impl Release {
    /// `v4.4` et `gamarium-v0.1.0` donnent `4.4` et `0.1.0`.
    pub fn version(&self) -> &str {
        self.tag_name.rsplit('v').next().unwrap_or_default()
    }

    pub fn asset(&self, app: &App) -> Option<&Asset> {
        self.assets.iter().find(|a| a.name == app.asset)
    }
}

pub struct Installed {
    pub version: String,
    dir: PathBuf,
    uninstaller: PathBuf,
}

/// `1.10` est plus récent que `1.9`, `4.4` est égal à `4.4.0`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let parse = |v: &str| {
        let mut parts: Vec<u32> = v.split('.').map(|p| p.parse().unwrap_or(0)).collect();
        while parts.last() == Some(&0) {
            parts.pop();
        }
        parts
    };
    parse(candidate) > parse(current)
}

fn agent(body_timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(!cfg!(debug_assertions))
        .user_agent("project-lab")
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .timeout_recv_body(Some(body_timeout))
        .build()
        .into()
}

fn api() -> String {
    // Serveur de test, ignoré dans la version publiée.
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("PROJECT_LAB_API") {
        return url;
    }
    "https://api.github.com".into()
}

/// Versions publiées d'un dépôt, de la plus récente à la plus ancienne.
pub fn releases(repo: &str) -> Result<Vec<Release>, String> {
    let list: Vec<Release> = agent(Duration::from_secs(20))
        .get(format!("{}/repos/{repo}/releases?per_page=50", api()))
        .call()
        .and_then(|mut response| response.body_mut().read_json())
        .map_err(|e| match e {
            ureq::Error::StatusCode(403 | 429) => {
                "GitHub limite les demandes, réessaie dans une heure".into()
            }
            ureq::Error::StatusCode(code) => format!("GitHub a répondu par une erreur {code}"),
            _ => "GitHub est injoignable, vérifie ta connexion".to_string(),
        })?;
    Ok(list.into_iter().filter(|r| !r.prerelease).collect())
}

pub fn installed(app: &App) -> Option<Installed> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(format!(
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}_is1",
            app.id
        ))
        .ok()?;
    let text = |name| key.get_value::<String, _>(name).ok();
    let dir = PathBuf::from(text("InstallLocation")?);
    // Dossier supprimé à la main : l'application est à réinstaller.
    dir.join(app.exe).is_file().then_some(())?;
    Some(Installed {
        version: text("DisplayVersion")?,
        uninstaller: text("UninstallString")?.trim_matches('"').into(),
        dir,
    })
}

impl Installed {
    pub fn launch(&self, app: &App) -> Result<(), String> {
        start(Command::new(self.dir.join(app.exe)).current_dir(&self.dir))
    }

    /// Le désinstallateur demande lui-même confirmation.
    pub fn uninstall(&self) -> Result<(), String> {
        start(&mut Command::new(&self.uninstaller))
    }
}

fn start(command: &mut Command) -> Result<(), String> {
    command
        .spawn()
        .map(drop)
        .map_err(|e| format!("Lancement impossible : {e}"))
}

/// Télécharge l'installateur et vérifie son empreinte. `progress` reçoit une valeur de 0 à 1.
pub fn download(asset: &Asset, progress: impl FnMut(f32)) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("Project Lab");
    fs::create_dir_all(&dir).map_err(|e| format!("Dossier temporaire : {e}"))?;
    let path = dir.join(&asset.name);
    let response = agent(Duration::from_secs(3600))
        .get(&asset.browser_download_url)
        .call()
        .map_err(|e| format!("Téléchargement impossible : {e}"))?;
    let result = save_verified(response.into_body().into_reader(), asset, &path, progress);
    if result.is_err() {
        let _ = fs::remove_file(&path);
    }
    result.map(|()| path)
}

fn save_verified(
    source: impl Read,
    asset: &Asset,
    path: &Path,
    mut progress: impl FnMut(f32),
) -> Result<(), String> {
    let expected = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or("Empreinte du fichier absente, installation annulée")?;
    let mut source = source.take(asset.size + 1);
    let mut file = fs::File::create(path).map_err(|e| format!("Écriture impossible : {e}"))?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut done = 0;
    loop {
        let n = source
            .read(&mut buffer)
            .map_err(|e| format!("Téléchargement interrompu : {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n])
            .map_err(|e| format!("Écriture impossible : {e}"))?;
        hash.update(&buffer[..n]);
        done += n as u64;
        progress(done as f32 / asset.size as f32);
    }
    if format!("{:x}", hash.finalize()) != expected.to_ascii_lowercase() {
        return Err("Fichier incomplet ou modifié, installation annulée".into());
    }
    Ok(())
}

fn setup(path: &Path) -> Command {
    let mut command = Command::new(path);
    command.args([
        "/VERYSILENT",
        "/SUPPRESSMSGBOXES",
        "/NORESTART",
        "/MERGETASKS=!desktopicon",
    ]);
    command
}

/// Installe et attend la fin.
pub fn install(path: &Path) -> Result<(), String> {
    let status = setup(path)
        .status()
        .map_err(|e| format!("Installation impossible : {e}"))?;
    let _ = fs::remove_file(path);
    match status.code() {
        Some(0) => Ok(()),
        code => Err(format!("L'installation a échoué (code {})", code.unwrap_or(-1))),
    }
}

/// Lance l'installateur du hub, qui le rouvre à la fin : le hub doit se fermer juste après.
pub fn install_hub(path: &Path) -> Result<(), String> {
    start(&mut setup(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("1.10", "1.9"));
        assert!(is_newer("4.4.1", "4.4"));
        assert!(!is_newer("4.4", "4.4.0"));
        assert!(!is_newer("0.1.0", "0.2"));
    }

    #[test]
    fn tag_prefix_is_dropped() {
        let release = |tag: &str| Release {
            tag_name: tag.into(),
            body: None,
            prerelease: false,
            published_at: String::new(),
            assets: Vec::new(),
        };
        assert_eq!(release("v4.4").version(), "4.4");
        assert_eq!(release("gamarium-v0.1.0").version(), "0.1.0");
    }

    #[test]
    fn altered_file_is_refused() {
        let mut asset = Asset {
            name: "x".into(),
            size: 3,
            digest: Some(
                "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
            ),
            browser_download_url: String::new(),
        };
        let path = std::env::temp_dir().join(format!("project-lab-{}", std::process::id()));
        let save = |asset: &Asset, data: &[u8]| save_verified(data, asset, &path, |_| {});
        assert!(save(&asset, b"abc").is_ok());
        assert!(save(&asset, b"abd").is_err());
        assert!(save(&asset, b"abcd").is_err());
        asset.digest = None;
        assert!(save(&asset, b"abc").is_err());
        let _ = fs::remove_file(&path);
    }
}
