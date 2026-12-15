#!/usr/bin/env bash
# Désinstalle Démarreur.
#   ./desinstaller.sh          # garde la liste des applications (~/.config/demarreur)
#   ./desinstaller.sh --tout   # supprime aussi la configuration
set -euo pipefail
UUID="demarreur@antoine.fr"

# Lanceurs de démarrage créés par Démarreur (uniquement les siens)
rm -f "$HOME"/.config/autostart/demarreur-*.desktop
# Extension GNOME
gnome-extensions disable "$UUID" 2>/dev/null || true
rm -rf "$HOME/.local/share/gnome-shell/extensions/$UUID"
# Programme, raccourci, icône
rm -f "$HOME/.local/bin/demarreur" \
      "$HOME/.local/share/applications/fr.antoine.Demarreur.desktop" \
      "$HOME/.local/share/icons/hicolor/scalable/apps/fr.antoine.Demarreur.svg"
if [[ ${1:-} == "--tout" ]]; then
  rm -rf "$HOME/.config/demarreur"
  echo "Démarreur et sa configuration ont été supprimés."
else
  echo "Démarreur a été supprimé (configuration gardée dans ~/.config/demarreur)."
fi
echo "Les applications ne seront plus lancées par Démarreur à la prochaine ouverture de session."
