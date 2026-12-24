#!/bin/sh
# Installe Mars Clock pour l'utilisateur courant (sans droits d'administrateur),
# avec une entrée dans le menu des applications. L'installation est facultative :
# ./mars-clock fonctionne depuis n'importe quel dossier.
#   ./installer.sh             installer ou mettre à jour
#   ./installer.sh --retirer   désinstaller (les réglages sont conservés)
set -eu
cd "$(dirname "$0")"
DATA=${XDG_DATA_HOME:-$HOME/.local/share}
BIN=$HOME/.local/bin/mars-clock
ENTRY=$DATA/applications/mars-clock.desktop
ICON=$DATA/icons/hicolor/256x256/apps/mars-clock.png

if [ "${1:-}" = --retirer ]; then
    rm -f "$BIN" "$ENTRY" "$ICON"
    echo "Mars Clock est désinstallé."
    exit
fi
mkdir -p "$(dirname "$BIN")" "$(dirname "$ENTRY")" "$(dirname "$ICON")"
# Copie puis renommage : possible même si l'horloge tourne.
cp mars-clock "$BIN.new" && chmod 755 "$BIN.new" && mv -f "$BIN.new" "$BIN"
cp mars-clock.png "$ICON"
cat > "$ENTRY" <<EOF
[Desktop Entry]
Type=Application
Name=Mars Clock
Comment=Heure LMST des rovers Curiosity et Perseverance
Exec="$BIN"
Icon=$ICON
Terminal=false
Categories=Utility;Clock;
StartupWMClass=mars-clock
Actions=toggle;

[Desktop Action toggle]
Name=Afficher / cacher
Exec="$BIN" --toggle
EOF
echo "Mars Clock est installé : $BIN"
