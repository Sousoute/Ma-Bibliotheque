//! Dessin des bibliothèques : chaque style est un assemblage de blocs, calculé
//! aux mesures demandées plutôt qu'étiré, pour garder des épaisseurs justes.
//!
//! Repère du meuble : x vers sa droite, y vers le haut depuis le sol, z vers
//! l'avant ; l'origine est au centre de son emprise au sol.

use crate::modele::{Bibliotheque, Style};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Partie {
    /// Prend la finition et la couleur choisies.
    Corps,
    /// Planche qui porte des livres ; même aspect que le corps.
    Etagere,
    Acier,
    Laiton,
    Verre,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bloc {
    pub partie: Partie,
    pub centre: [f32; 3],
    pub taille: [f32; 3],
    /// Inclinaison autour de l'axe x, en radians (positif : penche vers l'avant).
    pub inclinaison: f32,
}

/// Bloc défini par ses deux coins opposés.
fn bloc(partie: Partie, min: [f32; 3], max: [f32; 3]) -> Bloc {
    Bloc {
        partie,
        centre: [0, 1, 2].map(|i| (min[i] + max[i]) / 2.0),
        taille: [0, 1, 2].map(|i| max[i] - min[i]),
        inclinaison: 0.0,
    }
}

/// Hauteurs du dessus de chaque étagère, de bas en haut.
fn niveaux(b: &Bibliotheque, bas: f32, haut: f32) -> impl Iterator<Item = f32> + use<> {
    let (n, pas) = (b.etageres, (haut - bas) / b.etageres as f32);
    (0..n).map(move |i| bas + i as f32 * pas)
}

pub fn construire(b: &Bibliotheque) -> Vec<Bloc> {
    match b.style {
        Style::Classique => classique(b),
        Style::Moderne => moderne(b),
        Style::Industriel => industrielle(b),
        Style::Echelle => echelle(b),
        Style::Vitrine => vitrine(b),
    }
}

/// Caisson à plinthe et corniche. `avant` est la profondeur réservée devant.
fn caisson(b: &Bibliotheque, avant: f32) -> Vec<Bloc> {
    use Partie::*;
    let (l, h, p) = (b.largeur / 2.0, b.hauteur, b.profondeur / 2.0);
    let (ep, debord, plinthe, corniche) = (0.028, 0.02, 0.08, 0.05);
    let (cx, cz) = (l - debord, p - avant);
    let haut = h - corniche;
    let mut blocs = vec![
        bloc(Corps, [-cx, 0.0, -p], [-cx + ep, haut, cz]),
        bloc(Corps, [cx - ep, 0.0, -p], [cx, haut, cz]),
        bloc(Corps, [-cx + ep, plinthe, -p], [cx - ep, haut, -p + 0.01]),
        // Plinthe légèrement en retrait, corniche en deux ressauts.
        bloc(
            Corps,
            [-cx + ep, 0.0, cz - 0.03],
            [cx - ep, plinthe - ep, cz - 0.01],
        ),
        bloc(
            Corps,
            [-cx - 0.008, haut, -p],
            [cx + 0.008, haut + 0.02, cz + 0.008],
        ),
        bloc(Corps, [-l, haut + 0.02, -p], [l, h, p]),
    ];
    for y in niveaux(b, plinthe, haut) {
        blocs.push(bloc(
            Etagere,
            [-cx + ep, y - ep, -p + 0.01],
            [cx - ep, y, cz - 0.012],
        ));
    }
    blocs
}

fn classique(b: &Bibliotheque) -> Vec<Bloc> {
    let mut blocs = caisson(b, 0.02);
    // Montants en façade, qui encadrent les rayons.
    let (x, z) = (b.largeur / 2.0 - 0.02, b.profondeur / 2.0);
    for s in [-1.0, 1.0] {
        let (a, c) = (s * x, s * (x - 0.045));
        blocs.push(bloc(
            Partie::Corps,
            [a.min(c), 0.0, z - 0.02],
            [a.max(c), b.hauteur - 0.05, z - 0.008],
        ));
    }
    blocs
}

fn moderne(b: &Bibliotheque) -> Vec<Bloc> {
    use Partie::*;
    let (l, h, p) = (b.largeur / 2.0, b.hauteur, b.profondeur / 2.0);
    let ep = 0.02;
    let mut blocs = vec![
        bloc(Corps, [-l, 0.0, -p], [-l + ep, h, p]),
        bloc(Corps, [l - ep, 0.0, -p], [l, h, p]),
        bloc(Corps, [-l + ep, h - ep, -p], [l - ep, h, p]),
    ];
    let bas = 0.04 + ep;
    let libre = (h - ep - bas) / b.etageres as f32 - ep;
    for (i, y) in niveaux(b, bas, h).enumerate() {
        blocs.push(bloc(Etagere, [-l + ep, y - ep, -p], [l - ep, y, p]));
        // Séparations décalées d'un rayon à l'autre.
        if b.largeur >= 0.8 {
            let x = if i % 2 == 0 { -l / 3.0 } else { l / 3.0 };
            let haut = (y + libre + ep).min(h - ep);
            blocs.push(bloc(Corps, [x - ep / 2.0, y, -p], [x + ep / 2.0, haut, p]));
        }
    }
    blocs
}

fn industrielle(b: &Bibliotheque) -> Vec<Bloc> {
    use Partie::*;
    let (l, h, p) = (b.largeur / 2.0, b.hauteur, b.profondeur / 2.0);
    let (tube, ep, fer) = (0.03, 0.035, 0.012);
    let mut blocs = Vec::new();
    for x in [-l, l - tube] {
        for z in [-p, p - tube] {
            blocs.push(bloc(Acier, [x, 0.0, z], [x + tube, h, z + tube]));
        }
        blocs.push(bloc(
            Acier,
            [x, h - tube, -p + tube],
            [x + tube, h, p - tube],
        ));
    }
    blocs.push(bloc(
        Acier,
        [-l + tube, h - tube, -p],
        [l - tube, h, -p + tube],
    ));
    for y in niveaux(b, 0.12, h) {
        blocs.push(bloc(
            Etagere,
            [-l + tube, y - ep, -p + 0.005],
            [l - tube, y, p - 0.005],
        ));
        // Traverses sous chaque planche et butée à l'arrière.
        for x in [-l, l - tube] {
            blocs.push(bloc(Acier, [x, y - ep, -p + tube], [x + tube, y, p - tube]));
        }
        blocs.push(bloc(
            Acier,
            [-l + tube, y + 0.07, -p],
            [l - tube, y + 0.07 + fer, -p + fer],
        ));
    }
    blocs
}

fn echelle(b: &Bibliotheque) -> Vec<Bloc> {
    use Partie::*;
    let (l, h, p) = (b.largeur / 2.0, b.hauteur, b.profondeur / 2.0);
    let (tube, ep) = (0.035_f32, 0.022);
    // Profondeur au sommet, et pente des montants avant.
    let sommet = (b.profondeur * 0.4).max(0.14);
    let angle = ((b.profondeur - sommet) / h).atan();
    let longueur = (h - tube * angle.sin()) / angle.cos();
    let etendue = longueur * angle.sin() + tube * angle.cos();
    let centre_z = p - etendue / 2.0;
    let mut blocs = Vec::new();
    for s in [-1.0, 1.0] {
        let x = s * (l - tube / 2.0);
        blocs.push(Bloc {
            partie: Corps,
            centre: [x, h / 2.0, centre_z],
            taille: [tube, longueur, tube],
            inclinaison: -angle,
        });
        blocs.push(bloc(
            Corps,
            [x - tube / 2.0, 0.0, -p],
            [x + tube / 2.0, h, -p + tube],
        ));
    }
    for y in niveaux(b, 0.15, h) {
        let avant = centre_z + (h / 2.0 - y) * angle.tan() - tube / 2.0;
        blocs.push(bloc(Etagere, [-l + tube, y - ep, -p], [l - tube, y, avant]));
        // Petit rebord arrière.
        blocs.push(bloc(
            Corps,
            [-l + tube, y, -p],
            [l - tube, y + 0.05, -p + 0.012],
        ));
    }
    blocs
}

fn vitrine(b: &Bibliotheque) -> Vec<Bloc> {
    use Partie::*;
    let porte = 0.022;
    let mut blocs = caisson(b, porte + 0.01);
    let z0 = b.profondeur / 2.0 - 0.01 - porte;
    let z1 = z0 + porte;
    let (x, bas, haut, cadre) = (b.largeur / 2.0 - 0.02, 0.08, b.hauteur - 0.05, 0.045);
    let portes: u32 = if b.largeur > 1.6 {
        4
    } else if b.largeur > 0.6 {
        2
    } else {
        1
    };
    let large = 2.0 * x / portes as f32;
    for i in 0..portes {
        let (g, d) = (
            -x + i as f32 * large + 0.0015,
            -x + (i + 1) as f32 * large - 0.0015,
        );
        blocs.extend([
            bloc(Corps, [g, bas, z0], [g + cadre, haut, z1]),
            bloc(Corps, [d - cadre, bas, z0], [d, haut, z1]),
            bloc(Corps, [g + cadre, bas, z0], [d - cadre, bas + cadre, z1]),
            bloc(Corps, [g + cadre, haut - cadre, z0], [d - cadre, haut, z1]),
            bloc(
                Verre,
                [g + cadre, bas + cadre, z0 + 0.009],
                [d - cadre, haut - cadre, z0 + 0.013],
            ),
        ]);
        // Les portes s'ouvrent par paires : poignées côte à côte.
        let px = if i % 2 == 0 {
            d - cadre / 2.0
        } else {
            g + cadre / 2.0
        };
        let py = (bas + haut) / 2.0;
        blocs.push(bloc(
            Laiton,
            [px - 0.006, py - 0.05, z1],
            [px + 0.006, py + 0.05, z1 + 0.009],
        ));
    }
    blocs
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tous les styles, aux mesures courantes et extrêmes.
    fn cas() -> impl Iterator<Item = Bibliotheque> {
        Style::TOUS.into_iter().flat_map(|style| {
            let base = Bibliotheque::new(style);
            let mut tous = vec![base.clone()];
            for l in [Bibliotheque::LARGEUR.0, Bibliotheque::LARGEUR.1] {
                for h in [Bibliotheque::HAUTEUR.0, Bibliotheque::HAUTEUR.1] {
                    for p in [Bibliotheque::PROFONDEUR.0, Bibliotheque::PROFONDEUR.1] {
                        let mut b = Bibliotheque {
                            largeur: l,
                            hauteur: h,
                            profondeur: p,
                            ..base.clone()
                        };
                        for n in [1, b.etageres_max()] {
                            b.etageres = n;
                            tous.push(b.clone());
                        }
                    }
                }
            }
            tous
        })
    }

    #[test]
    fn tout_reste_dans_l_emprise_du_meuble() {
        for b in cas() {
            for bloc in construire(&b) {
                assert!(bloc.taille.iter().all(|t| *t > 0.0), "{b:?} {bloc:?}");
                let (s, c) = bloc.inclinaison.sin_cos();
                let [tx, ty, tz] = bloc.taille.map(|t| t / 2.0);
                let (ry, rz) = (ty * c.abs() + tz * s.abs(), ty * s.abs() + tz * c.abs());
                let [x, y, z] = bloc.centre;
                let e = 1e-4;
                assert!(x.abs() + tx <= b.largeur / 2.0 + e, "{b:?} {bloc:?}");
                assert!(y - ry >= -e && y + ry <= b.hauteur + e, "{b:?} {bloc:?}");
                assert!(z.abs() + rz <= b.profondeur / 2.0 + e, "{b:?} {bloc:?}");
            }
        }
    }

    #[test]
    fn le_nombre_d_etageres_est_exact_et_laisse_la_place_aux_livres() {
        for b in cas() {
            let mut hauts: Vec<f32> = construire(&b)
                .iter()
                .filter(|x| x.partie == Partie::Etagere)
                .map(|x| x.centre[1] + x.taille[1] / 2.0)
                .collect();
            assert_eq!(hauts.len(), b.etageres as usize, "{b:?}");
            hauts.sort_by(f32::total_cmp);
            assert!(
                hauts.windows(2).all(|p| p[1] - p[0] > 0.12),
                "{b:?} {hauts:?}"
            );
        }
    }
}
