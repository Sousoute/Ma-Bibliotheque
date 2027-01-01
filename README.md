# Ma Bibliothèque

Construire sa bibliothèque en 3D, y ranger ses livres et la faire visiter. Application locale pour Linux, écrite en Rust.

![Visite de la bibliothèque](docs/images/visite.jpg)

![Décorer la pièce](docs/images/decor.jpg)

![Les livres sur leur étagère](docs/images/livres.jpg)

## État

- [x] **Étape 1 :** pièce, bibliothèques, agencement, visite
- [x] **Étape 2 :** livres, scan des codes-barres, rangement
- [x] **Étape 3 :** import PDF et EPUB, sauvegarde
- [x] **Étape 4 :** décorations, portes, fenêtres, éclairage

## Lancer

Téléchargez l'AppImage de la [dernière version](https://github.com/Sousoute/Ma-Bibliotheque/releases/latest), puis :

```sh
chmod +x Ma_Bibliotheque-*-x86_64.AppImage
./Ma_Bibliotheque-*-x86_64.AppImage
```

Il faut Ubuntu 22.04, Debian 12 ou plus récent, et une carte graphique compatible Vulkan. Si le système signale l'absence de FUSE, ajoutez `--appimage-extract-and-run`.

## Commandes

| Construire | |
|---|---|
| Clic, puis glisser | choisir, déplacer un meuble ou un objet |
| Clic droit, molette enfoncée, molette | tourner, décaler, zoomer |
| R, Ctrl+D, Suppr | tourner de 90°, dupliquer, supprimer |
| Ctrl+Z, Ctrl+Y | annuler, rétablir |

Dans l'onglet Livres : glisser un livre le change d'étagère, Suppr le renvoie dans « À ranger », Échap annule.

En visite : ZQSD ou flèches pour marcher, souris pour regarder, Maj pour courir, clic pour prendre un livre, Échap pour quitter.

Importer des PDF ou des EPUB : depuis l'onglet Livres, ou `./Ma_Bibliotheque-*-x86_64.AppImage livre.pdf`. L'onglet Données sauvegarde et restaure toute la bibliothèque dans un seul fichier ZIP.

L'onglet Décor contient les objets à poser et l'import de modèles GLB ou glTF. La lumière et l'affichage allégé se règlent dans l'onglet Pièce.

Tout est enregistré automatiquement dans `~/.local/share/bibliotheque-3d/`. Seul l'ISBN des livres ajoutés est envoyé, à la BnF et à Open Library, pour trouver leur fiche.

## Développer

```sh
cargo run --release
cargo test
empaquetage/construire-appimage.sh
```

Pour publier une version : changer `version` dans `Cargo.toml`, écrire les nouveautés dans `docs/versions/<version>.md`, puis envoyer sur `main`. GitHub teste, construit l'AppImage et publie la Release.

Conception et plans : `docs/superpowers/`.
