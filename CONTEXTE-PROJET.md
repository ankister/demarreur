# Démarreur — contexte pour la suite du développement

## Objectif
Application GNOME pour choisir les applications lancées à l'ouverture de session, et leur mode
d'ouverture : Normal, Agrandi, Plein écran, Réduit, Zone de notification (systray).
Contraintes : écrite en **Rust**, intégration GNOME (GTK4 + libadwaita), Fedora (Wayland).

## Pile technique
- Rust 2021, `gtk4` 0.11 (feature `v4_12`), `libadwaita` 0.9 (feature `v1_5`), `gio-unix` 0.22
  (pour `DesktopAppInfo`), `serde`/`serde_json`, `shell-words`.
- Extension GNOME Shell en JavaScript (modules ESM, GNOME 45+), UUID `demarreur@antoine.fr`,
  embarquée dans le binaire avec `include_str!`.
- ID d'application : `fr.antoine.Demarreur`.

## Fichiers
| Fichier | Rôle |
|---|---|
| `src/main.rs` | Point d'entrée ; `demarreur --lancer <id>` = mode lanceur sans interface |
| `src/config.rs` | Modèle (`Config`, `Entree`, `Mode`), lecture/écriture, génération des `.desktop` d'autostart et de `regles.json`, nettoyage des lignes Exec, table des options « zone de notification » ; 7 tests unitaires |
| `src/lanceur.rs` | Attend le délai puis lance la commande (+ option systray si mode Zone de notification) |
| `src/ui.rs` | Interface : liste (`ExpanderRow` par application), dialogue d'ajout avec recherche, bandeau d'état de l'extension, confirmation de retrait, toasts |
| `src/extension.rs` | Installe l'extension, l'active (gsettings `org.gnome.shell enabled-extensions` + D-Bus), lit son état via `org.gnome.Shell.Extensions.GetExtensionInfo` |
| `extension/extension.js`, `metadata.json` | Extension : écoute `window-created`, attend `first-frame`, identifie la fenêtre (wm_class, gtk_application_id, Shell.WindowTracker), applique minimize / maximize / make_fullscreen |
| `src/maj.rs` | Mise à jour : dernière Release `vX.Y.Z` via l'API GitHub (`curl`) ; RPM via `pkexec dnf` si le programme est dans /usr, sinon archive compilée + `installer.sh --mise-a-jour`, repli sur compilation des sources ; vérification SHA256SUMS ; 2 tests |
| `.github/workflows/fedora.yml`, `packaging/` | CI dans un conteneur `fedora:latest` : tests, clippy, archive + RPM ; Release automatique quand la version de `Cargo.toml` arrive sur main sans étiquette (ou sur étiquette / Release manuelle) |
| `installer.sh`, `desinstaller.sh` | Installation utilisateur sur Fedora (`~/.local/bin`, `~/.local/share/applications`, icône) |

## Données
- `~/.config/demarreur/config.json` : liste des entrées (id du lanceur, nom, commande nettoyée,
  icône, wm_class, mode, délai, actif, option_notification).
- `~/.config/demarreur/regles.json` : règles pour l'extension (modes Agrandi / Plein écran / Réduit
  uniquement), avec `limite_secondes = délai + 90`.
- `~/.config/autostart/demarreur-<id>.desktop` : un par entrée active, `Exec=<binaire> --lancer <id>`.
  Démarreur ne supprime que les fichiers préfixés `demarreur-`.

## Décisions prises (et pourquoi)
- **Wayland interdit à une application de manipuler la fenêtre d'une autre** : les modes
  Réduit / Agrandi / Plein écran passent par l'extension GNOME Shell. Après installation de
  l'extension, il faut fermer et rouvrir la session une fois.
- **Zone de notification** = option de démarrage propre à chaque logiciel (pas de méthode
  générique). Pré-remplies : Signal `--start-in-tray`, Telegram `-startintray`,
  Discord / Vesktop `--start-minimized`, Steam `-silent`, Nextcloud `--background`.
  Nécessite l'extension AppIndicator pour voir les icônes.
- L'extension n'agit que pendant (délai + 90 s) après l'ouverture de session, pour ne pas
  toucher aux applications ouvertes à la main ensuite ; elle ignore les fenêtres non « NORMAL »
  (écrans de chargement).
- `Meta.Window.maximize()` : essai avec `Meta.MaximizeFlags.BOTH`, repli sans argument
  (changement d'API dans GNOME 49+).
- Les lignes Exec sont nettoyées : codes `%U`, `%f`…, marqueurs Flatpak `@@u … @@`,
  `--file-forwarding`, et `--` final (sinon l'option systray serait ignorée).
- Le programme réécrit les lanceurs d'autostart à chaque ouverture (utile si le binaire est déplacé).

- **Mise à jour depuis les Releases GitHub**, compilées pour Fedora par GitHub Actions
  (`fedora:latest`). Le binaire dépend de la glibc de ce Fedora : l'app essaie
  `demarreur --version` avant d'installer et compile les sources si ça échoue.
  `curl` en sous-processus pour ne pas ajouter de dépendance HTTP/TLS.

## État
- Version 0.2.1 (l'archive d'origine, notée 1.0.0 par erreur dans Cargo.toml, correspond à la 0.2 ; la 0.2.1 ajoute la mise à jour et la compilation Fedora sur GitHub). Compile sans avertissement (`cargo clippy --all-targets`), 9 tests unitaires OK.
- Mise à jour testée de bout en bout sous Xvfb (fausse version 9.9.9, sources de la branche) :
  bandeau, confirmation, compilation, installation, redémarrage.
- Testé sous Ubuntu 24.04 (GTK 4.14, libadwaita 1.5) avec affichage virtuel : ajout, recherche,
  changement de mode, bandeau d'extension, installation de l'extension, retrait.
- Extension testée avec des fenêtres simulées (Node.js), **pas encore dans un vrai GNOME Shell**.
- Pas encore testé sur le Fedora d'Antoine.

## Idées pour la suite
- Bouton « Tester maintenant » (lancer l'application avec ses réglages sans se reconnecter).
- Choix de l'espace de travail (bureau virtuel) et de l'écran pour chaque application.
- Réordonner les applications (ordre de lancement).
- Ajouter une commande personnalisée (script, AppImage) sans lanceur `.desktop`.
- Paquet RPM ou Flatpak de l'application (attention : en Flatpak, l'écriture dans
  `~/.config/autostart` et l'installation de l'extension demandent des permissions).
- Traductions (gettext) si partage.
