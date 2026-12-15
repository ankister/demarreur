//! Installation et état de l'extension GNOME Shell compagnon.

use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use std::fs;
use std::io;
use std::path::PathBuf;

pub const UUID: &str = "demarreur@antoine.fr";
const METADATA: &str = include_str!("../extension/metadata.json");
const SCRIPT: &str = include_str!("../extension/extension.js");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Etat {
    /// Fichiers absents ou périmés.
    NonInstallee,
    /// Installée, mais GNOME ne l'a pas encore chargée (il faut rouvrir la session).
    EnAttente,
    /// Désactivée dans l'application Extensions, ou extensions utilisateur coupées.
    Desactivee,
    /// GNOME Shell l'a refusée (erreur ou version de GNOME non prévue).
    Erreur,
    Active,
}

fn dossier() -> PathBuf {
    glib::user_data_dir().join("gnome-shell").join("extensions").join(UUID)
}

fn fichiers_a_jour() -> bool {
    let d = dossier();
    fs::read_to_string(d.join("metadata.json")).is_ok_and(|m| m == METADATA)
        && fs::read_to_string(d.join("extension.js")).is_ok_and(|s| s == SCRIPT)
}

fn reglages_shell() -> Option<gio::Settings> {
    let source = gio::SettingsSchemaSource::default()?;
    source.lookup("org.gnome.shell", true)?;
    Some(gio::Settings::new("org.gnome.shell"))
}

/// État d'après GNOME Shell lui-même (D-Bus) : 1 = active.
fn etat_dbus() -> Option<f64> {
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    let rep = bus
        .call_sync(
            Some("org.gnome.Shell"),
            "/org/gnome/Shell",
            "org.gnome.Shell.Extensions",
            "GetExtensionInfo",
            Some(&(UUID,).to_variant()),
            Some(glib::VariantTy::new("(a{sv})").unwrap()),
            gio::DBusCallFlags::NONE,
            2000,
            gio::Cancellable::NONE,
        )
        .ok()?;
    let dict = glib::VariantDict::new(Some(&rep.child_value(0)));
    dict.lookup::<f64>("state").ok().flatten()
}

pub fn etat() -> Etat {
    if !fichiers_a_jour() {
        return Etat::NonInstallee;
    }
    match etat_dbus() {
        Some(1.0) => Etat::Active,
        Some(s) if s == 3.0 || s == 4.0 => Etat::Erreur,
        // inconnue de GNOME Shell (pas encore chargée) ou erreur
        None => Etat::EnAttente,
        Some(_) => {
            let activee = reglages_shell().is_some_and(|r| {
                !r.boolean("disable-user-extensions")
                    && r.strv("enabled-extensions").iter().any(|u| u.as_str() == UUID)
            });
            if activee { Etat::EnAttente } else { Etat::Desactivee }
        }
    }
}

/// Copie les fichiers de l'extension et l'ajoute à la liste des extensions actives.
/// Sous Wayland, GNOME ne la chargera qu'à la prochaine ouverture de session.
pub fn installer() -> io::Result<()> {
    let d = dossier();
    fs::create_dir_all(&d)?;
    fs::write(d.join("metadata.json"), METADATA)?;
    fs::write(d.join("extension.js"), SCRIPT)?;
    activer();
    Ok(())
}

/// Active l'extension dans les réglages de GNOME (et via D-Bus si elle est déjà chargée).
pub fn activer() {
    if let Some(r) = reglages_shell() {
        let mut actives: Vec<String> = r.strv("enabled-extensions").iter().map(|s| s.to_string()).collect();
        if !actives.iter().any(|u| u == UUID) {
            actives.push(UUID.to_string());
            let refs: Vec<&str> = actives.iter().map(String::as_str).collect();
            let _ = r.set_strv("enabled-extensions", refs.as_slice());
        }
        let desactivees: Vec<String> = r
            .strv("disabled-extensions")
            .iter()
            .map(|s| s.to_string())
            .filter(|u| u != UUID)
            .collect();
        let refs: Vec<&str> = desactivees.iter().map(String::as_str).collect();
        let _ = r.set_strv("disabled-extensions", refs.as_slice());
    }
    if let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
        let _ = bus.call_sync(
            Some("org.gnome.Shell"),
            "/org/gnome/Shell",
            "org.gnome.Shell.Extensions",
            "EnableExtension",
            Some(&(UUID,).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            2000,
            gio::Cancellable::NONE,
        );
    }
}
