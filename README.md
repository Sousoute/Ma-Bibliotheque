# Ma Bibliothèque

Construire sa bibliothèque en 3D, y ranger ses livres et la faire visiter. Application locale pour Linux, écrite en Rust.

![Visite de la bibliothèque](docs/images/visite.jpg)

## État

- [x] **Étape 1 :** pièce, bibliothèques, agencement, visite
- [ ] **Étape 2 :** livres, scan des codes-barres, rangement
- [ ] **Étape 3 :** import PDF et EPUB, sauvegarde
- [ ] **Étape 4 :** décorations, portes, fenêtres, éclairage

## Lancer

```sh
chmod +x Ma_Bibliotheque-x86_64.AppImage
./Ma_Bibliotheque-x86_64.AppImage
```

Il faut Ubuntu 22.04, Debian 12 ou plus récent, et une carte graphique compatible Vulkan. Si le système signale l'absence de FUSE, ajoutez `--appimage-extract-and-run`.

## Commandes

| Construire | |
|---|---|
| Clic, puis glisser | choisir, déplacer une bibliothèque |
| Clic droit, molette enfoncée, molette | tourner, décaler, zoomer |
| R, Ctrl+D, Suppr | tourner de 90°, dupliquer, supprimer |
| Ctrl+Z, Ctrl+Y | annuler, rétablir |

En visite : ZQSD ou flèches pour marcher, souris pour regarder, Maj pour courir, Échap pour quitter.

Tout est enregistré automatiquement dans `~/.local/share/bibliotheque-3d/`.

## Développer

```sh
cargo run --release
cargo test
empaquetage/construire-appimage.sh
```

Conception et plans : `docs/superpowers/`.
