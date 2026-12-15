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

## Mises à jour

À chaque ouverture, Démarreur regarde sur GitHub (dépôt `ankister/demarreur`) s'il existe une
étiquette de version plus récente que la sienne (`vX.Y.Z`). Si oui, un bandeau propose
**Mettre à jour** : les sources de cette version sont téléchargées, compilées sur l'ordinateur
(il faut donc `cargo` et les paquets de développement installés par `installer.sh`) puis
installées dans `~/.local/bin`. Il suffit ensuite de redémarrer l'application.
La recherche peut aussi être lancée à la main depuis le menu (☰ › Rechercher les mises à jour).

- Dossier de travail et journal : `~/.cache/demarreur/mise-a-jour/` (`journal.txt` en cas d'échec).
- La compilation y est gardée : les mises à jour suivantes sont plus rapides.
- Sans réseau ou si GitHub ne répond pas, rien ne s'affiche (sauf recherche manuelle).

### Publier une nouvelle version

1. Changer `version` dans `Cargo.toml` (par exemple `1.2.0`) et lancer `cargo build`
   pour mettre `Cargo.lock` à jour, puis committer sur `main`.
2. Créer l'étiquette correspondante et la pousser :
   ```bash
   git tag v1.2.0 && git push origin v1.2.0
   ```
   (ou créer une « Release » `v1.2.0` sur GitHub, qui crée l'étiquette).

L'étiquette doit être exactement de la forme `vX.Y.Z` (les pré-versions comme `v1.2.0-rc1`
sont ignorées) et plus grande que la version du programme installé.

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
