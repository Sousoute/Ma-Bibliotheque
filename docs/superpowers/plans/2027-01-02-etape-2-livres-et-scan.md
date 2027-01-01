# Étape 2 : livres, scan et rangement, plan de réalisation

**But :** scanner ses livres, compléter leur fiche, les ranger sur les étagères en 3D et les montrer en visite.

**Conception :** `docs/superpowers/specs/2027-01-01-bibliotheque-3d-design.md`, section 4 et 5.

**Architecture :** les livres et leur place font partie de `Projet` : annulation et enregistrement existants s'appliquent donc à eux. Les fiches sont partagées (`Arc`) pour que l'historique reste léger avec 1 000 livres. Chaque étagère n'est qu'un seul objet 3D, avec une seule texture pour toutes ses tranches.

## Décisions

- Base passée en version 2 : la version 0.1.0 refuse de l'ouvrir au lieu d'y perdre les livres.
- BnF et Open Library sont interrogées en même temps ; la BnF l'emporte, Open Library complète et fournit la couverture.
- Une recherche ne remplace jamais un champ déjà rempli à la main.
- Hauteur réelle donnée par la BnF ; épaisseur calculée d'après le nombre de pages.
- Une douchette réglée en QWERTY sur un poste AZERTY envoie `çè_…` : ces caractères sont reconvertis en chiffres.
- Retirer ou réduire un meuble renvoie les livres en trop dans « À ranger ».

## Points de vigilance

1. Réseau absent ou lent : le livre est créé quand même, l'affichage ne se fige pas.
2. Le même code-barres reste devant la webcam : il ne compte qu'une fois.
3. Fermeture pendant une saisie : le texte tapé est enregistré.
4. Données de l'étape 1 : ouvertes sans perte.
5. Webcam absente ou déjà utilisée : message clair.

## Tâches

- [x] **1. ISBN** (`src/isbn.rs`) : `normaliser(&str) -> Result<String, Erreur>`.
- [x] **2. Livres** (`src/livres.rs`) : `Livre`, dimensions, ordre de classement.
- [x] **3. Rangement** (`src/rangement.rs`) : `placer`, `retirer`, `ranger_nouveaux`, `tout_ranger`, `renvoyer_les_exces`.
- [x] **4. Notices** (`src/notices.rs`) : lecture BnF et Open Library, `chercher`.
- [x] **5. Code-barres** (`src/codebarres.rs`) et webcam (`src/app/webcam.rs`).
- [x] **6. Tranches et couvertures** (`src/tranches.rs`).
- [x] **7. Panneau Livres, scène et visite** (`src/app/`).
- [x] **8. Version 0.2.0.**
