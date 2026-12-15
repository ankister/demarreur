# Démarreur

**Choisis les applications qui se lancent à l'ouverture de ta session GNOME, et comment
chacune s'ouvre : normale, agrandie, en plein écran, réduite ou dans la zone de notification.**

Application native pour GNOME (Rust, GTK4 + libadwaita), pensée pour Fedora sous Wayland.

<p align="center">
  <img src="docs/captures/liste.png" alt="Fenêtre principale de Démarreur avec six applications configurées" width="520">
  &nbsp;
  <img src="docs/captures/sombre.png" alt="La même fenêtre avec le thème sombre" width="520">
</p>

---

## Sommaire

- [Fonctionnalités](#fonctionnalités)
  - [Ajouter une application](#ajouter-une-application)
  - [Régler chaque application](#régler-chaque-application)
  - [Les cinq modes d'ouverture](#les-cinq-modes-douverture)
  - [L'extension GNOME « Démarreur »](#lextension-gnome--démarreur-)
  - [Désactiver ou retirer une application](#désactiver-ou-retirer-une-application)
  - [Mises à jour intégrées](#mises-à-jour-intégrées)
- [Installation](#installation)
- [Mises à jour](#mises-à-jour)
- [Désinstallation](#désinstallation)
- [Fonctionnement détaillé](#fonctionnement-détaillé)
- [Limites connues](#limites-connues)
- [Développement](#développement)

---

## Fonctionnalités

### Ajouter une application

<img src="docs/captures/vide.png" alt="Écran d'accueil sans application" width="360" align="right">

Au premier lancement, la liste est vide. Le bouton **Ajouter une application** (ou le **+**
en haut à gauche) ouvre la liste de toutes les applications installées sur l'ordinateur :
paquets RPM, Flatpak, applications ajoutées dans `~/.local/share/applications`…

- Une **recherche** filtre la liste au fil de la frappe.
- Les applications déjà ajoutées, et Démarreur lui-même, ne sont pas proposées.
- Un clic suffit : l'application rejoint la liste avec des réglages par défaut
  (mode **Normal**, lancement **5 secondes** après l'ouverture de session) et une
  notification confirme l'ajout.

<br clear="right">

<p align="center">
  <img src="docs/captures/ajout.png" alt="Dialogue d'ajout avec la recherche « tele » qui trouve Telegram" width="520">
</p>

Au moment de l'ajout, Démarreur lit le lanceur `.desktop` de l'application et en tire :

- la **commande de lancement**, nettoyée des codes réservés aux fichiers (`%U`, `%f`…),
  des marqueurs Flatpak (`@@u … @@`, `--file-forwarding`) et d'un `--` final, pour que les
  options ajoutées ensuite soient bien prises en compte ;
- l'**icône** et la **classe de fenêtre** (`StartupWMClass`), qui aident l'extension à
  reconnaître la fenêtre au démarrage ;
- l'**option « zone de notification »** si l'application est connue (voir plus bas).

### Régler chaque application

Chaque ligne de la liste résume les réglages (« Zone de notification · après 10 s »,
« Désactivé »…). Un clic sur la flèche déplie les réglages :

<p align="center">
  <img src="docs/captures/reglages.png" alt="Réglages dépliés de Signal" width="520">
</p>

| Réglage | Rôle |
|---|---|
| **Interrupteur** | Lance (ou non) l'application à l'ouverture de session, sans la retirer de la liste. |
| **Ouverture** | Le mode d'ouverture de la fenêtre (voir ci-dessous). Le sous-titre indique comment le mode est appliqué. |
| **Délai avant lancement** | De 0 à 300 secondes après l'ouverture de session. Utile pour étaler les démarrages ou attendre le réseau. |
| **Option « zone de notification »** | L'option de ligne de commande utilisée par le mode Zone de notification. Pré-remplie pour les applications connues, modifiable pour les autres. |
| **Commande** | La commande réellement lancée (lecture seule, sélectionnable pour la copier). |
| **Retirer du démarrage** | Retire l'application de la liste, après confirmation. |

Chaque modification est **enregistrée immédiatement** : il n'y a pas de bouton « Appliquer ».
Les réglages prennent effet à la prochaine ouverture de session.

### Les cinq modes d'ouverture

<p align="center">
  <img src="docs/captures/modes.png" alt="Liste déroulante des modes d'ouverture" width="560">
</p>

| Mode | Résultat | Comment c'est fait |
|---|---|---|
| **Normal** | L'application s'ouvre comme d'habitude. | Lancement simple. |
| **Agrandi** | La fenêtre occupe tout l'écran, barre supérieure visible. | Extension GNOME « Démarreur ». |
| **Plein écran** | La fenêtre occupe tout l'écran, sans barre. | Extension GNOME « Démarreur ». |
| **Réduit** | L'application démarre, sa fenêtre est aussitôt réduite. | Extension GNOME « Démarreur ». |
| **Zone de notification** | L'application démarre directement en arrière-plan, avec son icône près de l'horloge. | Option de démarrage propre à l'application. |

Pourquoi deux méthodes ? Sous **Wayland**, une application n'a pas le droit de manipuler la
fenêtre d'une autre : seul GNOME Shell le peut. Les modes Agrandi, Plein écran et Réduit
passent donc par une petite extension GNOME Shell fournie avec Démarreur.

Pour la **zone de notification**, il n'existe pas de méthode commune à toutes les
applications : chacune a (ou non) sa propre option de démarrage. Démarreur connaît déjà
celles-ci :

| Application | Option pré-remplie |
|---|---|
| Signal | `--start-in-tray` |
| Telegram | `-startintray` |
| Discord | `--start-minimized` |
| Vesktop | `--start-minimized` |
| Steam | `-silent` |
| Nextcloud | `--background` |

Pour une autre application, il suffit d'écrire son option dans le champ prévu. Tant que le
champ est vide, la ligne affiche « option manquante » pour le signaler.

> GNOME n'affiche pas d'icônes de zone de notification par défaut : il faut l'extension
> **AppIndicator and KStatusNotifierItem Support** (paquet Fedora
> `gnome-shell-extension-appindicator`).

### L'extension GNOME « Démarreur »

Dès qu'une application active utilise un mode Agrandi, Plein écran ou Réduit, un bandeau
indique l'état de l'extension et propose l'action utile :

| Bandeau | Signification | Action |
|---|---|---|
| « …ont besoin de l'extension GNOME « Démarreur » » | L'extension n'est pas installée, ou une version plus ancienne l'est. | **Installer** |
| « Extension installée : ferme ta session puis reconnecte-toi… » | Installée, mais GNOME ne l'a pas encore chargée. | Se déconnecter puis se reconnecter une fois. |
| « L'extension « Démarreur » est désactivée. » | Désactivée dans l'application Extensions. | **Activer** |
| « GNOME a refusé l'extension… » | Erreur de chargement (par exemple version de GNOME non prévue). | Vérifier dans l'application Extensions. |
| *(pas de bandeau)* | Tout est prêt, ou aucun mode ne demande l'extension. | — |

<p align="center">
  <img src="docs/captures/extension.png" alt="Bandeau après installation de l'extension" width="520">
</p>

Un clic sur **Installer** copie l'extension dans
`~/.local/share/gnome-shell/extensions/demarreur@antoine.fr/` et l'ajoute aux extensions
activées. GNOME ne charge les nouvelles extensions qu'à l'ouverture de session sous Wayland :
il faut donc **fermer la session et se reconnecter une fois**.

L'extension est prudente :

- elle n'agit que sur les fenêtres qui s'ouvrent pendant **(délai + 90 secondes)** après
  l'ouverture de session, pour ne jamais réduire une application que tu ouvres toi-même
  plus tard ;
- elle ignore les écrans de chargement (fenêtres qui ne sont pas des fenêtres « normales ») :
  c'est la vraie fenêtre de l'application qui reçoit le mode ;
- elle reconnaît la fenêtre par sa classe (`wm_class`), son identifiant d'application GTK
  ou le suivi d'applications de GNOME Shell.

### Désactiver ou retirer une application

- **Désactiver** : l'interrupteur de la ligne. L'application reste dans la liste avec ses
  réglages, son lanceur de démarrage est supprimé ; il suffit de rallumer l'interrupteur
  pour la retrouver telle quelle.
- **Retirer** : le bouton rouge **Retirer du démarrage**, après confirmation. L'application
  elle-même reste installée sur l'ordinateur.

<p align="center">
  <img src="docs/captures/retrait.png" alt="Confirmation avant de retirer Signal" width="520">
</p>

### Mises à jour intégrées

Le menu **☰** propose **Rechercher les mises à jour** et **À propos de Démarreur**
(version installée, liens vers le dépôt et le suivi des problèmes).

<p align="center">
  <img src="docs/captures/menu.png" alt="Menu principal" width="420">
  &nbsp;
  <img src="docs/captures/a-propos.png" alt="Fenêtre À propos" width="420">
</p>

À chaque ouverture, Démarreur vérifie discrètement s'il existe une version plus récente dans
les [Releases](https://github.com/ankister/demarreur/releases). Si oui, un bandeau propose
**Mettre à jour** ; sinon rien ne s'affiche. Les détails sont dans la section
[Mises à jour](#mises-à-jour).

---

## Installation

### Depuis les Releases (sans compiler, recommandé)

Chaque version est compilée pour Fedora par GitHub Actions et publiée dans les
[Releases](https://github.com/ankister/demarreur/releases) :

- **Paquet RPM** (pour tout le système) :

  ```bash
  sudo dnf install ./demarreur-X.Y.Z-1.fcNN.x86_64.rpm
  ```

- **Archive** `demarreur-X.Y.Z-fedora-x86_64.tar.gz` (pour l'utilisateur, dans `~/.local`) :

  ```bash
  tar xzf demarreur-*-fedora-x86_64.tar.gz && cd demarreur-*/ && ./installer.sh
  ```

  Le programme est déjà compilé : seules GTK4 et libadwaita sont installées.

Le programme est compilé sur la dernière version de Fedora : il peut refuser de démarrer sur
une version plus ancienne. Dans ce cas, installer depuis les sources.

### Depuis les sources

```bash
git clone https://github.com/ankister/demarreur.git && cd demarreur
./installer.sh
```

Le script installe les dépendances de compilation (`cargo`, `gtk4-devel`, `libadwaita-devel`…,
le mot de passe administrateur est demandé), lance les tests, compile, puis installe le
programme dans `~/.local/bin` avec son lanceur et son icône.

Ensuite, ouvrir **Démarreur** dans la liste des applications. Pour les modes Réduit, Agrandi
ou Plein écran : cliquer sur **Installer** dans le bandeau bleu, puis fermer la session et se
reconnecter une fois.

### Prérequis

- GNOME 45 ou plus récent (l'extension est déclarée compatible de GNOME 45 à 52).
- GTK 4.12+ et libadwaita 1.5+.
- Pour le mode Zone de notification : l'extension AppIndicator.

---

## Mises à jour

- Installé par le **RPM** : le nouveau RPM est téléchargé et installé (`pkexec dnf`, le mot
  de passe administrateur est demandé).
- Installé par **installer.sh** : le programme compilé est téléchargé et installé dans
  `~/.local/bin`. S'il ne démarre pas sur ce système, les sources de la version sont
  compilées sur l'ordinateur (il faut alors `cargo` et les paquets de développement).
- Les fichiers téléchargés sont vérifiés avec `SHA256SUMS`.
- La liste d'applications et ses réglages sont conservés.
- Une fois la mise à jour installée, Démarreur propose de **redémarrer** pour utiliser la
  nouvelle version.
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

---

## Désinstallation

```bash
./desinstaller.sh          # garde la configuration
./desinstaller.sh --tout   # supprime aussi la configuration
```

Pour une installation par RPM : `sudo dnf remove demarreur`.

---

## Fonctionnement détaillé

```
Ouverture de session GNOME
        │
        ├─ ~/.config/autostart/demarreur-<id>.desktop   (un par application active)
        │         └─ demarreur --lancer <id>
        │               ├─ attend le délai choisi
        │               └─ lance la commande (+ option zone de notification si ce mode est choisi)
        │
        └─ extension GNOME Shell « Démarreur »
                  ├─ lit ~/.config/demarreur/regles.json
                  └─ quand la fenêtre apparaît : réduit / agrandit / met en plein écran
```

| Fichier | Contenu |
|---|---|
| `~/.config/demarreur/config.json` | La liste des applications et leurs réglages. |
| `~/.config/demarreur/regles.json` | Les règles lues par l'extension (modes Agrandi, Plein écran, Réduit uniquement). |
| `~/.config/autostart/demarreur-<id>.desktop` | Un lanceur de démarrage par application active. |
| `~/.local/share/gnome-shell/extensions/demarreur@antoine.fr/` | L'extension GNOME Shell. |

- Démarreur ne touche **jamais** aux autres fichiers de `~/.config/autostart` : seuls ceux
  qui commencent par `demarreur-` sont créés ou supprimés.
- Les lanceurs sont réécrits à chaque ouverture de Démarreur, ce qui les garde corrects si
  le programme a été déplacé ou mis à jour.
- `demarreur --version` affiche la version installée.

---

## Limites connues

- Une application qui affiche d'abord un écran de chargement puis sa vraie fenêtre :
  l'écran de chargement est ignoré, la vraie fenêtre reçoit le mode choisi.
- Mode « Zone de notification » : il faut que l'application prévoie une option de démarrage
  pour ça, et qu'une zone de notification existe (extension AppIndicator de GNOME).
- L'extension est déclarée compatible avec GNOME 45 à 52. Si une future version de GNOME
  la refuse, le bandeau de l'application l'indique.
- Les modes Agrandi, Plein écran et Réduit demandent une reconnexion après la première
  installation de l'extension.

---

## Développement

```bash
sudo dnf install cargo rust gcc gtk4-devel libadwaita-devel
cargo test      # tests de la génération des fichiers et des mises à jour
cargo run
```

| Fichier | Rôle |
|---|---|
| `src/main.rs` | Point d'entrée ; `--lancer <id>` = mode lanceur sans interface, `--version`. |
| `src/ui.rs` | Interface GTK4 / libadwaita : liste, dialogue d'ajout, bandeaux, mises à jour. |
| `src/config.rs` | Modèle de données, enregistrement, génération des lanceurs et des règles, nettoyage des commandes. |
| `src/lanceur.rs` | Attend le délai puis lance l'application. |
| `src/extension.rs` | Installe, active et lit l'état de l'extension GNOME Shell. |
| `src/maj.rs` | Recherche et installation des mises à jour depuis les Releases. |
| `extension/` | Extension GNOME Shell (JavaScript, GNOME 45+), embarquée dans le programme. |
| `packaging/` | Fabrication de l'archive et du RPM (utilisé par GitHub Actions). |

Les captures d'écran de ce fichier sont dans `docs/captures/`.

## Licence

MIT
