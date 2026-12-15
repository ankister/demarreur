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

## Installation depuis GitHub (sans compiler)

Chaque version est compilée pour Fedora par GitHub Actions et publiée dans les
[Releases](https://github.com/ankister/demarreur/releases) :

- **Paquet RPM** (pour tout le système) :
  `sudo dnf install ./demarreur-X.Y.Z-1.fcNN.x86_64.rpm`
- **Archive** `demarreur-X.Y.Z-fedora-x86_64.tar.gz` (pour l'utilisateur, dans `~/.local`) :
  `tar xzf demarreur-*-fedora-x86_64.tar.gz && cd demarreur-*/ && ./installer.sh`
  (le programme est déjà compilé : seules GTK4 et libadwaita sont installées).

Le programme est compilé sur la dernière version de Fedora : il peut refuser de démarrer sur
une version plus ancienne. Dans ce cas, installer depuis les sources (ci-dessus).

## Mises à jour

À chaque ouverture, Démarreur regarde s'il existe une Release plus récente que sa version.
Si oui, un bandeau propose **Mettre à jour**. La recherche peut aussi être lancée à la main
depuis le menu (☰ › Rechercher les mises à jour).

- Installé par le **RPM** : le nouveau RPM est téléchargé et installé (`pkexec dnf`, le mot
  de passe administrateur est demandé).
- Installé par **installer.sh** : le programme compilé est téléchargé et installé dans
  `~/.local/bin`. S'il ne démarre pas sur ce système, les sources de la version sont
  compilées sur l'ordinateur (il faut alors `cargo` et les paquets de développement).
- Les fichiers téléchargés sont vérifiés avec `SHA256SUMS`.
- Dossier de travail et journal : `~/.cache/demarreur/mise-a-jour/` (`journal.txt` en cas d'échec).
- Sans réseau ou si GitHub ne répond pas, rien ne s'affiche (sauf recherche manuelle).

### Publier une nouvelle version

La publication est automatique : il suffit que `main` reçoive une nouvelle version.

1. Changer `version` dans `Cargo.toml` (par exemple `0.2.2`) et lancer `cargo build`
   pour mettre `Cargo.lock` à jour.
2. Committer sur `main`, ou fusionner la PR qui contient ce changement.
3. Le workflow « Fedora » (onglet Actions) teste et compile. Comme l'étiquette `v0.2.2`
   n'existe pas encore, il la crée avec la Release, qui contient l'archive, le RPM et
   `SHA256SUMS`. Quelques minutes plus tard, les applications installées proposent la mise à jour.

Un push sur `main` sans changement de version ne publie rien. Il reste possible de publier à
la main, avec une étiquette `git tag v0.2.2 && git push origin v0.2.2` ou une Release créée
sur github.com : le workflow refuse une étiquette qui ne correspond pas à `Cargo.toml`.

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
