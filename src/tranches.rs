//! Dessin des tranches : titre et auteur, sur une image par étagère.

use std::sync::LazyLock;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};

use crate::{livres::Livre, modele::Couleur};

static POLICE: LazyLock<FontRef<'static>> = LazyLock::new(|| {
    FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).expect("police intégrée")
});

/// Pixels par mètre.
const DENSITE: f32 = 2000.0;
const COTE_MAX: f32 = 8192.0;

pub struct Planche {
    pub octets: Vec<u8>,
    pub largeur: u32,
    pub hauteur: u32,
    /// Pour chaque livre : u min, u max, v du haut (le bas est à 1).
    pub places: Vec<[f32; 3]>,
}

fn largeur_texte(texte: &str, taille: f32) -> f32 {
    let p = POLICE.as_scaled(PxScale::from(taille));
    let mut precedent = None;
    texte
        .chars()
        .map(|c| {
            let g = p.glyph_id(c);
            let crenage = precedent.map_or(0.0, |a| p.kern(a, g));
            precedent = Some(g);
            crenage + p.h_advance(g)
        })
        .sum()
}

/// Réduit le texte, puis le coupe, pour qu'il tienne dans `place`.
fn ajuster(texte: &str, taille: f32, mini: f32, place: f32) -> Option<(String, f32)> {
    let l = largeur_texte(texte, taille);
    if l <= place {
        return Some((texte.into(), taille));
    }
    let reduite = (taille * place / l).max(mini.min(taille));
    if largeur_texte(texte, reduite) <= place + 0.5 {
        return Some((texte.into(), reduite));
    }
    let mut coupe: Vec<char> = texte.chars().collect();
    while coupe.len() > 3 {
        coupe.pop();
        let essai = format!("{}…", coupe.iter().collect::<String>().trim_end());
        if largeur_texte(&essai, reduite) <= place {
            return Some((essai, reduite));
        }
    }
    None
}

/// Couleur d'encre lisible sur une reliure.
pub fn encre([r, v, b]: Couleur) -> Couleur {
    let clarte = 0.299 * r as f32 + 0.587 * v as f32 + 0.114 * b as f32;
    if clarte > 140.0 {
        [34, 28, 24]
    } else {
        [250, 243, 226]
    }
}

struct Zone {
    x: usize,
    l: usize,
    haut: usize,
    h: usize,
}

/// Écrit de bas en haut, comme sur les livres français. `depart` est compté
/// depuis le bas de la tranche.
fn ecrire(
    octets: &mut [u8],
    largeur: usize,
    z: &Zone,
    texte: &str,
    taille: f32,
    depart: f32,
    couleur: Couleur,
) {
    let p = POLICE.as_scaled(PxScale::from(taille));
    // Centre la hauteur des majuscules dans l'épaisseur.
    let base = z.l as f32 / 2.0 + taille * 0.26;
    let mut avance = depart;
    let mut precedent = None;
    for c in texte.chars() {
        let id = p.glyph_id(c);
        if let Some(a) = precedent {
            avance += p.kern(a, id);
        }
        precedent = Some(id);
        let g = id.with_scale_and_position(PxScale::from(taille), point(avance, base));
        avance += p.h_advance(id);
        let Some(contour) = POLICE.outline_glyph(g) else {
            continue;
        };
        let b = contour.px_bounds();
        contour.draw(|gx, gy, couverture| {
            let (le_long, travers) = (b.min.x + gx as f32, b.min.y + gy as f32);
            if le_long < 0.0 || travers < 0.0 || travers >= z.l as f32 || le_long >= z.h as f32 {
                return;
            }
            let x = z.x + travers as usize;
            let y = z.haut + z.h - 1 - le_long as usize;
            // Police fine : on renforce le trait pour la lire de loin.
            let force = (couverture * 1.6).min(1.0);
            let i = (y * largeur + x) * 4;
            for k in 0..3 {
                let fond = octets[i + k] as f32;
                octets[i + k] = (fond + (couleur[k] as f32 - fond) * force) as u8;
            }
        });
    }
}

pub fn planche(livres: &[&Livre]) -> Planche {
    let total: f32 = livres.iter().map(|l| l.dimensions().0).sum();
    let densite = DENSITE.min((COTE_MAX - 2.0 * livres.len() as f32) / total.max(0.01));
    let px = |m: f32| ((m * densite) as usize).max(4);
    let tailles: Vec<(usize, usize)> = livres
        .iter()
        .map(|l| {
            let (e, h, _) = l.dimensions();
            (px(e), px(h))
        })
        .collect();
    let largeur = tailles.iter().map(|t| t.0).sum::<usize>().max(4);
    let hauteur = tailles.iter().map(|t| t.1).max().unwrap_or(4);
    let mut octets = vec![255; largeur * hauteur * 4];
    let mut places = Vec::with_capacity(livres.len());
    let mut x = 0;
    for (livre, (l, h)) in livres.iter().zip(tailles) {
        let z = Zone {
            x,
            l,
            haut: hauteur - h,
            h,
        };
        let fond = livre.couleur;
        let encre = encre(fond);
        let filets = [h * 5 / 100, h * 95 / 100];
        for y in 0..hauteur {
            for dx in 0..l {
                // Dos légèrement bombé, et un filet en tête et en pied.
                let t = (dx as f32 + 0.5) / l as f32 * 2.0 - 1.0;
                let ombre = 1.0 - 0.28 * t * t * t.abs();
                let i = (y * largeur + x + dx) * 4;
                let filet = y >= z.haut && filets.contains(&(y - z.haut));
                for k in 0..3 {
                    let c = if filet {
                        fond[k] as f32 * 0.5 + encre[k] as f32 * 0.5
                    } else {
                        fond[k] as f32
                    };
                    octets[i + k] = (c * ombre) as u8;
                }
            }
        }
        let titre = livre.titre_affiche();
        let auteur = livre.auteur.split(',').next().unwrap_or_default().trim();
        let taille = (l as f32 * 0.78).min(0.0105 * densite);
        let mini = taille * 0.62;
        let utile = h as f32 * 0.84;
        let marge = h as f32 * 0.08;
        let nom = (!auteur.is_empty())
            .then(|| ajuster(auteur, taille * 0.8, mini, utile * 0.38))
            .flatten();
        let pris = nom
            .as_ref()
            .map_or(0.0, |(t, s)| largeur_texte(t, *s) + taille * 0.9);
        if let Some((t, s)) = ajuster(&titre, taille, mini, utile - pris) {
            ecrire(&mut octets, largeur, &z, &t, s, marge, encre);
        }
        if let Some((t, s)) = nom {
            let depart = h as f32 - marge - largeur_texte(&t, s);
            ecrire(&mut octets, largeur, &z, &t, s, depart, encre);
        }
        places.push([
            (x as f32 + 0.5) / largeur as f32,
            ((x + l) as f32 - 0.5) / largeur as f32,
            z.haut as f32 / hauteur as f32,
        ]);
        x += l;
    }
    Planche {
        octets,
        largeur: largeur as u32,
        hauteur: hauteur as u32,
        places,
    }
}

/// Couleur dominante d'une couverture, en préférant les teintes vives au
/// blanc du papier.
pub fn dominante(rgb: impl Iterator<Item = [u8; 3]>) -> Option<Couleur> {
    let mut cases = vec![(0.0_f32, [0.0_f32; 3]); 512];
    for [r, v, b] in rgb {
        let (max, min) = (r.max(v).max(b) as f32, r.min(v).min(b) as f32);
        let vivacite = (max - min) / max.max(1.0);
        let poids = 0.15 + vivacite * (max / 255.0);
        let case = &mut cases[(r as usize >> 5) << 6 | (v as usize >> 5) << 3 | b as usize >> 5];
        case.0 += poids;
        for (s, c) in case.1.iter_mut().zip([r, v, b]) {
            *s += c as f32 * poids;
        }
    }
    let (poids, somme) = cases.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    (poids > 0.0).then(|| somme.map(|s| (s / poids).round() as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn livre(titre: &str, auteur: &str) -> Livre {
        Livre {
            titre: titre.into(),
            auteur: auteur.into(),
            ..Livre::new(None)
        }
    }

    #[test]
    fn dessine_titres_longs_et_vides_sans_deborder() {
        let livres = [
            livre("Le Petit Prince", "Antoine de Saint-Exupéry"),
            livre("", ""),
            livre(&"Un titre sans fin ".repeat(20), &"Auteur ".repeat(30)),
            livre("戦争と平和 😀", "Ω"),
            Livre {
                pages: Some(1),
                hauteur: Some(1),
                ..livre("Mince", "A")
            },
        ];
        let p = planche(&livres.iter().collect::<Vec<_>>());
        assert_eq!(p.octets.len(), (p.largeur * p.hauteur * 4) as usize);
        assert_eq!(p.places.len(), 5);
        assert!(p.places.windows(2).all(|w| w[0][1] < w[1][0]));
        assert!(planche(&[]).octets.len() >= 16);
    }

    #[test]
    fn l_image_reste_acceptable_pour_la_carte_graphique() {
        let gros = Livre {
            pages: Some(5000),
            ..livre("Gros", "")
        };
        let p = planche(&vec![&gros; 200]);
        assert!(p.largeur <= 8192);
    }

    #[test]
    fn la_dominante_prefere_la_couleur_au_blanc() {
        let pixels = (0..100).map(|i| {
            if i < 60 {
                [250, 250, 250]
            } else {
                [200, 20, 30]
            }
        });
        assert_eq!(dominante(pixels), Some([200, 20, 30]));
        assert_eq!(dominante(std::iter::empty()), None);
    }
}
