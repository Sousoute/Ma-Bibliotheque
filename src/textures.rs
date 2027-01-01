//! Matières dessinées par calcul : aucune image à télécharger, et n'importe
//! quelle couleur possible. Chaque motif se répète sans raccord visible.

use crate::modele::{Couleur, Matiere};

pub const COTE: usize = 512;

/// Longueur réelle couverte par une texture, en mètres.
pub fn taille_reelle(matiere: Matiere) -> f32 {
    match matiere {
        Matiere::Parquet => 1.6,
        Matiere::Carrelage => 1.2,
        Matiere::Pierre => 2.0,
        Matiere::Moquette => 1.0,
        Matiere::Peinture => 2.0,
        Matiere::PapierPeint => 1.0,
        Matiere::Brique => 1.2,
        Matiere::Bois => 1.0,
        Matiere::Poutres => 1.6,
    }
}

/// Longueur réelle couverte par la texture des meubles en bois.
pub const TAILLE_VEINAGE: f32 = 0.9;

/// Hasard reproductible entre 0 et 1.
fn hasard(x: i32, y: i32, graine: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((y as u32).wrapping_mul(0x85EB_CA77))
        .wrapping_add(graine.wrapping_mul(0xC2B2_AE3D));
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Bruit lisse, périodique de période (px, py), entre 0 et 1.
fn bruit(x: f32, y: f32, (px, py): (i32, i32), graine: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let lisse = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (lisse(x - x0), lisse(y - y0));
    let v = |i: i32, j: i32| {
        hasard(
            (x0 as i32 + i).rem_euclid(px),
            (y0 as i32 + j).rem_euclid(py),
            graine,
        )
    };
    let haut = v(0, 0) + (v(1, 0) - v(0, 0)) * fx;
    let bas = v(0, 1) + (v(1, 1) - v(0, 1)) * fx;
    haut + (bas - haut) * fy
}

/// Somme de bruits de plus en plus fins. `u` et `v` vont de 0 à 1.
fn nuage(u: f32, v: f32, (fx, fy): (i32, i32), octaves: u32, graine: u32) -> f32 {
    let (mut total, mut poids, mut somme) = (0.0, 0.5, 0.0);
    for o in 0..octaves {
        let (px, py) = (fx << o, fy << o);
        total += poids * bruit(u * px as f32, v * py as f32, (px, py), graine + o);
        somme += poids;
        poids *= 0.5;
    }
    total / somme
}

/// 1 loin des bords d'une case, 0 sur le joint de demi-largeur `joint`.
fn hors_joint(distance: f32, joint: f32, flou: f32) -> f32 {
    ((distance - joint) / flou).clamp(0.0, 1.0)
}

/// Veines du bois, allongées selon u.
fn veines(u: f32, v: f32, graine: u32) -> f32 {
    let onde = nuage(u, v, (2, 10), 3, graine);
    let cernes = ((v * 14.0 * std::f32::consts::TAU + onde * 16.0).sin() * 0.5 + 0.5).powf(1.5);
    let fibres = nuage(u, v, (4, 128), 2, graine + 50);
    0.80 + 0.13 * (1.0 - cernes) + 0.22 * (fibres - 0.3)
}

type Teinte = [f32; 3];

fn nuance(c: Couleur, k: f32) -> Teinte {
    c.map(|v| v as f32 * k)
}

fn melange(a: Teinte, b: Teinte, t: f32) -> Teinte {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn remplir(pixel: impl Fn(f32, f32) -> Teinte) -> Vec<u8> {
    let mut image = Vec::with_capacity(COTE * COTE * 4);
    for j in 0..COTE {
        for i in 0..COTE {
            let c = pixel(
                (i as f32 + 0.5) / COTE as f32,
                (j as f32 + 0.5) / COTE as f32,
            );
            image.extend(c.map(|v| v.clamp(0.0, 255.0) as u8));
            image.push(255);
        }
    }
    image
}

/// Texture RVBA de `COTE` pixels de côté pour une surface de la pièce.
pub fn generer(matiere: Matiere, c: Couleur) -> Vec<u8> {
    match matiere {
        Matiere::Parquet => remplir(|u, v| lames(u, v, c, 12, 2.0, 0.03)),
        // Lames verticales de lambris.
        Matiere::Bois => remplir(|u, v| lames(v, u, c, 7, 1.0, 0.05)),
        Matiere::Carrelage => remplir(|u, v| {
            let (x, y) = (u * 4.0, v * 4.0);
            let bord = |t: f32| (t.fract() - 0.5).abs();
            let d = 0.5 - bord(x).max(bord(y));
            let k = 0.94 + 0.08 * hasard(x as i32, y as i32, 3);
            let marbre = 0.9 + 0.16 * nuage(u, v, (6, 6), 5, 11);
            melange(
                [120.0, 116.0, 110.0],
                nuance(c, k * marbre),
                hors_joint(d, 0.008, 0.012),
            )
        }),
        Matiere::Pierre => remplir(|u, v| {
            let y = v * 6.0;
            let rang = y as i32;
            // Blocs de largeurs inégales, décalés d'un rang à l'autre.
            let x = (u * 3.0 + hasard(rang, 0, 21)).rem_euclid(3.0);
            let coupe = 0.35 + 0.3 * hasard(x as i32, rang, 22);
            let f = x.fract();
            let (dx, cote) = if f < coupe {
                (f.min(coupe - f), 0)
            } else {
                ((f - coupe).min(1.0 - f), 1)
            };
            let fy = y.fract();
            let d = (dx * 2.0).min(fy.min(1.0 - fy)) + 0.05 * (nuage(u, v, (24, 24), 3, 23) - 0.5);
            let k = 0.78 + 0.24 * hasard(x as i32 * 2 + cote, rang, 24);
            let grain = 0.78 + 0.42 * nuage(u, v, (16, 16), 5, 25);
            melange(
                nuance(c, 0.5),
                nuance(c, k * grain),
                hors_joint(d, 0.03, 0.06),
            )
        }),
        Matiere::Moquette => remplir(|u, v| {
            let boucles = nuage(u, v, (128, 128), 2, 31);
            nuance(c, 0.72 + 0.4 * boucles + 0.12 * nuage(u, v, (5, 5), 3, 32))
        }),
        Matiere::Peinture => remplir(|u, v| nuance(c, 0.975 + 0.05 * nuage(u, v, (40, 40), 3, 41))),
        Matiere::PapierPeint => remplir(|u, v| {
            // Semis de fleurs en quinconce sur un fond rayé ton sur ton.
            let raies = if (u * 16.0) as i32 % 2 == 0 {
                1.0
            } else {
                0.94
            };
            let (x, y) = (u * 4.0, v * 4.0);
            let fleur = |cx: f32, cy: f32| {
                let (dx, dy) = (
                    (x - cx + 0.5).rem_euclid(1.0) - 0.5,
                    (y - cy + 0.5).rem_euclid(1.0) - 0.5,
                );
                let r = dx.hypot(dy);
                let petales = 0.13 + 0.06 * (dy.atan2(dx) * 6.0).cos();
                if r < 0.035 {
                    0.0
                } else {
                    1.0 - hors_joint(r, petales, 0.015)
                }
            };
            let motif = fleur(0.25, 0.25).max(fleur(0.75, 0.75));
            let clair = melange(nuance(c, 1.0), [236.0, 222.0, 190.0], 0.45);
            melange(nuance(c, raies), clair, motif)
        }),
        Matiere::Brique => remplir(|u, v| {
            let y = v * 16.0;
            let rang = y as i32;
            let x = (u * 5.0 + if rang % 2 == 0 { 0.0 } else { 0.5 }).rem_euclid(5.0);
            let (fx, fy) = (x.fract(), y.fract());
            let d = (fx.min(1.0 - fx) * 3.0).min(fy.min(1.0 - fy))
                + 0.05 * (nuage(u, v, (40, 40), 2, 51) - 0.5);
            let k = 0.76 + 0.34 * hasard(x as i32, rang, 52);
            let grain = 0.82 + 0.34 * nuage(u, v, (48, 48), 3, 53);
            let mortier = 176.0 + 30.0 * nuage(u, v, (64, 64), 2, 54);
            melange(
                [mortier, mortier * 0.97, mortier * 0.91],
                nuance(c, k * grain),
                hors_joint(d, 0.07, 0.05),
            )
        }),
        Matiere::Poutres => remplir(|u, v| {
            // Une poutre large et deux solives par motif, sur un plâtre clair.
            let enduit = 226.0 + 18.0 * nuage(u, v, (24, 24), 4, 61);
            let d = (v - 0.5).abs();
            let bois = nuance(c, veines(u, v, 62));
            let ombre = 0.7 + 0.3 * ((d - 0.09) / 0.03).clamp(0.0, 1.0);
            melange(
                bois,
                [enduit * ombre, enduit * 0.97 * ombre, enduit * 0.9 * ombre],
                hors_joint(d, 0.088, 0.004),
            )
        }),
    }
}

/// Lames de bois allongées selon u, aux joints décalés.
fn lames(u: f32, v: f32, c: Couleur, rangs: i32, par_rang: f32, joint: f32) -> Teinte {
    let y = v * rangs as f32;
    let rang = y as i32;
    let x = (u * par_rang + hasard(rang, 0, 1)).rem_euclid(par_rang);
    let lame = x as i32;
    let (fx, fy) = (x.fract(), y.fract());
    let bout = fx.min(1.0 - fx) * rangs as f32 / par_rang;
    let d = fy.min(1.0 - fy).min(bout);
    let k = 0.84 + 0.26 * hasard(lame, rang, 2);
    // Chaque lame a son propre veinage.
    let bois = veines(u, v, 100 + (rang * 7 + lame) as u32 * 10);
    melange(
        nuance(c, 0.42),
        nuance(c, k * bois),
        hors_joint(d, joint * 0.4, joint),
    )
}

/// Texture RVBA du bois des meubles, fil allongé selon u.
pub fn veinage(c: Couleur) -> Vec<u8> {
    remplir(|u, v| nuance(c, veines(u, v, 7) + 0.06))
}

/// Ajoute les réductions successives (mipmaps), sans quoi les motifs
/// scintillent de loin. Renvoie l'image complète et le nombre de niveaux.
pub fn avec_reductions(mut image: Vec<u8>, largeur: usize, hauteur: usize) -> (Vec<u8>, u32) {
    let (mut l, mut h, mut debut, mut niveaux) = (largeur, hauteur, 0, 1);
    while l > 1 || h > 1 {
        let (nl, nh) = ((l / 2).max(1), (h / 2).max(1));
        let suivant = image.len();
        for j in 0..nh {
            for i in 0..nl {
                for canal in 0..4 {
                    let lire = |x: usize, y: usize| {
                        image[debut + (y.min(h - 1) * l + x.min(l - 1)) * 4 + canal] as u16
                    };
                    let (x, y) = (i * 2, j * 2);
                    let s = lire(x, y) + lire(x + 1, y) + lire(x, y + 1) + lire(x + 1, y + 1);
                    image.push(((s + 2) / 4) as u8);
                }
            }
        }
        (l, h, debut) = (nl, nh, suivant);
        niveaux += 1;
    }
    (image, niveaux)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neuf_matieres_distinctes_et_reproductibles() {
        let images: Vec<_> = Matiere::TOUTES
            .iter()
            .map(|m| generer(*m, [150, 120, 90]))
            .collect();
        for (i, a) in images.iter().enumerate() {
            assert_eq!(a.len(), COTE * COTE * 4);
            assert!(images[..i].iter().all(|b| a != b));
        }
        assert_eq!(images[0], generer(Matiere::Parquet, [150, 120, 90]));
    }

    #[test]
    fn les_motifs_se_raccordent() {
        // L'écart entre bords opposés ne dépasse pas nettement celui entre
        // deux colonnes ou deux lignes voisines de la même image.
        let ecart = |im: &[u8], a: &dyn Fn(usize) -> usize, b: &dyn Fn(usize) -> usize| {
            (0..COTE)
                .map(|k| im[a(k) * 4].abs_diff(im[b(k) * 4]) as u32)
                .sum::<u32>() as f32
                / COTE as f32
        };
        for m in [Matiere::Peinture, Matiere::Moquette, Matiere::PapierPeint] {
            let im = generer(m, [150, 120, 90]);
            let n = COTE;
            let colonne = ecart(&im, &|k| k * n, &|k| k * n + n - 1);
            let ligne = ecart(&im, &|k| k, &|k| (n - 1) * n + k);
            assert!(colonne < 14.0 && ligne < 14.0, "{m:?} {colonne} {ligne}");
        }
    }

    #[test]
    fn les_reductions_vont_jusqu_a_un_pixel() {
        let (image, niveaux) = avec_reductions(vec![200; 8 * 2 * 4], 8, 2);
        assert_eq!(niveaux, 4);
        assert_eq!(image.len(), (16 + 4 + 2 + 1) * 4);
        assert!(image.iter().all(|v| *v == 200));
    }
}
