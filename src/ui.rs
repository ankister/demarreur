//! Interface GTK4 / libadwaita.

use crate::config::{nettoyer_exec, option_notification_connue, Chemins, Config, Entree, Mode};
use crate::extension::{self, Etat};
use crate::maj::{self, Publication};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

const APP_ID: &str = "fr.antoine.Demarreur";

struct Interieur {
    config: RefCell<Config>,
    chemins: Chemins,
    exe: PathBuf,
    fenetre: adw::ApplicationWindow,
    liste: gtk::ListBox,
    pile: gtk::Stack,
    banniere: adw::Banner,
    toasts: adw::ToastOverlay,
    /// Bandeau « nouvelle version disponible » et état de la mise à jour.
    banniere_maj: adw::Banner,
    maj_disponible: RefCell<Option<Publication>>,
    maj_en_cours: Cell<bool>,
}
type Appli = Rc<Interieur>;

pub fn executer() -> glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(|app| {
        if let Some(f) = app.active_window() {
            f.present();
            return;
        }
        construire(app);
    });
    app.run_with_args::<&str>(&[])
}

fn construire(app: &adw::Application) {
    let chemins = Chemins::systeme();
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("demarreur"));

    let fenetre = adw::ApplicationWindow::builder()
        .application(app)
        .title("Démarreur")
        .default_width(640)
        .default_height(720)
        .build();

    let entete = adw::HeaderBar::new();
    let bouton_ajout = gtk::Button::builder()
        .icon_name("list-add-symbolic")
        .tooltip_text("Ajouter une application")
        .build();
    entete.pack_start(&bouton_ajout);

    let menu = gio::Menu::new();
    menu.append(Some("Rechercher les mises à jour"), Some("app.mises-a-jour"));
    menu.append(Some("À propos de Démarreur"), Some("app.a-propos"));
    let bouton_menu = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("Menu principal")
        .menu_model(&menu)
        .primary(true)
        .build();
    entete.pack_end(&bouton_menu);

    let banniere = adw::Banner::new("");
    let banniere_maj = adw::Banner::new("");

    let liste = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    let note = gtk::Label::builder()
        .label("Les réglages s'appliquent à la prochaine ouverture de session.\nLe mode « Zone de notification » utilise l'option de démarrage propre à chaque application.")
        .wrap(true)
        .justify(gtk::Justification::Center)
        .css_classes(["dim-label", "caption"])
        .build();
    let boite = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .margin_top(24)
        .margin_bottom(24)
        .margin_start(12)
        .margin_end(12)
        .build();
    boite.append(&liste);
    boite.append(&note);
    let defilement = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&adw::Clamp::builder().maximum_size(720).child(&boite).build())
        .build();

    let bouton_vide = gtk::Button::builder()
        .label("Ajouter une application")
        .halign(gtk::Align::Center)
        .css_classes(["pill", "suggested-action"])
        .build();
    let vide = adw::StatusPage::builder()
        .icon_name("system-run-symbolic")
        .title("Aucune application au démarrage")
        .description("Choisis les applications à lancer à l'ouverture de session,\net comment leur fenêtre doit apparaître.")
        .child(&bouton_vide)
        .build();

    let pile = gtk::Stack::new();
    pile.add_named(&vide, Some("vide"));
    pile.add_named(&defilement, Some("liste"));

    let contenu = gtk::Box::new(gtk::Orientation::Vertical, 0);
    contenu.append(&banniere_maj);
    contenu.append(&banniere);
    contenu.append(&pile);

    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&contenu));

    let vue = adw::ToolbarView::new();
    vue.add_top_bar(&entete);
    vue.set_content(Some(&toasts));
    fenetre.set_content(Some(&vue));

    let appli: Appli = Rc::new(Interieur {
        config: RefCell::new(Config::charger(&chemins)),
        chemins,
        exe,
        fenetre: fenetre.clone(),
        liste,
        pile,
        banniere: banniere.clone(),
        toasts,
        banniere_maj: banniere_maj.clone(),
        maj_disponible: RefCell::new(None),
        maj_en_cours: Cell::new(false),
    });

    for b in [&bouton_ajout, &bouton_vide] {
        let a = appli.clone();
        b.connect_clicked(move |_| ouvrir_ajout(&a));
    }
    {
        let a = appli.clone();
        banniere.connect_button_clicked(move |_| action_banniere(&a));
    }
    {
        let a = appli.clone();
        banniere_maj.connect_button_clicked(move |_| confirmer_maj(&a));
    }
    {
        let a = appli.clone();
        let action = gio::SimpleAction::new("mises-a-jour", None);
        action.connect_activate(move |_, _| verifier_maj(&a, true));
        app.add_action(&action);
    }
    {
        let a = appli.clone();
        let action = gio::SimpleAction::new("a-propos", None);
        action.connect_activate(move |_, _| a_propos(&a));
        app.add_action(&action);
    }

    // Régénère les fichiers au démarrage (utile si le programme a été déplacé ou mis à jour).
    enregistrer(&appli);
    rafraichir_liste(&appli);
    fenetre.present();
    // Vérification discrète à chaque ouverture : rien ne s'affiche sans nouvelle version.
    verifier_maj(&appli, false);
}

// ------------------------------------------------------------------ données ---

fn enregistrer(appli: &Appli) {
    if let Err(e) = appli.config.borrow().enregistrer(&appli.chemins, &appli.exe) {
        notifier(appli, &format!("Enregistrement impossible : {e}"));
    }
}

fn modifier(appli: &Appli, id: &str, f: impl FnOnce(&mut Entree)) {
    if let Some(e) = appli.config.borrow_mut().entrees.iter_mut().find(|e| e.id == id) {
        f(e);
    }
    enregistrer(appli);
    rafraichir_banniere(appli);
}

fn entree(appli: &Appli, id: &str) -> Option<Entree> {
    appli.config.borrow().entrees.iter().find(|e| e.id == id).cloned()
}

fn notifier(appli: &Appli, message: &str) {
    appli.toasts.add_toast(adw::Toast::new(message));
}

// ------------------------------------------------------------------ affichage ---

fn rafraichir_liste(appli: &Appli) {
    appli.liste.remove_all();
    let entrees = appli.config.borrow().entrees.clone();
    for e in &entrees {
        appli.liste.append(&ligne(appli, e));
    }
    appli.pile.set_visible_child_name(if entrees.is_empty() { "vide" } else { "liste" });
    rafraichir_banniere(appli);
}

fn rafraichir_banniere(appli: &Appli) {
    let besoin = appli
        .config
        .borrow()
        .entrees
        .iter()
        .any(|e| e.actif && e.mode.demande_extension());
    let (texte, bouton) = match extension::etat() {
        _ if !besoin => ("", None),
        Etat::Active => ("", None),
        Etat::NonInstallee => (
            "Les modes Réduit, Agrandi et Plein écran ont besoin de l'extension GNOME « Démarreur ».",
            Some("Installer"),
        ),
        Etat::EnAttente => (
            "Extension installée : ferme ta session puis reconnecte-toi pour l'activer.",
            None,
        ),
        Etat::Desactivee => ("L'extension « Démarreur » est désactivée.", Some("Activer")),
        Etat::Erreur => (
            "GNOME a refusé l'extension « Démarreur ». Vérifie son état dans l'application Extensions.",
            None,
        ),
    };
    appli.banniere.set_title(texte);
    appli.banniere.set_button_label(bouton);
    appli.banniere.set_revealed(!texte.is_empty());
}

fn action_banniere(appli: &Appli) {
    match extension::etat() {
        Etat::NonInstallee => match extension::installer() {
            Ok(()) => notifier(appli, "Extension installée. Ferme ta session et reconnecte-toi pour l'activer."),
            Err(e) => notifier(appli, &format!("Installation impossible : {e}")),
        },
        Etat::Desactivee => {
            extension::activer();
            notifier(appli, "Extension activée.");
        }
        _ => {}
    }
    rafraichir_banniere(appli);
}

fn icone(nom: Option<&str>) -> gtk::Image {
    let img = nom
        .and_then(|s| gio::Icon::for_string(s).ok())
        .map(|i| gtk::Image::from_gicon(&i))
        .unwrap_or_else(|| gtk::Image::from_icon_name("application-x-executable"));
    img.set_pixel_size(32);
    img
}

fn resume(e: &Entree) -> String {
    if !e.actif {
        return "Désactivé".into();
    }
    let quand = if e.delai == 0 { "immédiatement".to_string() } else { format!("après {} s", e.delai) };
    let mut s = format!("{} · {}", e.mode.libelle(), quand);
    if e.mode == Mode::ZoneNotification && e.option_notification.trim().is_empty() {
        s.push_str(" · option manquante");
    }
    s
}

fn aide_mode(e: &Entree) -> String {
    match e.mode {
        Mode::ZoneNotification if e.option_notification.trim().is_empty() => {
            "Option inconnue pour cette application : indique-la ci-dessous".into()
        }
        Mode::ZoneNotification => "L'application démarre avec l'option ci-dessous".into(),
        m if m.demande_extension() => "Appliqué par l'extension GNOME « Démarreur »".into(),
        _ => String::new(),
    }
}

fn ligne(appli: &Appli, e: &Entree) -> adw::ExpanderRow {
    let id = e.id.clone();
    let rangee = adw::ExpanderRow::builder()
        .use_markup(false)
        .title(&e.nom)
        .subtitle(resume(e))
        .build();
    rangee.add_prefix(&icone(e.icone.as_deref()));

    // Interrupteur actif / inactif
    let inter = gtk::Switch::builder()
        .active(e.actif)
        .valign(gtk::Align::Center)
        .tooltip_text("Lancer à l'ouverture de session")
        .build();
    rangee.add_suffix(&inter);

    // Mode d'ouverture
    let libelles: Vec<&str> = Mode::TOUS.iter().map(|m| m.libelle()).collect();
    let mode = adw::ComboRow::builder()
        .use_markup(false)
        .title("Ouverture")
        .subtitle(aide_mode(e))
        .model(&gtk::StringList::new(&libelles))
        .selected(e.mode.index())
        .build();
    rangee.add_row(&mode);

    // Délai
    let delai = adw::SpinRow::with_range(0.0, 300.0, 1.0);
    delai.set_title("Délai avant lancement");
    delai.set_subtitle("En secondes, après l'ouverture de session");
    delai.set_value(e.delai as f64);
    rangee.add_row(&delai);

    // Option de zone de notification
    let option = adw::EntryRow::builder()
        .title("Option « zone de notification »")
        .text(&e.option_notification)
        .build();
    rangee.add_row(&option);

    // Commande (lecture seule) et suppression
    let commande = adw::ActionRow::builder()
        .use_markup(false)
        .title("Commande")
        .subtitle(&e.commande)
        .subtitle_selectable(true)
        .build();
    commande.add_css_class("property");
    rangee.add_row(&commande);

    let retirer = gtk::Button::builder()
        .label("Retirer du démarrage")
        .halign(gtk::Align::Center)
        .margin_top(8)
        .margin_bottom(8)
        .css_classes(["destructive-action"])
        .build();
    rangee.add_row(&retirer);

    // --- réactions ---
    let maj = {
        let (a, id, rangee, mode) = (appli.clone(), id.clone(), rangee.clone(), mode.clone());
        move || {
            if let Some(e) = entree(&a, &id) {
                rangee.set_subtitle(&resume(&e));
                mode.set_subtitle(&aide_mode(&e));
            }
        }
    };
    let maj = Rc::new(maj);

    {
        let (a, id, maj) = (appli.clone(), id.clone(), maj.clone());
        inter.connect_active_notify(move |s| {
            let v = s.is_active();
            modifier(&a, &id, |e| e.actif = v);
            maj();
        });
    }
    {
        let (a, id, maj) = (appli.clone(), id.clone(), maj.clone());
        mode.connect_selected_notify(move |c| {
            let m = Mode::depuis_index(c.selected());
            modifier(&a, &id, |e| e.mode = m);
            maj();
        });
    }
    {
        let (a, id, maj) = (appli.clone(), id.clone(), maj.clone());
        delai.connect_value_notify(move |s| {
            let v = s.value().round().max(0.0) as u32;
            modifier(&a, &id, |e| e.delai = v);
            maj();
        });
    }
    {
        let (a, id, maj) = (appli.clone(), id.clone(), maj.clone());
        option.connect_changed(move |r| {
            let t = r.text().to_string();
            modifier(&a, &id, |e| e.option_notification = t);
            maj();
        });
    }
    {
        let (a, id) = (appli.clone(), id.clone());
        retirer.connect_clicked(move |_| confirmer_retrait(&a, &id));
    }
    rangee
}

fn confirmer_retrait(appli: &Appli, id: &str) {
    let Some(e) = entree(appli, id) else { return };
    let dialogue = adw::AlertDialog::new(
        Some(&format!("Retirer {} ?", e.nom)),
        Some("L'application ne sera plus lancée à l'ouverture de session. Elle reste installée."),
    );
    dialogue.add_responses(&[("annuler", "Annuler"), ("retirer", "Retirer")]);
    dialogue.set_response_appearance("retirer", adw::ResponseAppearance::Destructive);
    dialogue.set_default_response(Some("annuler"));
    dialogue.set_close_response("annuler");
    let (a, id) = (appli.clone(), id.to_string());
    dialogue.connect_response(None, move |_, rep| {
        if rep == "retirer" {
            a.config.borrow_mut().entrees.retain(|e| e.id != id);
            enregistrer(&a);
            rafraichir_liste(&a);
        }
    });
    dialogue.present(Some(&appli.fenetre));
}

// ------------------------------------------------------------------ mise à jour ---

fn a_propos(appli: &Appli) {
    let dialogue = adw::AboutDialog::builder()
        .application_name("Démarreur")
        .application_icon(APP_ID)
        .version(maj::VERSION)
        .developer_name("Antoine")
        .license_type(gtk::License::MitX11)
        .website(format!("https://github.com/{}", maj::DEPOT))
        .issue_url(format!("https://github.com/{}/issues", maj::DEPOT))
        .build();
    dialogue.present(Some(&appli.fenetre));
}

/// Cherche une nouvelle version sur GitHub. `manuel` : demandé depuis le menu, donc
/// on dit aussi quand il n'y a rien de neuf ou que GitHub ne répond pas.
fn verifier_maj(appli: &Appli, manuel: bool) {
    if appli.maj_en_cours.get() {
        return;
    }
    if manuel {
        notifier(appli, "Recherche de mises à jour…");
    }
    let a = appli.clone();
    glib::spawn_future_local(async move {
        let resultat = gio::spawn_blocking(maj::verifier)
            .await
            .unwrap_or_else(|_| Err("erreur interne".into()));
        match resultat {
            Ok(Some(p)) => {
                a.banniere_maj
                    .set_title(&format!("La version {} de Démarreur est disponible.", p.texte()));
                a.banniere_maj.set_button_label(Some("Mettre à jour"));
                a.banniere_maj.set_revealed(true);
                *a.maj_disponible.borrow_mut() = Some(p);
            }
            Ok(None) if manuel => {
                notifier(&a, &format!("Démarreur est à jour (version {}).", maj::VERSION))
            }
            Err(e) if manuel => notifier(&a, &format!("Recherche impossible : {e}")),
            _ => {}
        }
    });
}

fn confirmer_maj(appli: &Appli) {
    let Some(p) = appli.maj_disponible.borrow().clone() else { return };
    let dialogue = adw::AlertDialog::new(
        Some(&format!("Mettre à jour vers la version {} ?", p.texte())),
        Some(&format!(
            "Les sources seront téléchargées depuis github.com/{} puis compilées sur cet ordinateur : \
             cela peut prendre plusieurs minutes. Ta liste d'applications est conservée.",
            maj::DEPOT
        )),
    );
    dialogue.add_responses(&[("annuler", "Annuler"), ("maj", "Mettre à jour")]);
    dialogue.set_response_appearance("maj", adw::ResponseAppearance::Suggested);
    dialogue.set_default_response(Some("maj"));
    dialogue.set_close_response("annuler");
    let a = appli.clone();
    dialogue.connect_response(None, move |_, rep| {
        if rep == "maj" {
            lancer_maj(&a, p.clone());
        }
    });
    dialogue.present(Some(&appli.fenetre));
}

fn etape_maj(appli: &Appli, texte: &str) {
    appli.banniere_maj.set_title(texte);
    appli.banniere_maj.set_button_label(None);
    appli.banniere_maj.set_revealed(true);
}

fn lancer_maj(appli: &Appli, p: Publication) {
    if appli.maj_en_cours.replace(true) {
        return;
    }
    let a = appli.clone();
    glib::spawn_future_local(async move {
        etape_maj(&a, &format!("Téléchargement de la version {}…", p.texte()));
        let telecharge = {
            let p = p.clone();
            gio::spawn_blocking(move || maj::verifier_outils().and_then(|()| maj::telecharger(&p)))
                .await
                .unwrap_or_else(|_| Err("erreur interne".into()))
        };
        let resultat = match telecharge {
            Ok(sources) => {
                etape_maj(&a, "Compilation en cours, cela peut prendre plusieurs minutes…");
                gio::spawn_blocking(move || maj::compiler_et_installer(&sources))
                    .await
                    .unwrap_or_else(|_| Err("erreur interne".into()))
            }
            Err(e) => Err(e),
        };
        a.maj_en_cours.set(false);
        match resultat {
            Ok(()) => fin_maj(&a, &p),
            Err(e) => {
                a.banniere_maj.set_title(&format!("Mise à jour impossible : {e}"));
                a.banniere_maj.set_button_label(Some("Réessayer"));
            }
        }
    });
}

fn fin_maj(appli: &Appli, p: &Publication) {
    appli.banniere_maj.set_revealed(false);
    *appli.maj_disponible.borrow_mut() = None;
    let dialogue = adw::AlertDialog::new(
        Some(&format!("Version {} installée", p.texte())),
        Some("Redémarre Démarreur pour utiliser la nouvelle version. Si l'extension GNOME a changé, l'application te proposera de la mettre à jour."),
    );
    dialogue.add_responses(&[("plus-tard", "Plus tard"), ("redemarrer", "Redémarrer")]);
    dialogue.set_response_appearance("redemarrer", adw::ResponseAppearance::Suggested);
    dialogue.set_default_response(Some("redemarrer"));
    dialogue.set_close_response("plus-tard");
    let a = appli.clone();
    dialogue.connect_response(None, move |_, rep| {
        if rep != "redemarrer" {
            return;
        }
        match maj::relancer() {
            Ok(()) => {
                if let Some(app) = a.fenetre.application() {
                    app.quit();
                }
            }
            Err(e) => notifier(&a, &format!("Redémarrage impossible : {e}")),
        }
    });
    dialogue.present(Some(&appli.fenetre));
}

// ------------------------------------------------------------------ ajout ---

fn ouvrir_ajout(appli: &Appli) {
    let deja: Vec<String> = appli.config.borrow().entrees.iter().map(|e| e.id.clone()).collect();
    let mut apps: Vec<gio::AppInfo> = gio::AppInfo::all()
        .into_iter()
        .filter(|a| a.should_show())
        .filter(|a| a.id().is_some_and(|id| !deja.contains(&id.to_string()) && id != format!("{APP_ID}.desktop")))
        .collect();
    apps.sort_by_key(|a| a.display_name().to_lowercase());
    let noms: Rc<Vec<String>> = Rc::new(apps.iter().map(|a| a.display_name().to_lowercase()).collect());
    let apps = Rc::new(apps);

    let recherche = gtk::SearchEntry::builder()
        .placeholder_text("Rechercher une application")
        .build();
    let liste = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .valign(gtk::Align::Start)
        .build();
    for a in apps.iter() {
        let r = adw::ActionRow::builder()
            .use_markup(false)
            .title(a.display_name())
            .activatable(true)
            .build();
        let img = a
            .icon()
            .map(|i| gtk::Image::from_gicon(&i))
            .unwrap_or_else(|| gtk::Image::from_icon_name("application-x-executable"));
        img.set_pixel_size(32);
        r.add_prefix(&img);
        r.add_suffix(&gtk::Image::from_icon_name("list-add-symbolic"));
        liste.append(&r);
    }

    let filtre = Rc::new(RefCell::new(String::new()));
    {
        let (filtre, noms) = (filtre.clone(), noms.clone());
        liste.set_filter_func(move |r| {
            let f = filtre.borrow();
            f.is_empty() || noms.get(r.index() as usize).is_some_and(|n| n.contains(f.as_str()))
        });
    }
    {
        let (filtre, liste) = (filtre.clone(), liste.clone());
        recherche.connect_search_changed(move |s| {
            *filtre.borrow_mut() = s.text().to_lowercase();
            liste.invalidate_filter();
        });
    }

    let boite = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(6)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    boite.append(&recherche);
    boite.append(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&liste)
            .build(),
    );
    let vue = adw::ToolbarView::new();
    vue.add_top_bar(&adw::HeaderBar::new());
    vue.set_content(Some(&boite));

    let dialogue = adw::Dialog::builder()
        .title("Ajouter une application")
        .content_width(460)
        .content_height(620)
        .child(&vue)
        .build();

    {
        let (a, apps, d) = (appli.clone(), apps.clone(), dialogue.downgrade());
        liste.connect_row_activated(move |_, r| {
            if let Some(info) = apps.get(r.index() as usize) {
                ajouter(&a, info);
            }
            if let Some(d) = d.upgrade() {
                d.close();
            }
        });
    }
    dialogue.present(Some(&appli.fenetre));
    recherche.grab_focus();
}

fn ajouter(appli: &Appli, info: &gio::AppInfo) {
    let Some(id) = info.id().map(|s| s.to_string()) else { return };
    let commande = info
        .commandline()
        .map(|c| nettoyer_exec(&c.to_string_lossy()))
        .unwrap_or_default();
    if commande.is_empty() {
        notifier(appli, "Cette application n'a pas de commande de lancement utilisable.");
        return;
    }
    let wm_class = info
        .downcast_ref::<gio_unix::DesktopAppInfo>()
        .and_then(|d| d.string("StartupWMClass"))
        .map(|s| s.to_string());
    let icone = info.icon().and_then(|i| IconExt::to_string(&i)).map(|s| s.to_string());
    let option = option_notification_connue(&id, &commande).unwrap_or_default().to_string();
    let nom = info.display_name().to_string();

    appli.config.borrow_mut().entrees.push(Entree {
        id,
        nom: nom.clone(),
        commande,
        icone,
        wm_class,
        mode: Mode::Normal,
        delai: 5,
        actif: true,
        option_notification: option,
    });
    enregistrer(appli);
    rafraichir_liste(appli);
    notifier(appli, &format!("{nom} sera lancé à l'ouverture de session."));
}
