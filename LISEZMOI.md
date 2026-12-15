# Démarreur

Application GNOME (Rust, GTK4 + libadwaita) pour choisir les applications lancées
à l'ouverture de session, et comment chacune s'ouvre :

| Mode | Comment c'est fait |
|---|---|
| Normal | Lancement simple |
| Agrandi, Plein écran, Réduit | Par l'extension GNOME Shell « Démarreur » (installée depuis l'application) |
| Zone de notification | Par l'option de démarrage propre à l'application (pré-remplie pour Signal, Telegram, Discord, Vesktop, Steam, Nextcloud ; modifiable) |

Chaque application peut aussi avoir un délai de lancement et être désactivée sans être retirée.

## Installation (Fedora)

```bash
tar xzf demarreur.tar.gz && cd demarreur
./installer.sh
```

Puis ouvrir **Démarreur** dans la liste des applications.

Pour les modes Réduit, Agrandi ou Plein écran : cliquer sur **Installer** dans le bandeau bleu,
puis fermer la session et se reconnecter une fois (GNOME ne charge les nouvelles extensions
qu'à l'ouverture de session sous Wayland).

## Désinstallation

```bash
./desinstaller.sh          # garde la configuration
./desinstaller.sh --tout   # supprime aussi la configuration
```

## Fonctionnement

- Configuration : `~/.config/demarreur/config.json`
- Pour chaque application active, un lanceur `~/.config/autostart/demarreur-<id>.desktop`
  appelle `demarreur --lancer <id>`, qui attend le délai puis lance l'application
  (avec l'option de zone de notification si ce mode est choisi).
  Démarreur ne touche jamais aux autres fichiers de `~/.config/autostart`.
- Règles pour l'extension : `~/.config/demarreur/regles.json`. L'extension n'agit que sur
  les fenêtres qui s'ouvrent pendant (délai + 90 s) après l'ouverture de session, pour ne
  pas réduire une application que tu ouvres toi-même plus tard.
- Extension : `~/.local/share/gnome-shell/extensions/demarreur@antoine.fr/`

## Limites connues

- Une application qui affiche d'abord un écran de chargement puis sa vraie fenêtre :
  l'écran de chargement est ignoré, la vraie fenêtre reçoit le mode choisi.
- Mode « Zone de notification » : il faut que l'application prévoie une option de démarrage
  pour ça, et qu'une zone de notification existe (extension AppIndicator de GNOME).
- L'extension est déclarée compatible avec GNOME 45 à 52. Si une future version de GNOME
  la refuse, le bandeau de l'application l'indique.

## Développement

```bash
cargo test      # tests de la génération des fichiers
cargo run
```
