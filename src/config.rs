//! Modèle de données : la liste des applications, leur enregistrement,
//! et la génération des fichiers lus par GNOME (autostart) et par l'extension.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Comment la fenêtre doit apparaître au démarrage.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Normal,
    Agrandi,
    PleinEcran,
    Reduit,
    ZoneNotification,
}

impl Mode {
    pub const TOUS: [Mode; 5] = [
        Mode::Normal,
        Mode::Agrandi,
        Mode::PleinEcran,
        Mode::Reduit,
        Mode::ZoneNotification,
    ];

    pub fn libelle(self) -> &'static str {
        match self {
            Mode::Normal => "Normal",
            Mode::Agrandi => "Agrandi",
            Mode::PleinEcran => "Plein écran",
            Mode::Reduit => "Réduit",
            Mode::ZoneNotification => "Zone de notification",
        }
    }

    pub fn index(self) -> u32 {
        Mode::TOUS.iter().position(|m| *m == self).unwrap_or(0) as u32
    }

    pub fn depuis_index(i: u32) -> Mode {
        Mode::TOUS.get(i as usize).copied().unwrap_or_default()
    }

    /// Modes que seule l'extension GNOME Shell peut appliquer (Wayland interdit
    /// à une application de manipuler la fenêtre d'une autre).
    pub fn demande_extension(self) -> bool {
        matches!(self, Mode::Agrandi | Mode::PleinEcran | Mode::Reduit)
    }
}

/// Une application lancée à l'ouverture de session.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entree {
    /// Identifiant du lanceur, ex. « org.signal.Signal.desktop ».
    pub id: String,
    pub nom: String,
    /// Commande de lancement, sans les codes %U, @@ etc.
    pub commande: String,
    #[serde(default)]
    pub icone: Option<String>,
    /// Classe de fenêtre déclarée par le lanceur (StartupWMClass), si connue.
    #[serde(default)]
    pub wm_class: Option<String>,
    #[serde(default)]
    pub mode: Mode,
    /// Attente avant le lancement, en secondes.
    #[serde(default)]
    pub delai: u32,
    #[serde(default = "vrai")]
    pub actif: bool,
    /// Option propre à l'application pour démarrer dans la zone de notification.
    #[serde(default)]
    pub option_notification: String,
}

fn vrai() -> bool {
    true
}

impl Entree {
    /// Arguments complets à exécuter, option de zone de notification comprise.
    pub fn arguments(&self) -> Result<Vec<String>, String> {
        let mut args = shell_words::split(&self.commande)
            .map_err(|e| format!("commande illisible : {e}"))?;
        if self.mode == Mode::ZoneNotification && !self.option_notification.trim().is_empty() {
            let opts = shell_words::split(&self.option_notification)
                .map_err(|e| format!("option illisible : {e}"))?;
            args.extend(opts);
        }
        if args.is_empty() {
            return Err("commande vide".into());
        }
        Ok(args)
    }

    fn nom_fichier_autostart(&self) -> String {
        let base = self.id.strip_suffix(".desktop").unwrap_or(&self.id);
        let propre: String = base
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
            .collect();
        format!("{PREFIXE_AUTOSTART}{propre}.desktop")
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Config {
    #[serde(default)]
    pub entrees: Vec<Entree>,
}

pub const PREFIXE_AUTOSTART: &str = "demarreur-";

/// Emplacements des fichiers (modifiables pour les tests).
#[derive(Clone, Debug)]
pub struct Chemins {
    pub dossier_config: PathBuf,
    pub dossier_autostart: PathBuf,
}

impl Chemins {
    pub fn systeme() -> Self {
        let conf = gtk::glib::user_config_dir();
        Chemins {
            dossier_config: conf.join("demarreur"),
            dossier_autostart: conf.join("autostart"),
        }
    }
    pub fn fichier_config(&self) -> PathBuf {
        self.dossier_config.join("config.json")
    }
    pub fn fichier_regles(&self) -> PathBuf {
        self.dossier_config.join("regles.json")
    }
}

impl Config {
    pub fn charger(ch: &Chemins) -> Config {
        match fs::read_to_string(ch.fichier_config()) {
            Ok(txt) => serde_json::from_str(&txt).unwrap_or_else(|e| {
                eprintln!("demarreur : config.json illisible ({e}), sauvegarde et repart de zéro");
                let _ = fs::copy(ch.fichier_config(), ch.dossier_config.join("config.json.illisible"));
                Config::default()
            }),
            Err(_) => Config::default(),
        }
    }

    /// Enregistre la configuration puis régénère les fichiers dérivés.
    pub fn enregistrer(&self, ch: &Chemins, exe: &Path) -> io::Result<()> {
        fs::create_dir_all(&ch.dossier_config)?;
        ecrire_atomique(&ch.fichier_config(), &serde_json::to_string_pretty(self)?)?;
        ecrire_atomique(&ch.fichier_regles(), &self.regles_json())?;
        self.synchroniser_autostart(ch, exe)
    }

    /// Règles lues par l'extension GNOME Shell.
    pub fn regles_json(&self) -> String {
        let regles: Vec<serde_json::Value> = self
            .entrees
            .iter()
            .filter(|e| e.actif && e.mode.demande_extension())
            .map(|e| {
                serde_json::json!({
                    "id": e.id,
                    "wm_class": e.wm_class,
                    "mode": e.mode,
                    // l'extension n'agit que pendant ce laps de temps après l'ouverture de session
                    "limite_secondes": e.delai + 90,
                })
            })
            .collect();
        serde_json::to_string_pretty(&serde_json::json!({ "version": 1, "regles": regles })).unwrap()
    }

    /// Crée un fichier ~/.config/autostart/demarreur-*.desktop par application active
    /// et supprime ceux qui ne correspondent plus à rien.
    pub fn synchroniser_autostart(&self, ch: &Chemins, exe: &Path) -> io::Result<()> {
        fs::create_dir_all(&ch.dossier_autostart)?;
        let mut voulus = Vec::new();
        for e in self.entrees.iter().filter(|e| e.actif) {
            let nom = e.nom_fichier_autostart();
            ecrire_atomique(&ch.dossier_autostart.join(&nom), &fichier_desktop(e, exe))?;
            voulus.push(nom);
        }
        for f in fs::read_dir(&ch.dossier_autostart)?.flatten() {
            let nom = f.file_name().to_string_lossy().into_owned();
            if nom.starts_with(PREFIXE_AUTOSTART) && nom.ends_with(".desktop") && !voulus.contains(&nom) {
                fs::remove_file(f.path())?;
            }
        }
        Ok(())
    }
}

fn ecrire_atomique(chemin: &Path, contenu: &str) -> io::Result<()> {
    let tmp = chemin.with_extension("tmp");
    fs::write(&tmp, contenu)?;
    fs::rename(tmp, chemin)
}

/// Contenu du lanceur de démarrage : il rappelle Démarreur avec --lancer,
/// qui attend le délai puis lance l'application avec les bonnes options.
pub fn fichier_desktop(e: &Entree, exe: &Path) -> String {
    let mut s = String::new();
    s.push_str("[Desktop Entry]\nType=Application\n");
    s.push_str(&format!("Name={}\n", valeur_desktop(&e.nom)));
    s.push_str(&format!("Comment=Lancé par Démarreur ({})\n", e.mode.libelle()));
    s.push_str(&format!(
        "Exec={} --lancer {}\n",
        argument_exec(&exe.to_string_lossy()),
        argument_exec(&e.id)
    ));
    if let Some(i) = &e.icone {
        // une icône « GIcon » sérialisée peut être longue : on ne garde que les noms simples ou chemins
        if !i.contains(' ') {
            s.push_str(&format!("Icon={}\n", valeur_desktop(i)));
        }
    }
    s.push_str("Terminal=false\nX-GNOME-Autostart-enabled=true\nX-Demarreur=true\n");
    s
}

/// Échappement d'une valeur de chaîne dans un fichier .desktop.
fn valeur_desktop(v: &str) -> String {
    v.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t").replace('\r', "\\r")
}

/// Un argument de la clé Exec, entre guillemets si besoin (spécification Desktop Entry).
fn argument_exec(a: &str) -> String {
    let besoin = a.is_empty()
        || a.chars().any(|c| " \t\n\"'\\><~|&;$*?#()`=%".contains(c));
    if !besoin {
        return valeur_desktop(a);
    }
    let mut out = String::from("\"");
    for c in a.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    // la valeur entière passe ensuite par l'échappement des chaînes
    valeur_desktop(&out)
}

/// Nettoie la ligne Exec d'un lanceur : retire les codes %f, %U…, et les
/// marqueurs de transfert de fichiers de Flatpak (@@u … @@).
pub fn nettoyer_exec(ligne: &str) -> String {
    let mots = shell_words::split(ligne).unwrap_or_else(|_| {
        ligne.split_whitespace().map(String::from).collect()
    });
    let mut garde = Vec::new();
    for m in mots {
        if matches!(m.as_str(), "@@" | "@@u" | "@@f" | "--file-forwarding") {
            continue;
        }
        if m.len() == 2 && m.starts_with('%') && "fFuUdDnNickvm".contains(&m[1..]) {
            continue;
        }
        garde.push(m.replace("%%", "%"));
    }
    // « -- » ne servait qu'à séparer le fichier à ouvrir (%u) : sans lui, il gênerait l'ajout d'options
    if garde.last().is_some_and(|m| m == "--") {
        garde.pop();
    }
    garde.iter().map(|m| citer(m)).collect::<Vec<_>>().join(" ")
}

/// Met un mot entre apostrophes seulement s'il contient des caractères spéciaux pour le shell.
fn citer(m: &str) -> String {
    let sur = |c: char| c.is_ascii_alphanumeric() || "_-./=:,@%+".contains(c);
    if !m.is_empty() && m.chars().all(sur) {
        m.to_string()
    } else {
        format!("'{}'", m.replace('\'', "'\\''"))
    }
}

/// Options connues pour démarrer directement dans la zone de notification.
pub fn option_notification_connue(id: &str, commande: &str) -> Option<&'static str> {
    let id = id.strip_suffix(".desktop").unwrap_or(id).to_lowercase();
    let exe = shell_words::split(commande)
        .ok()
        .and_then(|a| a.into_iter().find(|m| !m.starts_with('-') && !m.ends_with("flatpak") && m != "run"))
        .map(|m| m.rsplit('/').next().unwrap_or("").to_lowercase())
        .unwrap_or_default();
    const TABLE: &[(&[&str], &str)] = &[
        (&["org.signal.signal", "signal-desktop", "signal"], "--start-in-tray"),
        (&["org.telegram.desktop", "telegram-desktop", "telegramdesktop", "telegram"], "-startintray"),
        (&["com.discordapp.discord", "discord"], "--start-minimized"),
        (&["dev.vencord.vesktop", "vesktop"], "--start-minimized"),
        (&["com.valvesoftware.steam", "steam"], "-silent"),
        (&["com.nextcloud.desktopclient.nextcloud", "nextcloud"], "--background"),
    ];
    TABLE
        .iter()
        .find(|(noms, _)| noms.contains(&id.as_str()) || noms.contains(&exe.as_str()))
        .map(|(_, opt)| *opt)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entree(mode: Mode) -> Entree {
        Entree {
            id: "org.signal.Signal.desktop".into(),
            nom: "Signal".into(),
            commande: "/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=signal-desktop org.signal.Signal".into(),
            icone: Some("org.signal.Signal".into()),
            wm_class: Some("Signal".into()),
            mode,
            delai: 8,
            actif: true,
            option_notification: "--start-in-tray".into(),
        }
    }

    #[test]
    fn exec_flatpak_nettoye() {
        let l = "/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=signal-desktop --file-forwarding org.signal.Signal @@u %U @@";
        assert_eq!(
            nettoyer_exec(l),
            "/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=signal-desktop org.signal.Signal"
        );
    }

    #[test]
    fn exec_codes_retires_et_guillemets_gardes() {
        assert_eq!(nettoyer_exec("discord %U"), "discord");
        assert_eq!(nettoyer_exec("telegram-desktop -- %u"), "telegram-desktop");
        assert_eq!(nettoyer_exec("\"/opt/Mon Appli/run\" --x %f"), "'/opt/Mon Appli/run' --x");
        assert_eq!(nettoyer_exec("app --taux=50%%"), "app --taux=50%");
        let l = nettoyer_exec("app \"l'été\" %u");
        assert_eq!(shell_words::split(&l).unwrap(), vec!["app", "l'été"]);
    }

    #[test]
    fn option_ajoutee_seulement_en_zone_de_notification() {
        assert!(!entree(Mode::Normal).arguments().unwrap().contains(&"--start-in-tray".to_string()));
        assert_eq!(entree(Mode::ZoneNotification).arguments().unwrap().last().unwrap(), "--start-in-tray");
    }

    #[test]
    fn options_connues() {
        assert_eq!(option_notification_connue("org.signal.Signal.desktop", ""), Some("--start-in-tray"));
        assert_eq!(option_notification_connue("org.telegram.desktop.desktop", ""), Some("-startintray"));
        assert_eq!(option_notification_connue("discord.desktop", "/usr/bin/discord"), Some("--start-minimized"));
        assert_eq!(option_notification_connue("x.desktop", "/usr/bin/flatpak run --branch=stable com.discordapp.Discord"), Some("--start-minimized"));
        assert_eq!(option_notification_connue("org.gnome.Nautilus.desktop", "nautilus"), None);
    }

    #[test]
    fn fichier_desktop_correct() {
        let d = fichier_desktop(&entree(Mode::Reduit), Path::new("/home/a/.local/bin/demarreur"));
        assert!(d.contains("Exec=/home/a/.local/bin/demarreur --lancer org.signal.Signal.desktop\n"));
        assert!(d.contains("Comment=Lancé par Démarreur (Réduit)"));
        let d2 = fichier_desktop(&entree(Mode::Normal), Path::new("/home/a b/demarreur"));
        assert!(d2.contains("Exec=\"/home/a b/demarreur\" --lancer"));
    }

    #[test]
    fn regles_seulement_pour_modes_extension() {
        let mut c = Config { entrees: vec![entree(Mode::Reduit), entree(Mode::ZoneNotification)] };
        c.entrees[1].id = "autre.desktop".into();
        let v: serde_json::Value = serde_json::from_str(&c.regles_json()).unwrap();
        let r = v["regles"].as_array().unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["mode"], "reduit");
        assert_eq!(r[0]["limite_secondes"], 98);
    }

    #[test]
    fn synchronisation_cree_et_supprime() {
        let base = std::env::temp_dir().join(format!("demarreur-test-{}", std::process::id()));
        let ch = Chemins { dossier_config: base.join("conf"), dossier_autostart: base.join("autostart") };
        fs::create_dir_all(&ch.dossier_autostart).unwrap();
        fs::write(ch.dossier_autostart.join("demarreur-ancien.desktop"), "x").unwrap();
        fs::write(ch.dossier_autostart.join("autre-appli.desktop"), "x").unwrap();
        let mut c = Config { entrees: vec![entree(Mode::Normal)] };
        c.enregistrer(&ch, Path::new("/bin/demarreur")).unwrap();
        assert!(ch.dossier_autostart.join("demarreur-org.signal.Signal.desktop").exists());
        assert!(!ch.dossier_autostart.join("demarreur-ancien.desktop").exists());
        assert!(ch.dossier_autostart.join("autre-appli.desktop").exists(), "ne touche pas aux autres lanceurs");
        c.entrees[0].actif = false;
        c.enregistrer(&ch, Path::new("/bin/demarreur")).unwrap();
        assert!(!ch.dossier_autostart.join("demarreur-org.signal.Signal.desktop").exists());
        assert_eq!(Config::charger(&ch), c);
        fs::remove_dir_all(base).unwrap();
    }
}
