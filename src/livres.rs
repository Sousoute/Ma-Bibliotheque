//! Un livre : sa fiche, ses dimensions et sa place dans un classement.

use serde::{Deserialize, Serialize};

use crate::{fichiers::Fichier, modele::Couleur};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Statut {
    #[default]
    ALire,
    EnCours,
    Lu,
}

impl Statut {
    pub const TOUS: [Statut; 3] = [Self::ALire, Self::EnCours, Self::Lu];

    pub fn nom(self) -> &'static str {
        match self {
            Self::ALire => "À lire",
            Self::EnCours => "En cours",
            Self::Lu => "Lu",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Livre {
    pub id: u32,
    pub isbn: Option<String>,
    pub titre: String,
    pub auteur: String,
    pub editeur: String,
    pub annee: String,
    pub pages: Option<u32>,
    /// Hauteur en millimètres, quand elle est connue.
    pub hauteur: Option<u32>,
    pub genre: String,
    pub niveau: String,
    pub themes: String,
    pub statut: Statut,
    /// « Mon mot », affiché en visite.
    pub mot: String,
    /// Nom d'un fichier du dossier `couvertures`.
    pub couverture: Option<String>,
    pub couleur: Couleur,
    /// PDF et EPUB rattachés.
    pub fichiers: Vec<Fichier>,
}

/// Couleurs de reliure, en attendant une couverture.
const RELIURES: [Couleur; 10] = [
    [122, 38, 40],
    [32, 66, 92],
    [44, 84, 62],
    [178, 126, 48],
    [84, 50, 86],
    [222, 210, 184],
    [40, 42, 50],
    [168, 82, 48],
    [74, 112, 124],
    [140, 124, 96],
];

fn melange(texte: &str) -> u32 {
    texte
        .bytes()
        .fold(0x811C_9DC5, |h, o| (h ^ o as u32).wrapping_mul(0x0100_0193))
}

impl Livre {
    pub fn new(isbn: Option<String>) -> Self {
        let graine = melange(isbn.as_deref().unwrap_or("sans code"));
        Self {
            couleur: RELIURES[graine as usize % RELIURES.len()],
            isbn,
            ..Self::default()
        }
    }

    pub fn titre_affiche(&self) -> String {
        match (self.titre.trim(), &self.isbn) {
            ("", Some(isbn)) => format!("ISBN {isbn}"),
            ("", None) => "Sans titre".into(),
            (titre, _) => titre.into(),
        }
    }

    /// (épaisseur, hauteur, largeur) en mètres.
    pub fn dimensions(&self) -> (f32, f32, f32) {
        let hauteur = match self.hauteur {
            Some(mm) => (mm as f32 / 1000.0).clamp(0.08, 0.42),
            // Formats courants, du poche au grand format.
            None => {
                let graine = melange(self.isbn.as_deref().unwrap_or(&self.titre)) >> 8;
                [0.178, 0.178, 0.19, 0.205][graine as usize % 4]
            }
        };
        let epaisseur = (self.pages.unwrap_or(220) as f32 * 0.000_055 + 0.003).clamp(0.006, 0.08);
        // Les grands formats, souvent des albums, sont moins élancés.
        let proportion = if hauteur > 0.26 { 0.76 } else { 0.63 };
        (epaisseur, hauteur, hauteur * proportion)
    }
}

/// Texte sans accents ni majuscules, pour chercher et classer.
pub fn simplifier(texte: &str) -> String {
    let mut sortie = String::with_capacity(texte.len());
    for c in texte.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => sortie.push('a'),
            'é' | 'è' | 'ê' | 'ë' => sortie.push('e'),
            'î' | 'ï' | 'í' => sortie.push('i'),
            'ô' | 'ö' | 'ó' | 'õ' => sortie.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => sortie.push('u'),
            'ç' => sortie.push('c'),
            'ñ' => sortie.push('n'),
            'œ' => sortie.push_str("oe"),
            'æ' => sortie.push_str("ae"),
            '’' => sortie.push('\''),
            _ => sortie.push(c),
        }
    }
    sortie
}

/// Aligne les nombres, pour que le tome 2 précède le tome 10.
fn nombres_alignes(texte: &str) -> String {
    let mut sortie = String::new();
    let mut nombre = String::new();
    for c in texte.chars().chain(['\0']) {
        if c.is_ascii_digit() {
            nombre.push(c);
            continue;
        }
        if !nombre.is_empty() {
            sortie += &format!("{nombre:0>6}");
            nombre.clear();
        }
        if c != '\0' {
            sortie.push(c);
        }
    }
    sortie
}

fn cle_titre(l: &Livre) -> String {
    let titre = nombres_alignes(&simplifier(&l.titre_affiche()));
    for article in ["le ", "la ", "les ", "l'", "un ", "une ", "des "] {
        if let Some(reste) = titre.strip_prefix(article) {
            return reste.trim().into();
        }
    }
    titre
}

/// Nom de famille : le dernier mot du premier auteur.
fn cle_auteur(l: &Livre) -> String {
    let auteur = simplifier(l.auteur.split(',').next().unwrap_or_default());
    let nom = auteur.split_whitespace().next_back().unwrap_or_default();
    format!("{nom} {auteur}")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Critere {
    #[default]
    Auteur,
    Titre,
    Genre,
    Niveau,
}

impl Critere {
    pub const TOUS: [Critere; 4] = [Self::Auteur, Self::Titre, Self::Genre, Self::Niveau];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Auteur => "auteur",
            Self::Titre => "titre",
            Self::Genre => "genre",
            Self::Niveau => "niveau",
        }
    }

    /// Clé de classement ; les fiches incomplètes vont à la fin.
    pub fn cle(self, l: &Livre) -> impl Ord + use<> {
        let premier = match self {
            Self::Auteur => cle_auteur(l),
            Self::Titre => cle_titre(l),
            Self::Genre => simplifier(&l.genre),
            // De la 6e à la 3e.
            Self::Niveau => match l.niveau.trim() {
                "6e" => "1".into(),
                "5e" => "2".into(),
                "4e" => "3".into(),
                "3e" => "4".into(),
                autre => simplifier(autre),
            },
        };
        let vide = premier.trim().is_empty();
        (vide, premier, cle_auteur(l), cle_titre(l), l.id)
    }
}

/// Tous les mots cherchés doivent apparaître quelque part dans la fiche.
pub fn correspond(l: &Livre, recherche: &str) -> bool {
    let fiche = simplifier(&format!(
        "{} {} {} {} {} {} {}",
        l.titre,
        l.auteur,
        l.editeur,
        l.genre,
        l.niveau,
        l.themes,
        l.isbn.as_deref().unwrap_or_default()
    ));
    simplifier(recherche)
        .split_whitespace()
        .all(|mot| fiche.contains(mot))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn livre(id: u32, titre: &str, auteur: &str, niveau: &str) -> Livre {
        Livre {
            id,
            titre: titre.into(),
            auteur: auteur.into(),
            niveau: niveau.into(),
            ..Livre::new(None)
        }
    }

    fn ordre(c: Critere, livres: &[Livre]) -> Vec<u32> {
        let mut v: Vec<&Livre> = livres.iter().collect();
        v.sort_by_cached_key(|l| c.cle(l));
        v.iter().map(|l| l.id).collect()
    }

    #[test]
    fn classe_comme_une_bibliotheque() {
        let livres = [
            livre(1, "L'Étranger", "Albert Camus", "3e"),
            livre(2, "Le Petit Prince", "Antoine de Saint-Exupéry", "6e"),
            livre(3, "Électre", "Jean Giraudoux", "4e"),
            livre(4, "La Peste", "Albert Camus", ""),
            livre(5, "", "", ""),
        ];
        assert_eq!(ordre(Critere::Auteur, &livres), [1, 4, 3, 2, 5]);
        assert_eq!(ordre(Critere::Titre, &livres)[..4], [3, 1, 4, 2]);
        assert_eq!(ordre(Critere::Niveau, &livres)[..3], [2, 3, 1]);
    }

    #[test]
    fn les_tomes_se_suivent() {
        let livres = [
            livre(1, "Naruto 10", "Kishimoto", ""),
            livre(2, "Naruto 2", "Kishimoto", ""),
            livre(3, "Naruto 1", "Kishimoto", ""),
        ];
        assert_eq!(ordre(Critere::Titre, &livres), [3, 2, 1]);
        assert_eq!(ordre(Critere::Auteur, &livres), [3, 2, 1]);
    }

    #[test]
    fn la_recherche_ignore_accents_et_ordre() {
        let l = livre(1, "L’Étranger", "Albert Camus", "3e");
        assert!(correspond(&l, "camus etranger"));
        assert!(correspond(&l, "l'étr"));
        assert!(correspond(&l, ""));
        assert!(!correspond(&l, "camus peste"));
    }

    #[test]
    fn les_dimensions_restent_plausibles() {
        let mut l = Livre {
            pages: Some(113),
            hauteur: Some(180),
            ..Livre::new(None)
        };
        let (e, h, _) = l.dimensions();
        assert!((h - 0.18).abs() < 1e-6 && (0.008..0.011).contains(&e));
        (l.pages, l.hauteur) = (Some(1_000_000), Some(9000));
        let (e, h, _) = l.dimensions();
        assert!(e <= 0.08 && h <= 0.42);
    }
}
