# Étape 3 : PDF, EPUB et sauvegarde, plan de réalisation

**But :** rattacher ses PDF et EPUB à ses livres, les ouvrir depuis l'éditeur, et mettre toute la bibliothèque à l'abri dans un seul fichier.

**Conception :** `docs/superpowers/specs/2027-01-01-bibliotheque-3d-design.md`, sections 4 et 6.

## Décisions

- Le fichier est reconnu à son contenu, pas à son extension.
- Il est copié dans `fichiers/<empreinte>/<nom>` : deux imports du même fichier n'occupent qu'une place.
- L'application propose un rattachement (même ISBN, ou même titre et auteur), l'utilisateur décide.
- Une sauvegarde est un ZIP ordinaire, écrit à côté de sa destination, relu, puis seulement mis en place.
- La restauration vérifie tout avant de toucher aux données, n'efface aucun fichier, s'annule, et garde l'état précédent même après fermeture.
- Base en version 3, pour la même raison que la version 2.

## Points de vigilance

1. PDF protégé, abîmé, sans titre ou titré « Microsoft Word - … ».
2. EPUB piégé : archive démesurée, chemins sortant du dossier.
3. Disque plein ou destination refusée pendant une sauvegarde : l'ancienne sauvegarde reste intacte.
4. Archive tronquée, étrangère ou modifiée à la main : refus expliqué, rien ne change.
5. Lecteur de PDF absent : message clair.

## Tâches

- [x] **1. Fichiers** (`src/fichiers.rs`) : `analyser`, `importer`, `proposer`.
- [x] **2. Sauvegarde** (`src/sauvegarde.rs`) : `sauvegarder`, `lire`.
- [x] **3. Interface** : import, confirmation, ouverture, onglet Données.
