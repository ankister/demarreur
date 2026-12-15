#!/usr/bin/env bash
# Installe Démarreur pour l'utilisateur courant (Fedora).
#   ./installer.sh
set -euo pipefail
cd "$(dirname "$0")"

BIN="$HOME/.local/bin/demarreur"
APPS="$HOME/.local/share/applications"
ICONES="$HOME/.local/share/icons/hicolor/scalable/apps"

echo "== 1/3 Dépendances de compilation (mot de passe administrateur) =="
sudo dnf install -y cargo rust gcc gtk4-devel libadwaita-devel

echo "== 2/3 Compilation (quelques minutes la première fois) =="
cargo test --release --quiet
cargo build --release

echo "== 3/3 Installation =="
install -Dm755 target/release/demarreur "$BIN"
install -Dm644 data/fr.antoine.Demarreur.svg "$ICONES/fr.antoine.Demarreur.svg"
mkdir -p "$APPS"
sed "s|@EXEC@|$BIN|" data/fr.antoine.Demarreur.desktop > "$APPS/fr.antoine.Demarreur.desktop"
update-desktop-database "$APPS" 2>/dev/null || true
gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo
echo "Installé. Ouvre « Démarreur » depuis la liste des applications."
echo "Si tu choisis un mode Réduit, Agrandi ou Plein écran, l'application proposera d'installer"
echo "son extension GNOME : il faudra ensuite fermer la session et se reconnecter une fois."
