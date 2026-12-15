//! Mise à jour depuis les Releases GitHub du dépôt ankister/demarreur.
//!
//! Chaque étiquette `vX.Y.Z` déclenche sur GitHub Actions (Fedora) la publication d'une
//! Release contenant le programme compilé (`…-fedora-<arch>.tar.gz`), un paquet RPM et
//! `SHA256SUMS`. Selon la façon dont Démarreur est installé :
//! - paquet RPM (programme dans /usr) : le nouveau RPM est installé avec `pkexec dnf` ;
//! - installation utilisateur (~/.local/bin) : l'archive compilée est installée par son
//!   `installer.sh --mise-a-jour` ; si le programme ne démarre pas sur ce système (Fedora trop
//!   ancien) ou si l'archive manque, les sources de la version sont compilées ici avec `cargo`.
//!
//! Les fonctions de ce module sont bloquantes : l'interface les appelle dans un fil séparé.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const DEPOT: &str = "ankister/demarreur";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Une version publiée sur GitHub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publication {
    /// Étiquette telle que sur GitHub (`v1.2.0`).
    pub etiquette: String,
    pub version: (u64, u64, u64),
    /// Fichiers joints à la Release : (nom, adresse de téléchargement).
    pub fichiers: Vec<(String, String)>,
}

impl Publication {
    pub fn texte(&self) -> String {
        let (a, b, c) = self.version;
        format!("{a}.{b}.{c}")
    }

    fn fichier(&self, filtre: impl Fn(&str) -> bool) -> Option<&(String, String)> {
        self.fichiers.iter().find(|(nom, _)| filtre(nom))
    }

    /// Archive du programme compilé pour cette architecture.
    pub fn archive(&self) -> Option<&(String, String)> {
        let fin = format!("-fedora-{}.tar.gz", std::env::consts::ARCH);
        self.fichier(|n| n.ends_with(&fin))
    }

    pub fn rpm(&self) -> Option<&(String, String)> {
        let fin = format!(".{}.rpm", std::env::consts::ARCH);
        self.fichier(|n| n.ends_with(&fin))
    }

    fn sommes(&self) -> Option<&(String, String)> {
        self.fichier(|n| n == "SHA256SUMS")
    }
}

/// Comment ce Démarreur-ci est installé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installation {
    /// Paquet RPM : programme dans /usr.
    Systeme,
    /// installer.sh : programme dans ~/.local/bin (ou lancé depuis les sources).
    Utilisateur,
}

pub fn installation() -> Installation {
    match std::env::current_exe() {
        Ok(p) if p.starts_with("/usr") => Installation::Systeme,
        _ => Installation::Utilisateur,
    }
}

/// `1.2.3` ou `v1.2.3` → (1, 2, 3). Refuse tout le reste (pré-versions comprises),
/// ce qui garantit aussi que l'étiquette est sûre dans une URL et un nom de fichier.
pub fn analyser_version(s: &str) -> Option<(u64, u64, u64)> {
    let s = s.strip_prefix('v').unwrap_or(s);
    let mut parties = s.split('.');
    let mut suivant = || -> Option<u64> {
        let p = parties.next()?;
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) || p.len() > 9 {
            return None;
        }
        p.parse().ok()
    };
    let v = (suivant()?, suivant()?, suivant()?);
    parties.next().is_none().then_some(v)
}

/// Nom de fichier sans danger (pas de `/`, pas de `..`, caractères simples).
fn nom_sur(nom: &str) -> bool {
    !nom.is_empty()
        && !nom.starts_with('.')
        && nom.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
}

/// Plus haute version parmi les Releases renvoyées par l'API GitHub (`/repos/…/releases`).
/// Les brouillons, pré-versions et Releases sans `SHA256SUMS` sont ignorés ; seuls les fichiers téléchargeables depuis
/// ce dépôt, pour cette étiquette, sont gardés.
pub fn plus_recente(json: &str) -> Result<Option<Publication>, String> {
    let valeur: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("réponse de GitHub illisible : {e}"))?;
    let liste = valeur.as_array().ok_or("réponse de GitHub inattendue")?;
    Ok(liste
        .iter()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| {
            let etiquette = r["tag_name"].as_str()?;
            let version = analyser_version(etiquette)?;
            let prefixe = format!("https://github.com/{DEPOT}/releases/download/{etiquette}/");
            let fichiers = r["assets"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|a| {
                    let nom = a["name"].as_str()?;
                    let url = a["browser_download_url"].as_str()?;
                    (nom_sur(nom) && url == format!("{prefixe}{nom}"))
                        .then(|| (nom.to_string(), url.to_string()))
                })
                .collect();
            Some(Publication { etiquette: etiquette.to_string(), version, fichiers })
        })
        // Fichiers pas encore joints (compilation en cours sur GitHub) : on attend.
        .filter(|p| p.sommes().is_some())
        .max_by_key(|p| p.version))
}

fn curl() -> Command {
    let mut c = Command::new("curl");
    c.args(["--silent", "--show-error", "--fail", "--location"])
        .args(["-H", &format!("User-Agent: demarreur/{VERSION}")]);
    c
}

/// Interroge GitHub. `Ok(Some(_))` seulement si une version plus récente existe.
pub fn verifier() -> Result<Option<Publication>, String> {
    let url = format!("https://api.github.com/repos/{DEPOT}/releases?per_page=30");
    let sortie = curl()
        .args(["--max-time", "20", "-H", "Accept: application/vnd.github+json"])
        .arg(&url)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("curl introuvable : {e}"))?;
    if !sortie.status.success() {
        return Err(format!(
            "GitHub injoignable : {}",
            String::from_utf8_lossy(&sortie.stderr).trim()
        ));
    }
    let actuelle = analyser_version(VERSION).unwrap_or((0, 0, 0));
    Ok(plus_recente(&String::from_utf8_lossy(&sortie.stdout))?.filter(|p| p.version > actuelle))
}

/// Dossier de travail : téléchargements, compilation (gardée d'une mise à jour à
/// l'autre pour ne pas recompiler toutes les dépendances), journal.
pub fn dossier_travail() -> PathBuf {
    gtk::glib::user_cache_dir().join("demarreur").join("mise-a-jour")
}

pub fn journal() -> PathBuf {
    dossier_travail().join("journal.txt")
}

fn noter(texte: &str) {
    use std::io::Write;
    let _ = fs::create_dir_all(dossier_travail());
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(journal()) {
        let _ = writeln!(f, "{texte}");
    }
}

/// Chemin donné à `cargo`, `curl`… : ajoute `~/.cargo/bin` (installation par rustup),
/// absent du PATH des applications lancées depuis GNOME.
fn path() -> String {
    let mut p = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".into());
    let cargo = gtk::glib::home_dir().join(".cargo").join("bin");
    if cargo.is_dir() {
        p = format!("{}:{p}", cargo.display());
    }
    p
}

fn executer(cmd: &mut Command, etape: &str) -> Result<(), String> {
    noter(&format!("== {etape}"));
    let log = fs::OpenOptions::new().create(true).append(true).open(journal());
    let (out, err) = match log.and_then(|f| Ok((f.try_clone()?, f))) {
        Ok((a, b)) => (Stdio::from(a), Stdio::from(b)),
        Err(_) => (Stdio::null(), Stdio::null()),
    };
    let statut = cmd
        .env("PATH", path())
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .status()
        .map_err(|e| format!("{etape} : {e}"))?;
    if statut.success() {
        Ok(())
    } else {
        Err(format!("{etape} a échoué (détails dans {})", journal().display()))
    }
}

fn present(prog: &str) -> bool {
    Command::new(prog)
        .arg("--version")
        .env("PATH", path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn telecharger(url: &str, vers: &Path) -> Result<(), String> {
    executer(curl().args(["--max-time", "600", "-o"]).arg(vers).arg(url), "Le téléchargement")
}

/// Télécharge un fichier de la Release et vérifie sa somme SHA-256.
fn telecharger_verifie(p: &Publication, (nom, url): &(String, String)) -> Result<PathBuf, String> {
    let dossier = dossier_travail().join("telechargements");
    let _ = fs::remove_dir_all(&dossier);
    fs::create_dir_all(&dossier).map_err(|e| format!("Dossier {} : {e}", dossier.display()))?;
    let fichier = dossier.join(nom);
    telecharger(url, &fichier)?;
    let (_, url_sommes) = p.sommes().ok_or("la Release ne contient pas SHA256SUMS")?;
    telecharger(url_sommes, &dossier.join("SHA256SUMS"))?;
    executer(
        Command::new("sha256sum").args(["--check", "--ignore-missing", "--strict", "SHA256SUMS"]).current_dir(&dossier),
        "La vérification du fichier téléchargé",
    )?;
    Ok(fichier)
}

fn decompresser(archive: &Path, dossier: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(dossier);
    fs::create_dir_all(dossier).map_err(|e| format!("Dossier {} : {e}", dossier.display()))?;
    executer(
        Command::new("tar")
            .arg("-xzf")
            .arg(archive)
            .arg("-C")
            .arg(dossier)
            .arg("--strip-components=1")
            .arg("--no-same-owner"),
        "La décompression",
    )
}

fn installer_sh(dossier: &Path, etape: &str) -> Result<(), String> {
    let script = fs::read_to_string(dossier.join("installer.sh")).unwrap_or_default();
    if !script.contains("--mise-a-jour") {
        return Err("cette version ne sait pas s'installer automatiquement. Installe-la à la main avec installer.sh.".into());
    }
    executer(
        Command::new("bash")
            .arg("installer.sh")
            .arg("--mise-a-jour")
            .current_dir(dossier)
            .env("CARGO_TARGET_DIR", dossier_travail().join("compilation")),
        etape,
    )
}

/// Installation utilisateur à partir du programme déjà compilé sur GitHub.
fn installer_compile(p: &Publication) -> Result<(), String> {
    let fichier = p.archive().ok_or("pas de programme compilé dans cette Release")?;
    let archive = telecharger_verifie(p, fichier)?;
    let dossier = dossier_travail().join("programme");
    decompresser(&archive, &dossier)?;
    // Compilé sur le Fedora le plus récent : vérifie qu'il démarre ici (bibliothèques).
    executer(Command::new(dossier.join("demarreur")).arg("--version"), "L'essai du programme compilé")?;
    installer_sh(&dossier, "L'installation")
}

/// Installation utilisateur en compilant les sources ici (plusieurs minutes).
fn installer_sources(p: &Publication) -> Result<(), String> {
    for prog in ["cargo", "gcc"] {
        if !present(prog) {
            return Err(format!(
                "« {prog} » est introuvable pour compiler. Installe-le (sudo dnf install cargo rust gcc gtk4-devel libadwaita-devel) puis réessaie."
            ));
        }
    }
    // L'étiquette a été validée par analyser_version : chiffres, points et « v » seulement.
    let url = format!("https://github.com/{DEPOT}/archive/refs/tags/{}.tar.gz", p.etiquette);
    let archive = dossier_travail().join("sources.tar.gz");
    telecharger(&url, &archive)?;
    let dossier = dossier_travail().join("sources");
    decompresser(&archive, &dossier)?;
    installer_sh(&dossier, "La compilation")
}

/// Installation système : nouveau RPM, avec le mot de passe administrateur (pkexec).
fn installer_rpm(p: &Publication) -> Result<(), String> {
    let fichier = p.rpm().ok_or("pas de paquet RPM dans cette Release")?;
    let rpm = telecharger_verifie(p, fichier)?;
    executer(
        Command::new("pkexec").args(["dnf", "install", "-y"]).arg(&rpm),
        "L'installation du paquet",
    )
}

/// Installe la version `p` selon la façon dont Démarreur est installé.
pub fn installer(p: &Publication) -> Result<(), String> {
    let _ = fs::create_dir_all(dossier_travail());
    let _ = fs::write(journal(), format!("Mise à jour {VERSION} → {}\n", p.etiquette));
    for prog in ["curl", "tar", "sha256sum"] {
        if !present(prog) {
            return Err(format!("« {prog} » est introuvable."));
        }
    }
    match installation() {
        Installation::Systeme => installer_rpm(p),
        Installation::Utilisateur => installer_compile(p).or_else(|e| {
            noter(&format!("Programme compilé inutilisable ({e}) : compilation des sources."));
            installer_sources(p)
        }),
    }
}

/// Programme à relancer après la mise à jour.
pub fn programme_installe() -> PathBuf {
    match installation() {
        Installation::Systeme => PathBuf::from("/usr/bin/demarreur"),
        Installation::Utilisateur => gtk::glib::home_dir().join(".local").join("bin").join("demarreur"),
    }
}

/// Relance Démarreur une seconde après la fermeture de celui-ci
/// (une seule instance de l'application peut tourner à la fois).
pub fn relancer() -> io::Result<()> {
    Command::new("sh")
        .arg("-c")
        .arg("sleep 1; exec \"$0\"")
        .arg(programme_installe())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(analyser_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(analyser_version("10.0.12"), Some((10, 0, 12)));
        assert_eq!(analyser_version("v1.2"), None);
        assert_eq!(analyser_version("v1.2.3.4"), None);
        assert_eq!(analyser_version("v1.2.3-beta"), None);
        assert_eq!(analyser_version("v1..3"), None);
        assert_eq!(analyser_version("v1.2.3/../x"), None);
        assert!(analyser_version(VERSION).is_some());
    }

    fn release(tag: &str, extra: &str) -> String {
        let base = format!("https://github.com/{DEPOT}/releases/download/{tag}");
        let arch = std::env::consts::ARCH;
        format!(
            r#"{{"tag_name":"{tag}",{extra}"assets":[
              {{"name":"demarreur-x-fedora-{arch}.tar.gz","browser_download_url":"{base}/demarreur-x-fedora-{arch}.tar.gz"}},
              {{"name":"demarreur-x-1.fc45.{arch}.rpm","browser_download_url":"{base}/demarreur-x-1.fc45.{arch}.rpm"}},
              {{"name":"SHA256SUMS","browser_download_url":"{base}/SHA256SUMS"}},
              {{"name":"pirate.tar.gz","browser_download_url":"https://exemple.org/pirate.tar.gz"}},
              {{"name":"../x","browser_download_url":"{base}/../x"}}
            ]}}"#
        )
    }

    #[test]
    fn choisit_la_plus_haute_release() {
        let json = format!(
            "[{},{},{},{},{}]",
            r#"{"tag_name":"v5.0.0","assets":[]}"#,
            release("v1.10.0", ""),
            release("v1.9.9", ""),
            release("v2.0.0", r#""draft":true,"#),
            release("v3.0.0", r#""prerelease":true,"#)
        );
        let p = plus_recente(&json).unwrap().unwrap();
        assert_eq!(p.etiquette, "v1.10.0");
        assert_eq!(p.texte(), "1.10.0");
        assert_eq!(p.fichiers.len(), 3, "fichiers étrangers ou dangereux écartés");
        assert!(p.archive().is_some());
        assert!(p.rpm().is_some());
        assert!(p.sommes().is_some());
        assert_eq!(plus_recente("[]").unwrap(), None);
        assert!(plus_recente(r#"{"message":"Not Found"}"#).is_err());
    }
}
