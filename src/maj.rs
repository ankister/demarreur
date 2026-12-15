//! Mise à jour depuis le dépôt GitHub ankister/demarreur.
//!
//! Principe : la dernière étiquette `vX.Y.Z` du dépôt est comparée à la version du programme.
//! Si elle est plus récente, ses sources sont téléchargées, compilées avec `cargo`, puis
//! installées par le script `installer.sh --mise-a-jour` de cette nouvelle version.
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
}

impl Publication {
    pub fn texte(&self) -> String {
        let (a, b, c) = self.version;
        format!("{a}.{b}.{c}")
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

/// Plus haute version parmi les étiquettes renvoyées par l'API GitHub (`/repos/…/tags`).
pub fn plus_recente(json: &str) -> Result<Option<Publication>, String> {
    let valeur: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("réponse de GitHub illisible : {e}"))?;
    let liste = valeur.as_array().ok_or("réponse de GitHub inattendue")?;
    Ok(liste
        .iter()
        .filter_map(|t| t.get("name")?.as_str())
        .filter_map(|nom| {
            Some(Publication { etiquette: nom.to_string(), version: analyser_version(nom)? })
        })
        .max_by_key(|p| p.version))
}

/// Interroge GitHub. `Ok(Some(_))` seulement si une version plus récente existe.
pub fn verifier() -> Result<Option<Publication>, String> {
    let url = format!("https://api.github.com/repos/{DEPOT}/tags?per_page=100");
    let sortie = Command::new("curl")
        .args(["--silent", "--show-error", "--fail", "--location", "--max-time", "20"])
        .args(["-H", "Accept: application/vnd.github+json"])
        .args(["-H", &format!("User-Agent: demarreur/{VERSION}")])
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

/// Dossier de travail : sources téléchargées, compilation (gardée d'une mise à jour à
/// l'autre pour ne pas recompiler toutes les dépendances), journal.
pub fn dossier_travail() -> PathBuf {
    gtk::glib::user_cache_dir().join("demarreur").join("mise-a-jour")
}

pub fn journal() -> PathBuf {
    dossier_travail().join("journal.txt")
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
    let _ = fs::create_dir_all(dossier_travail());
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

/// Vérifie que de quoi compiler est présent, avant de télécharger quoi que ce soit.
pub fn verifier_outils() -> Result<(), String> {
    let present = |prog: &str| {
        Command::new(prog)
            .arg("--version")
            .env("PATH", path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    for prog in ["curl", "tar", "cargo"] {
        if !present(prog) {
            return Err(format!(
                "« {prog} » est introuvable. Installe-le (sudo dnf install cargo rust gcc gtk4-devel libadwaita-devel) puis réessaie."
            ));
        }
    }
    Ok(())
}

/// Télécharge et décompresse les sources ; renvoie le dossier des sources.
pub fn telecharger(p: &Publication) -> Result<PathBuf, String> {
    // L'étiquette a été validée par analyser_version : chiffres, points et « v » seulement.
    let base = dossier_travail();
    let sources = base.join("sources");
    let archive = base.join("sources.tar.gz");
    let _ = fs::remove_dir_all(&sources);
    fs::create_dir_all(&sources).map_err(|e| format!("Dossier {} : {e}", sources.display()))?;
    let _ = fs::write(journal(), format!("Mise à jour {VERSION} → {}\n", p.etiquette));
    let url = format!("https://github.com/{DEPOT}/archive/refs/tags/{}.tar.gz", p.etiquette);
    executer(
        Command::new("curl")
            .args(["--silent", "--show-error", "--fail", "--location", "--max-time", "300", "-o"])
            .arg(&archive)
            .arg(&url),
        "Le téléchargement",
    )?;
    executer(
        Command::new("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&sources)
            .arg("--strip-components=1")
            .arg("--no-same-owner"),
        "La décompression",
    )?;
    let script = fs::read_to_string(sources.join("installer.sh")).unwrap_or_default();
    if !script.contains("--mise-a-jour") {
        return Err(format!(
            "La version {} ne sait pas s'installer automatiquement. Installe-la à la main avec installer.sh.",
            p.texte()
        ));
    }
    Ok(sources)
}

/// Compile et installe la version téléchargée (plusieurs minutes la première fois).
pub fn compiler_et_installer(sources: &Path) -> Result<(), String> {
    executer(
        Command::new("bash")
            .arg("installer.sh")
            .arg("--mise-a-jour")
            .current_dir(sources)
            .env("CARGO_TARGET_DIR", dossier_travail().join("compilation")),
        "La compilation",
    )
}

/// Programme installé par installer.sh, à relancer après la mise à jour.
pub fn programme_installe() -> PathBuf {
    gtk::glib::home_dir().join(".local").join("bin").join("demarreur")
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

    #[test]
    fn choisit_la_plus_haute_etiquette() {
        let json = r#"[{"name":"v1.10.0"},{"name":"essai"},{"name":"v1.9.9"},{"name":"v2.0.0-rc1"}]"#;
        let p = plus_recente(json).unwrap().unwrap();
        assert_eq!(p.etiquette, "v1.10.0");
        assert_eq!(p.texte(), "1.10.0");
        assert_eq!(plus_recente("[]").unwrap(), None);
        assert!(plus_recente(r#"{"message":"Not Found"}"#).is_err());
    }
}
