# Étape 1 : pièce et visite, plan de réalisation

**But :** construire une pièce, y agencer des bibliothèques, enregistrer, et s'y promener en plein écran, depuis une AppImage.

**Architecture :** une bibliothèque Rust sans 3D (`modele`, `historique`, `stockage`, `meubles`, `textures`) entièrement testable ; un binaire Bevy (`app/`) qui affiche ce modèle et le modifie. Le modèle est la seule source de vérité : la scène 3D en est toujours déduite.

**Technique :** Rust 2024, Bevy 0.20.1, bevy_egui 0.43.2, rusqlite 0.44.

**Conception :** `docs/superpowers/specs/2027-01-01-bibliotheque-3d-design.md`

## Contraintes générales

- Pièce de 2 à 20 m de côté, de 2 à 6 m de haut ; chaque mur se règle séparément.
- Neuf matières et cinq styles de bibliothèque, générés par calcul.
- Annuler et rétablir : 100 actions au moins. Un glissement compte pour une action.
- Données dans `~/.local/share/bibliotheque-3d/`, enregistrées après chaque action.
- Interface en français. AppImage x86_64 pour glibc 2.35. Vulkan requis, message clair sinon.
- Sans réseau à cette étape.

## Points de vigilance

1. Pièce rétrécie sous des meubles déjà posés : refusée avec explication, rien n'est supprimé.
2. Base illisible ou d'une version future : jamais écrasée, message clair.
3. Meuble tourné à 90° : chevauchement et alignement calculés sur son emprise tournée.
4. Image personnelle supprimée ou illisible : la couleur de la surface reste affichée, sans plantage.
5. Entrée en visite dans une pièce encombrée : départ sur un point libre.

## Tâches

- [x] **1. Modèle** (`src/modele.rs`) : `Projet`, `Piece`, `Surface`, `Matiere`, `Bibliotheque`, `Style` ; `Projet::placement_valide`, `Projet::redimensionner_piece`, `aligner`, `place_libre`. Tests : limites, chevauchement tourné, alignement mur et grille, rétrécissement refusé.
- [x] **2. Historique** (`src/historique.rs`) : `Historique::{noter, annuler, retablir}`. Tests : 150 actions, action sans effet ignorée, branche abandonnée.
- [x] **3. Stockage** (`src/stockage.rs`) : `Stockage::{ouvrir, charger, enregistrer, importer_image}`. Tests : aller-retour, base corrompue intacte, version future refusée.
- [x] **4. Meubles** (`src/meubles.rs`) : `construire(&Bibliotheque) -> Vec<Bloc>`. Tests : tout bloc reste dans l'emprise, nombre d'étagères exact, pour chaque style.
- [x] **5. Textures** (`src/textures.rs`) : `generer(Matiere) -> Vec<u8>`. Tests : taille, déterminisme, neuf matières distinctes.
- [x] **6. Scène 3D** (`src/app/scene.rs`) : pièce, meubles, éclairage déduits du modèle.
- [x] **7. Éditeur** (`src/app/editeur.rs`, `src/app/camera.rs`) : panneaux, vues libre et de dessus, glisser, tourner, dupliquer, supprimer, rouge si impossible.
- [x] **8. Visite** (`src/app/visite.rs`) : plein écran, ZQSD et flèches, souris, collisions. Test : `deplacer` glisse le long des obstacles.
- [x] **9. AppImage** (`empaquetage/`) : construction, lancement depuis l'AppImage, glibc vérifiée.

Chaque tâche testable commence par son test ; les tâches 6 à 9 sont en plus contrôlées par captures d'écran et pilotage réel de la fenêtre.
