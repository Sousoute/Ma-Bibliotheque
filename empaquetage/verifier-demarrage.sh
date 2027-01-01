#!/usr/bin/env bash
# Vérifie que l'AppImage ouvre sa fenêtre et y reste, sans carte graphique.
# Prérequis : xvfb, xdotool, mesa-vulkan-drivers.
# Usage : xvfb-run -a empaquetage/verifier-demarrage.sh <AppImage>
set -euo pipefail
essai=$(mktemp -d)
unset WAYLAND_DISPLAY
export XDG_DATA_HOME=$essai/donnees XDG_RUNTIME_DIR=$essai
"$1" --appimage-extract-and-run > "$essai/journal" 2>&1 &
processus=$!
trap 'kill "$processus" 2>/dev/null || true; rm -rf "$essai"' EXIT
for _ in $(seq 60); do
    if xdotool search --class bibliotheque-3d >/dev/null 2>&1; then
        sleep 10
        if kill -0 "$processus" && ! grep -q panicked "$essai/journal"; then
            echo "L'application démarre."
            exit 0
        fi
        break
    fi
    kill -0 "$processus" 2>/dev/null || break
    sleep 1
done
echo "L'application n'a pas démarré :"
cat "$essai/journal"
exit 1
