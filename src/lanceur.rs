//! Mode « --lancer <id> » : appelé par GNOME à l'ouverture de session.
//! Attend le délai choisi puis lance l'application avec ses options.

use crate::config::{Chemins, Config};
use gtk::glib::ExitCode;
use std::process::{Command, Stdio};
use std::time::Duration;

pub fn lancer(id: &str) -> ExitCode {
    let config = Config::charger(&Chemins::systeme());
    let Some(e) = config.entrees.iter().find(|e| e.id == id) else {
        eprintln!("demarreur : « {id} » n'est pas dans la configuration");
        return ExitCode::FAILURE;
    };
    if !e.actif {
        return ExitCode::SUCCESS;
    }
    let args = match e.arguments() {
        Ok(a) => a,
        Err(err) => {
            eprintln!("demarreur : {} : {err}", e.nom);
            return ExitCode::FAILURE;
        }
    };
    if e.delai > 0 {
        std::thread::sleep(Duration::from_secs(e.delai as u64));
    }
    match Command::new(&args[0])
        .args(&args[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("demarreur : impossible de lancer {} ({}) : {err}", e.nom, args[0]);
            ExitCode::FAILURE
        }
    }
}
