#!/usr/bin/env bash
# Construit dist/Ma_Bibliotheque-<version>-x86_64.AppImage, compatible glibc 2.35.
# Prérequis : rust, cargo-zigbuild, ziglang (pip), rsvg-convert (paquet librsvg2-bin).
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cible=x86_64-unknown-linux-gnu
cargo zigbuild --locked --release --target "$cible.2.35"
binaire=target/$cible/release/bibliotheque-3d

mkdir -p dist
outil=dist/appimagetool
if [ ! -x "$outil" ]; then
    curl -fL --retry 3 -o "$outil.partiel" \
        https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
    chmod +x "$outil.partiel"
    mv "$outil.partiel" "$outil"
fi

dossier=$(mktemp -d)
chmod 755 "$dossier"
trap 'rm -rf "$dossier"' EXIT
install -Dm755 "$binaire" "$dossier/usr/bin/bibliotheque-3d"
install -Dm644 empaquetage/bibliotheque-3d.desktop "$dossier/bibliotheque-3d.desktop"
rsvg-convert empaquetage/bibliotheque-3d.svg -o "$dossier/bibliotheque-3d.png"
ln -s usr/bin/bibliotheque-3d "$dossier/AppRun"
ln -s bibliotheque-3d.png "$dossier/.DirIcon"
ARCH=x86_64 "$outil" --appimage-extract-and-run "$dossier" \
    "dist/Ma_Bibliotheque-$version-x86_64.AppImage"
