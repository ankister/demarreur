#!/usr/bin/env bash
# Installe Démarreur pour l'utilisateur courant (Fedora).
#   ./installer.sh                 # installation complète
#   ./installer.sh --mise-a-jour   # utilisé par l'application : sans dnf ni tests, sans question
set -euo pipefail
cd "$(dirname "$0")"

MAJ=0
[[ ${1:-} == "--mise-a-jour" ]] && MAJ=1
CIBLE="${CARGO_TARGET_DIR:-target}"

BIN="$HOME/.local/bin/demarreur"
APPS="$HOME/.local/share/applications"
ICONES="$HOME/.local/share/icons/hicolor/scalable/apps"

if (( MAJ == 0 )); then
  echo "== 1/3 Dépendances de compilation (mot de passe administrateur) =="
  sudo dnf install -y cargo rust gcc gtk4-devel libadwaita-devel
fi

echo "== 2/3 Compilation (quelques minutes la première fois) =="
(( MAJ == 0 )) && cargo test --release --quiet
cargo build --release

echo "== 3/3 Installation =="
# Copie puis renommage : remplace le programme même s'il est en cours d'exécution.
install -Dm755 "$CIBLE/release/demarreur" "$BIN.nouveau"
mv -f "$BIN.nouveau" "$BIN"
install -Dm644 data/fr.antoine.Demarreur.svg "$ICONES/fr.antoine.Demarreur.svg"
mkdir -p "$APPS"
sed "s|@EXEC@|$BIN|" data/fr.antoine.Demarreur.desktop > "$APPS/fr.antoine.Demarreur.desktop"
update-desktop-database "$APPS" 2>/dev/null || true
gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

(( MAJ == 1 )) && { echo "Mise à jour installée."; exit 0; }

echo
echo "Installé. Ouvre « Démarreur » depuis la liste des applications."
echo "Si tu choisis un mode Réduit, Agrandi ou Plein écran, l'application proposera d'installer"
echo "son extension GNOME : il faudra ensuite fermer la session et se reconnecter une fois."
