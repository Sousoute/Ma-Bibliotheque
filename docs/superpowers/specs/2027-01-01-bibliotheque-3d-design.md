# Bibliothèque 3D : document de conception

Date : 1er janvier 2027. Statut : **validé**.

Repères : **[Vous]** = demandé par vous. **[Choix]** = ma proposition, modifiable.

## 1. Intention

- **[Vous]** Construire sa propre bibliothèque en 3D, y ranger ses vrais livres et la montrer à ses élèves et à ses amis.
- **[Vous]** L'application est écrite en Rust, reste locale et se distribue en AppImage pour Linux.

**Réussite :** vous lancez un seul fichier, vous construisez une pièce qui vous ressemble, vous scannez vos livres, puis vous projetez la visite.

**Échec, même si tout fonctionne :** une visite saccadée, un travail de rangement perdu, ou un éditeur si pénible que la pièce reste vide.

## 2. Périmètre

**Inclus :** éditeur de pièce, meubles, décorations, livres, scan, import PDF/EPUB, mode Visite, AppImage.

**Exclu de la première version [Choix] :** mise en ligne, comptes, prêts, lecture intégrée des PDF/EPUB, scan par téléphone, plusieurs pièces reliées, Windows et Mac.

## 3. Construire

### Pièce
- **[Vous]** Sol, murs et plafond personnalisables.
- **[Choix]** Pièce rectangulaire, de 2 à 20 m de côté et de 2 à 6 m de haut. Chaque mur se règle séparément.
- **[Choix]** Matières fournies : parquet, carrelage, pierre, moquette, peinture, papier peint, brique, bois, poutres. Couleur ajustable et image personnelle possible.
- **[Choix]** Portes et fenêtres décoratives, posées sur les murs. Lumière du jour ou du soir, plus les lampes du décor.

### Bibliothèques
- **[Vous]** Type et agencement au choix.
- **[Choix]** Cinq styles : classique en bois, moderne, industriel, échelle, vitrine.
- **[Choix]** Largeur, hauteur, profondeur, nombre d'étagères, matière et couleur réglables. Les meubles sont générés par calcul, et non étirés, pour garder des proportions justes.

### Agencement **[Choix]**
- Vue de dessus et vue libre.
- Déplacer, tourner, dupliquer, supprimer, avec alignement aux murs et à une grille désactivable.
- Un objet qui en chevauche un autre ou sort de la pièce est signalé en rouge et ne peut pas être posé.
- Annuler et rétablir : 100 actions au moins.
- Supprimer un meuble ne supprime jamais ses livres : ils retournent dans « À ranger ».

### Décorations
- **[Choix]** Catalogue de départ : plante, fauteuil, table, lampe, tapis, cadre avec image personnelle, globe, horloge, buste, échelle.
- **[Choix]** Import de modèles glTF/GLB, copiés dans les données de l'application. Un fichier illisible ou de plus de 50 Mo est refusé avec une explication.

## 4. Livres

### Ajouter un livre
- **[Vous]** Scan du code-barres.
- **[Choix]** Trois entrées : webcam, douchette USB (elle se comporte comme un clavier), saisie de l'ISBN.
- **[Choix]** L'ISBN est contrôlé par sa clé. Les ISBN-10 sont convertis en ISBN-13. Un code-barres qui n'est pas un ISBN est refusé clairement.
- **[Choix]** Un doublon est signalé, avec la possibilité d'ajouter un second exemplaire.
- **[Choix]** Scan en série : les livres s'accumulent dans « À ranger ».

### Trouver la fiche **[Choix]**
- Ordre de recherche : BnF, puis Open Library. Les couvertures viennent d'Open Library.
- Seul l'ISBN est envoyé. Les réponses sont conservées localement.
- Sans réseau ou sans résultat, le livre est créé avec son ISBN, à compléter à la main ou plus tard.
- Google Books est écarté par défaut, car son quota sans clé n'est pas fiable.

### Fiche
- Titre, auteur, éditeur, année, pages, genre, niveau de classe, thèmes, statut de lecture, couverture.
- **[Choix]** « Mon mot » : votre commentaire personnel, affiché en visite.
- **[Vous]** Pas de mode privé : tous les livres rangés et toutes les fiches sont visibles par tous, sans réglage de visibilité ni choix du public.

### Apparence et rangement
- **[Choix]** Épaisseur calculée d'après le nombre de pages. Titre et auteur sur la tranche, dont la couleur est tirée de la couverture. Une couverture simple est générée s'il n'y en a pas.
- **[Choix]** Rangement à la main, ou automatique par auteur, titre, genre ou niveau. Le rangement automatique s'annule d'un coup. Les livres qui ne tiennent pas restent dans « À ranger ».
- **[Choix]** Une vue liste avec recherche ; choisir un livre y conduit dans la pièce.

### PDF et EPUB
- **[Vous]** Import des deux formats.
- **[Choix]** Le fichier est copié dans les données de l'application. Titre, auteur et ISBN sont lus s'ils existent, et vous confirmez le rattachement ou la création du livre.
- **[Choix]** Un fichier s'ouvre dans votre lecteur habituel. L'application ne contourne aucun DRM.
- **[Choix]** L'ouverture des fichiers se fait depuis l'éditeur, pas pendant la visite.

## 5. Visiter

- **[Vous]** La visite montre toute la bibliothèque, à l'identique pour tous.
- **[Choix]** Plein écran. Déplacement au clavier (ZQSD ou flèches) et à la souris, sans traverser les meubles.
- **[Choix]** Un clic sort le livre du rayon : couverture, titre, auteur, « Mon mot ». Textes lisibles depuis le fond d'une classe.
- **[Choix]** Échap ramène à l'éditeur.

## 6. Données **[Choix]**

- Tout est dans `~/.local/share/bibliotheque-3d/` : base SQLite, couvertures, modèles et fichiers importés. Une nouvelle version de l'AppImage ne les touche pas.
- Enregistrement automatique après chaque action.
- Sauvegarde et restauration dans une archive unique. La restauration vérifie l'archive avant de remplacer quoi que ce soit, et garde une copie de l'état précédent.

## 7. Approches envisagées

| | Avantage | Inconvénient | Décision |
|---|---|---|---|
| A. Application en ligne | Vitrine visible partout | Hébergement, fichiers exposés | Écartée |
| B. Application locale + vitrine publiée | Élèves chez eux, fichiers protégés | Publication manuelle | Écartée, bien que je l'aie d'abord conseillée |
| **C. Entièrement locale** | Simple, privée, sans hébergement | Visible seulement sur place | **Retenue par vous** |

Moteur **[Choix]** : **Bevy**, natif en Rust. Une interface web avec three.js serait plus rapide à faire, mais la 3D serait en JavaScript. Écrire un moteur sur mesure coûterait trop cher sans rien apporter ici.

## 8. Technique **[Choix]**

- Bevy 0.20 et bevy_egui 0.43 (versions compatibles vérifiées), rxing pour les codes-barres, V4L pour la webcam, rusqlite pour les données, epub et lopdf pour les métadonnées.
- Règles métier (ISBN, rangement, annulation, données) séparées de la 3D, pour être testées seules.
- Réseau, webcam et imports s'exécutent hors de la boucle d'affichage : l'image ne se fige pas.
- Interface entièrement en français.
- AppImage x86_64, compilée pour glibc 2.35 (Ubuntu 22.04, Debian 12 et plus récents). Carte graphique compatible Vulkan requise, avec un message clair si elle manque.
- Objectif : 60 images/s avec 1 000 livres sur une puce graphique intégrée récente ; réglage de qualité « légère » pour les machines plus faibles.

## 9. Étapes

Chaque étape donne une AppImage utilisable.

1. **Pièce et visite :** pièce, bibliothèques, agencement, annulation, enregistrement, promenade.
2. **Livres :** fiches, scan, rangement, liste.
3. **PDF et EPUB :** import, rattachement, ouverture externe, sauvegarde et restauration.
4. **Décor et finitions :** catalogue, import glTF/GLB, portes, fenêtres, lumières, réglages de qualité.

## 10. Vérification

- Tests automatiques des règles métier, avec priorité à l'enregistrement et à l'annulation : aucun livre ni aucun rangement ne doit être perdu.
- Captures d'écran de la 3D avec un rendu logiciel.
- **À tester sur votre machine :** webcam, douchette, fluidité réelle, projection.

## 11. Risques

- **Bases de livres :** à l'étape 2, la BnF a fourni de vraies notices, mais elle ne répond pas toujours depuis l'environnement de développement. Open Library prend alors le relais, avec des fiches moins complètes. Des livres manqueront, d'où la saisie manuelle.
- **Code-barres à la webcam :** une webcam à mise au point fixe lit mal de près. La douchette est plus fiable pour de grandes quantités.
- **Poste du collège :** il peut interdire les AppImage ou manquer de Vulkan. Le plus sûr est de projeter depuis votre propre ordinateur.

## 12. Laissé au développeur

Dessin précis des meubles et des icônes, organisation interne du code, schéma de la base, raccourcis autres que ceux cités.
