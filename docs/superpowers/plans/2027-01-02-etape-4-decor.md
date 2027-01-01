# Étape 4 : décor, lumière et qualité, plan de réalisation

**But :** décorer la pièce, poser portes et fenêtres, choisir la lumière, importer ses modèles 3D, et rester fluide sur une machine modeste. Dernière étape avant publication.

**Conception :** `docs/superpowers/specs/2027-01-01-bibliotheque-3d-design.md`, sections 3 et 8.

## Décisions

- Un décor est soit au sol, soit accroché à un mur. Il suit les règles des meubles : collisions, aimant, annulation, redimensionnement de la pièce. Seul le tapis se glisse sous le reste.
- Un cadre peut se trouver au-dessus d'un meuble bas : les collisions tiennent compte de la hauteur.
- Formes dessinées par calcul, comme les meubles. L'horloge donne l'heure.
- Les modèles glTF/GLB sont lus et vérifiés par l'application, puis gardés en un seul fichier. Plus de 50 Mo ou de 1,5 million de triangles : refus expliqué.
- La qualité d'affichage dépend de l'ordinateur, pas de la bibliothèque : elle n'entre pas dans la sauvegarde.
- Base en version 4.

## Points de vigilance

1. Modèle abîmé, sans surface, compressé en Draco, ou aux dimensions absurdes.
2. Rétrécir la pièce ou la baisser avec des objets aux murs.
3. Réduire un mur sous la largeur d'une fenêtre.
4. Données des versions précédentes sans décor.
5. Beaucoup de lampes sur une petite carte graphique.

## Tâches

- [x] **1. Modèle** (`src/modele.rs`, `src/decors.rs`) : `Decor`, placement, formes.
- [x] **2. Modèles importés** (`src/modeles3d.rs`).
- [x] **3. Scène, lumière, qualité** (`src/app/decor.rs`, `src/app/reglages.rs`).
- [x] **4. Panneau Décor, sauvegarde, version 1.0.0 et publication.**
