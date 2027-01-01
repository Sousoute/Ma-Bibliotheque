//! Le décor : objets, mesures et formes, dessinées par calcul.
//!
//! Un objet tient dans une boîte `taille`, posée en y = 0, centrée en x et z,
//! et tournée vers +z.

use std::f32::consts::{PI, TAU};

use serde::{Deserialize, Serialize};

use crate::modele::{Bibliotheque, Couleur, Style};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Objet {
    Plante,
    Fauteuil,
    Table,
    Lampe,
    Tapis,
    Globe,
    Buste,
    Echelle,
    Cadre,
    Horloge,
    Porte,
    Fenetre,
    /// Modèle glTF apporté par l'utilisateur.
    Modele,
}

impl Objet {
    pub const CATALOGUE: [Objet; 12] = [
        Self::Plante,
        Self::Fauteuil,
        Self::Table,
        Self::Lampe,
        Self::Tapis,
        Self::Globe,
        Self::Buste,
        Self::Echelle,
        Self::Cadre,
        Self::Horloge,
        Self::Porte,
        Self::Fenetre,
    ];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Plante => "Plante",
            Self::Fauteuil => "Fauteuil",
            Self::Table => "Table",
            Self::Lampe => "Lampadaire",
            Self::Tapis => "Tapis",
            Self::Globe => "Globe",
            Self::Buste => "Buste",
            Self::Echelle => "Échelle",
            Self::Cadre => "Cadre",
            Self::Horloge => "Horloge",
            Self::Porte => "Porte",
            Self::Fenetre => "Fenêtre",
            Self::Modele => "Modèle importé",
        }
    }

    /// Tenu par un mur.
    pub fn accroche(self) -> bool {
        matches!(
            self,
            Self::Cadre | Self::Horloge | Self::Porte | Self::Fenetre
        )
    }

    /// Se range volontiers contre un mur.
    pub fn s_adosse(self) -> bool {
        matches!(
            self,
            Self::Plante | Self::Lampe | Self::Buste | Self::Echelle | Self::Globe
        )
    }

    /// On marche dessus, et le mobilier aussi se pose dessus.
    pub fn se_traverse(self) -> bool {
        self == Self::Tapis
    }

    pub fn accepte_image(self) -> bool {
        matches!(self, Self::Cadre | Self::Tapis)
    }

    /// Mesures réglables séparément ; sinon l'objet garde ses proportions.
    pub fn se_deforme(self) -> bool {
        matches!(
            self,
            Self::Table | Self::Tapis | Self::Cadre | Self::Porte | Self::Fenetre
        )
    }

    fn mesures(self) -> [f32; 3] {
        match self {
            Self::Plante => [0.7, 1.25, 0.7],
            Self::Fauteuil => [0.82, 0.95, 0.82],
            Self::Table => [1.2, 0.74, 0.7],
            Self::Lampe => [0.42, 1.6, 0.42],
            Self::Tapis => [2.0, 0.012, 1.4],
            Self::Globe => [0.46, 1.1, 0.46],
            Self::Buste => [0.44, 1.62, 0.36],
            Self::Echelle => [0.46, 2.1, 0.6],
            Self::Cadre => [0.7, 0.5, 0.03],
            Self::Horloge => [0.36, 0.36, 0.05],
            Self::Porte => [0.95, 2.12, 0.06],
            Self::Fenetre => [1.1, 1.25, 0.08],
            Self::Modele => [0.5, 0.5, 0.5],
        }
    }

    fn couleur(self) -> Couleur {
        match self {
            Self::Plante => [176, 98, 66],
            Self::Fauteuil => [38, 84, 78],
            Self::Table => [138, 88, 52],
            Self::Lampe => [244, 226, 190],
            Self::Tapis => [128, 42, 40],
            Self::Globe => [104, 62, 36],
            Self::Buste => [232, 228, 218],
            Self::Echelle => [150, 100, 60],
            Self::Cadre => [96, 62, 34],
            Self::Horloge => [70, 44, 28],
            Self::Porte => [122, 78, 48],
            Self::Fenetre => [240, 238, 230],
            Self::Modele => [255, 255, 255],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decor {
    pub id: u32,
    pub objet: Objet,
    pub x: f32,
    /// Hauteur du bas de l'objet.
    pub y: f32,
    pub z: f32,
    pub angle: f32,
    /// Largeur, hauteur, profondeur.
    pub taille: [f32; 3],
    pub couleur: Couleur,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub modele: Option<String>,
}

impl Decor {
    pub fn new(objet: Objet) -> Self {
        Self {
            id: 0,
            objet,
            x: 0.0,
            y: match objet {
                Objet::Cadre => 1.4,
                Objet::Horloge => 1.85,
                Objet::Fenetre => 0.95,
                _ => 0.0,
            },
            z: 0.0,
            angle: 0.0,
            taille: objet.mesures(),
            couleur: objet.couleur(),
            image: None,
            modele: None,
        }
    }

    /// L'encombrement, sous la forme d'un meuble dont `hauteur` est le sommet.
    pub fn boite(&self) -> Bibliotheque {
        Bibliotheque {
            id: self.id,
            x: self.x,
            z: self.z,
            angle: self.angle,
            largeur: self.taille[0],
            hauteur: self.y + self.taille[1],
            profondeur: self.taille[2],
            ..Bibliotheque::new(Style::Moderne)
        }
    }

    /// La même forme à l'écran ?
    pub fn meme_forme(&self, autre: &Self) -> bool {
        (
            self.objet,
            self.taille,
            self.couleur,
            &self.image,
            &self.modele,
        ) == (
            autre.objet,
            autre.taille,
            autre.couleur,
            &autre.image,
            &autre.modele,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Mat,
    Satine,
    Laiton,
    Lumiere,
    Verre,
    /// Image choisie, ou paysage ; coordonnées de 0 à 1.
    Image,
    Ciel,
    Terre,
}

#[derive(Clone, Debug, Default)]
pub struct Maillage {
    pub points: Vec<[f32; 3]>,
    pub normales: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub couleurs: Vec<Couleur>,
    pub indices: Vec<u32>,
}

type V = [f32; 3];

fn unitaire(v: V) -> V {
    let n = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    if n > 1e-12 {
        v.map(|c| c / n)
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn nuance(c: Couleur, k: f32) -> Couleur {
    c.map(|v| (v as f32 * k).clamp(0.0, 255.0) as u8)
}

impl Maillage {
    fn point(&mut self, p: V, n: V, uv: [f32; 2], c: Couleur) {
        self.points.push(p);
        self.normales.push(n);
        self.uv.push(uv);
        self.couleurs.push(c);
    }

    /// Quadrilatère vu dans le sens inverse des aiguilles d'une montre, à
    /// partir du coin bas gauche.
    fn face(&mut self, q: [V; 4], c: Couleur) {
        let d = |a: V, b: V| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        // Par les diagonales : deux coins peuvent être confondus.
        let (u, v) = (d(q[0], q[2]), d(q[1], q[3]));
        let n = unitaire([
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]);
        let base = self.points.len() as u32;
        for (p, uv) in q
            .into_iter()
            .zip([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]])
        {
            self.point(p, n, uv, c);
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    fn bloc(&mut self, a: V, b: V, c: Couleur) {
        let [x0, y0, z0] = a;
        let [x1, y1, z1] = b;
        for q in [
            [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
            [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
            [[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]],
            [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
            [[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]],
            [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
        ] {
            self.face(q, c);
        }
    }

    /// Grille fermée sur elle-même : `n` tours de `m` points.
    fn tisser(&mut self, n: usize, m: usize, f: impl Fn(usize, usize) -> (V, V), c: Couleur) {
        let base = self.points.len() as u32;
        for i in 0..n {
            for j in 0..=m {
                let (p, normale) = f(i, j);
                self.point(
                    p,
                    normale,
                    [j as f32 / m as f32, 1.0 - i as f32 / (n - 1) as f32],
                    c,
                );
            }
        }
        let w = m as u32 + 1;
        for i in 0..n as u32 - 1 {
            for j in 0..m as u32 {
                let a = base + i * w + j;
                self.indices
                    .extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]);
            }
        }
    }

    /// Objet tourné autour d'un axe vertical. Le profil (rayon, hauteur) va du
    /// bas vers le haut, l'extérieur à sa droite. Les angles vifs le restent.
    fn tour(&mut self, [x, y, z]: V, profil: &[(f32, f32)], c: Couleur) {
        let normales: Vec<(f32, f32)> = profil
            .windows(2)
            .map(|w| {
                let (dr, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                let n = dr.hypot(dy).max(1e-9);
                (dy / n, -dr / n)
            })
            .collect();
        let doux = |i: usize, voisin: Option<usize>| {
            let a = normales[i];
            match voisin.and_then(|v| normales.get(v)) {
                Some(b) if a.0 * b.0 + a.1 * b.1 > 0.7 => {
                    let (r, y) = (a.0 + b.0, a.1 + b.1);
                    let n = r.hypot(y);
                    (r / n, y / n)
                }
                _ => a,
            }
        };
        for (i, w) in profil.windows(2).enumerate() {
            let bouts = [doux(i, i.checked_sub(1)), doux(i, Some(i + 1))];
            self.tisser(
                2,
                28,
                |k, j| {
                    let (s, co) = (j as f32 / 28.0 * TAU).sin_cos();
                    let ((r, h), (nr, ny)) = (w[k], bouts[k]);
                    ([x + r * s, y + h, z + r * co], [nr * s, ny, nr * co])
                },
                c,
            );
        }
    }

    /// Boîte aux bords arrondis ; une sphère si `r` vaut la demi-taille.
    fn coussin(&mut self, centre: V, demi: V, r: f32, c: Couleur) {
        self.tisser(
            17,
            32,
            |i, j| {
                let (sl, cl) = ((i as f32 / 16.0 - 0.5) * PI).sin_cos();
                let (s, co) = ((j as f32 + 0.5) / 32.0 * TAU).sin_cos();
                let n = [cl.abs() * s, sl, cl.abs() * co];
                let p = std::array::from_fn(|k| {
                    let coeur = (demi[k] - r).max(0.0);
                    let signe = if n[k].abs() < 1e-4 {
                        0.0
                    } else {
                        n[k].signum()
                    };
                    centre[k] + signe * coeur + n[k] * r.min(demi[k])
                });
                (p, n)
            },
            c,
        );
    }

    fn ellipsoide(&mut self, centre: V, rayons: V, c: Couleur) {
        self.tisser(
            21,
            32,
            |i, j| {
                let (sl, cl) = ((i as f32 / 20.0 - 0.5) * PI).sin_cos();
                let (s, co) = (j as f32 / 32.0 * TAU).sin_cos();
                let n = [cl.abs() * s, sl, cl.abs() * co];
                (
                    std::array::from_fn(|k| centre[k] + n[k] * rayons[k]),
                    unitaire(std::array::from_fn(|k| n[k] / rayons[k])),
                )
            },
            c,
        );
    }

    /// Barre ronde entre deux points.
    fn tube(&mut self, a: V, b: V, r: f32, c: Couleur) {
        let axe = unitaire(std::array::from_fn(|k| b[k] - a[k]));
        let appui = if axe[1].abs() > 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let croix = |a: V, b: V| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let u = unitaire(croix(appui, axe));
        let v = croix(axe, u);
        self.tisser(
            2,
            12,
            |i, j| {
                let (s, co) = (j as f32 / 12.0 * TAU).sin_cos();
                let n: V = std::array::from_fn(|k| u[k] * co + v[k] * s);
                let bout = if i == 0 { a } else { b };
                (std::array::from_fn(|k| bout[k] + n[k] * r), n)
            },
            c,
        );
    }

    /// Feuille arquée, visible des deux côtés.
    fn feuille(&mut self, base: V, cap: f32, longueur: f32, elan: f32, largeur: f32, c: Couleur) {
        let (s, co) = cap.sin_cos();
        let point = |t: f32, cote: f32| {
            let loin = longueur * (t * elan.cos() + 0.25 * t * t);
            let haut = longueur * (t * elan.sin() - 0.55 * t * t);
            let l = cote * largeur * (PI * t.powf(0.8)).sin().max(0.0);
            // Creusée le long de la nervure.
            let creux = l.abs() * 0.35;
            [
                base[0] + s * loin + co * l,
                base[1] + haut + creux,
                base[2] + co * loin - s * l,
            ]
        };
        const N: usize = 8;
        for i in 0..N {
            let (t, u) = (i as f32 / N as f32, (i + 1) as f32 / N as f32);
            for cote in [-1.0, 1.0] {
                let q = [point(t, 0.0), point(t, cote), point(u, cote), point(u, 0.0)];
                let c = nuance(c, if cote > 0.0 { 1.0 } else { 0.88 });
                self.face(q, c);
                self.face([q[3], q[2], q[1], q[0]], c);
            }
        }
    }

    /// Couche l'objet : ce qui regardait vers le haut regarde vers +z.
    fn coucher(&mut self) {
        for v in self.points.iter_mut().chain(&mut self.normales) {
            *v = [v[0], -v[2], v[1]];
        }
    }
}

/// Étire l'ensemble pour remplir exactement la boîte demandée.
fn remplir(parties: &mut [(Role, Maillage)], taille: V) {
    let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in parties.iter().flat_map(|(_, m)| &m.points) {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    let e: V = std::array::from_fn(|k| taille[k] / (max[k] - min[k]).max(1e-6));
    for (_, m) in parties {
        for p in &mut m.points {
            *p = [
                (p[0] - (min[0] + max[0]) / 2.0) * e[0],
                (p[1] - min[1]) * e[1],
                (p[2] - (min[2] + max[2]) / 2.0) * e[2],
            ];
        }
        for n in &mut m.normales {
            *n = unitaire(std::array::from_fn(|k| n[k] / e[k]));
        }
    }
}

const LAITON: Couleur = [196, 154, 82];
const BLANC: Couleur = [255, 255, 255];

fn plante(c: Couleur) -> Vec<(Role, Maillage)> {
    let mut m = Maillage::default();
    m.tour(
        [0.0; 3],
        &[
            (0.0, 0.0),
            (0.13, 0.0),
            (0.18, 0.3),
            (0.2, 0.3),
            (0.2, 0.35),
            (0.175, 0.35),
            (0.165, 0.32),
        ],
        c,
    );
    m.tour([0.0; 3], &[(0.17, 0.32), (0.0, 0.33)], [52, 36, 26]);
    // Feuilles en spirale, selon l'angle d'or, comme dans la nature.
    for i in 0..19 {
        let t = i as f32 / 18.0;
        let verts = [[58, 108, 52], [72, 128, 60], [46, 92, 48]];
        m.feuille(
            [0.0, 0.33, 0.0],
            i as f32 * 2.399_963,
            0.55 + 0.45 * t,
            0.45 + 1.0 * t,
            0.055 + 0.02 * (1.0 - t),
            verts[i % 3],
        );
    }
    vec![(Role::Mat, m)]
}

fn fauteuil(c: Couleur) -> Vec<(Role, Maillage)> {
    let (mut m, mut pieds) = (Maillage::default(), Maillage::default());
    m.coussin([0.0, 0.25, 0.0], [0.4, 0.11, 0.38], 0.05, c);
    m.coussin(
        [0.0, 0.4, 0.05],
        [0.27, 0.075, 0.33],
        0.065,
        nuance(c, 1.12),
    );
    m.coussin([0.0, 0.58, -0.31], [0.4, 0.37, 0.1], 0.08, c);
    m.coussin(
        [0.0, 0.66, -0.2],
        [0.26, 0.24, 0.08],
        0.075,
        nuance(c, 1.12),
    );
    for s in [-1.0, 1.0] {
        m.coussin([s * 0.34, 0.42, 0.02], [0.075, 0.2, 0.37], 0.07, c);
        for z in [-0.3, 0.3] {
            pieds.tour(
                [s * 0.3, 0.0, z],
                &[(0.0, 0.0), (0.014, 0.0), (0.024, 0.16)],
                [70, 44, 28],
            );
        }
    }
    vec![(Role::Mat, m), (Role::Satine, pieds)]
}

fn table([l, h, p]: V, c: Couleur) -> Vec<(Role, Maillage)> {
    let mut m = Maillage::default();
    let (x, z) = (l / 2.0, p / 2.0);
    let (ep, pied) = (0.03, 0.055);
    m.bloc([-x, h - ep, -z], [x, h, z], c);
    let (ix, iz) = (x - 0.05, z - 0.05);
    for s in [-1.0_f32, 1.0] {
        for t in [-1.0_f32, 1.0] {
            let (a, b) = (s * ix, s * (ix - pied));
            let (d, e) = (t * iz, t * (iz - pied));
            m.bloc(
                [a.min(b), 0.0, d.min(e)],
                [a.max(b), h - ep, d.max(e)],
                nuance(c, 0.88),
            );
        }
        // Ceinture, entre les pieds.
        let d = s * (iz - 0.02);
        m.bloc(
            [-ix + pied, h - ep - 0.08, d - 0.01],
            [ix - pied, h - ep, d + 0.01],
            nuance(c, 0.8),
        );
        let d = s * (ix - 0.02);
        m.bloc(
            [d - 0.01, h - ep - 0.08, -iz + pied],
            [d + 0.01, h - ep, iz - pied],
            nuance(c, 0.8),
        );
    }
    vec![(Role::Satine, m)]
}

fn lampe(c: Couleur) -> Vec<(Role, Maillage)> {
    let (mut pied, mut abat) = (Maillage::default(), Maillage::default());
    pied.tour(
        [0.0; 3],
        &[
            (0.0, 0.0),
            (0.15, 0.0),
            (0.15, 0.015),
            (0.03, 0.035),
            (0.011, 0.06),
            (0.011, 1.5),
            (0.0, 1.5),
        ],
        LAITON,
    );
    let profil = [(0.21, 1.3), (0.13, 1.6)];
    abat.tour([0.0; 3], &profil, c);
    // L'intérieur, vu d'en dessous.
    abat.tour([0.0; 3], &[(0.128, 1.598), (0.208, 1.302)], nuance(c, 1.1));
    vec![(Role::Laiton, pied), (Role::Lumiere, abat)]
}

fn tapis([l, h, p]: V, c: Couleur, image: bool) -> Vec<(Role, Maillage)> {
    let mut m = Maillage::default();
    let clair = nuance([236, 214, 178], 1.0);
    let (x, z) = (l / 2.0, p / 2.0);
    m.bloc([-x, 0.0, -z], [x, h * 0.6, z], c);
    let motif = |m: &mut Maillage, retrait: f32, y: f32, c: Couleur| {
        let (a, b) = (x - retrait, z - retrait);
        if a > 0.02 && b > 0.02 {
            m.face([[-a, y, b], [a, y, b], [a, y, -b], [-a, y, -b]], c);
        }
    };
    let bord = l.min(p);
    if image {
        let mut i = Maillage::default();
        motif(&mut i, bord * 0.05, h, BLANC);
        return vec![(Role::Mat, m), (Role::Image, i)];
    }
    // Bandes emboîtées : bordure claire, filet, champ, médaillon.
    motif(&mut m, bord * 0.07, h * 0.7, clair);
    motif(&mut m, bord * 0.09, h * 0.76, nuance(c, 0.62));
    motif(&mut m, bord * 0.17, h * 0.82, clair);
    motif(&mut m, bord * 0.185, h * 0.88, c);
    for (k, y, couleur) in [
        (0.27, 0.92, clair),
        (0.24, 0.96, nuance(c, 0.62)),
        (0.12, 1.0, clair),
    ] {
        let (a, b) = (l * k, p * k);
        m.face(
            [
                [-a, y * h, 0.0],
                [0.0, y * h, b],
                [a, y * h, 0.0],
                [0.0, y * h, -b],
            ],
            couleur,
        );
    }
    vec![(Role::Mat, m)]
}

fn globe(c: Couleur) -> Vec<(Role, Maillage)> {
    let (mut bois, mut terre, mut laiton) = (
        Maillage::default(),
        Maillage::default(),
        Maillage::default(),
    );
    bois.tour(
        [0.0; 3],
        &[
            (0.0, 0.0),
            (0.19, 0.0),
            (0.19, 0.03),
            (0.15, 0.05),
            (0.05, 0.09),
            (0.028, 0.16),
            (0.045, 0.3),
            (0.028, 0.45),
            (0.05, 0.58),
            (0.03, 0.64),
            (0.0, 0.64),
        ],
        c,
    );
    let centre = [0.0, 0.88, 0.0];
    terre.ellipsoide(centre, [0.2; 3], BLANC);
    // Le méridien de laiton qui porte la sphère.
    for i in 0..40 {
        let p = |i: usize| {
            let (s, co) = (i as f32 / 40.0 * TAU).sin_cos();
            [0.222 * s, 0.88 + 0.222 * co, 0.0]
        };
        laiton.tube(p(i), p(i + 1), 0.008, LAITON);
    }
    for s in [-1.0, 1.0] {
        laiton.tube(
            [0.0, 0.88 + s * 0.195, 0.0],
            [0.0, 0.88 + s * 0.225, 0.0],
            0.006,
            LAITON,
        );
    }
    vec![
        (Role::Satine, bois),
        (Role::Terre, terre),
        (Role::Laiton, laiton),
    ]
}

fn buste(c: Couleur) -> Vec<(Role, Maillage)> {
    let mut m = Maillage::default();
    let socle = nuance(c, 0.55);
    m.bloc([-0.17, 0.0, -0.17], [0.17, 0.05, 0.17], socle);
    m.bloc([-0.14, 0.05, -0.14], [0.14, 1.0, 0.14], socle);
    m.bloc([-0.17, 1.0, -0.17], [0.17, 1.05, 0.17], socle);
    m.tour(
        [0.0, 1.05, 0.0],
        &[
            (0.0, 0.0),
            (0.075, 0.0),
            (0.06, 0.03),
            (0.05, 0.07),
            (0.07, 0.1),
        ],
        c,
    );
    // Épaules et poitrine.
    m.ellipsoide([0.0, 1.21, -0.01], [0.215, 0.095, 0.11], c);
    m.ellipsoide([0.0, 1.17, 0.02], [0.14, 0.08, 0.11], c);
    m.tour(
        [0.0, 1.24, 0.0],
        &[(0.075, 0.0), (0.055, 0.06), (0.056, 0.12)],
        c,
    );
    // Tête : crâne, mâchoire, nez, arcades, chevelure.
    m.ellipsoide([0.0, 1.47, 0.0], [0.082, 0.1, 0.1], c);
    m.ellipsoide([0.0, 1.41, 0.025], [0.062, 0.07, 0.075], c);
    m.ellipsoide([0.0, 1.445, 0.1], [0.013, 0.032, 0.022], c);
    m.ellipsoide([0.0, 1.398, 0.092], [0.026, 0.008, 0.012], c);
    for s in [-1.0, 1.0] {
        m.ellipsoide([s * 0.032, 1.482, 0.085], [0.03, 0.008, 0.018], c);
        m.ellipsoide(
            [s * 0.032, 1.462, 0.083],
            [0.014, 0.008, 0.012],
            nuance(c, 0.94),
        );
        m.ellipsoide([s * 0.082, 1.45, -0.002], [0.01, 0.028, 0.018], c);
    }
    for i in 0..14 {
        let (s, co) = (i as f32 / 14.0 * TAU).sin_cos();
        let avant = (co + 1.0) / 2.0;
        m.ellipsoide(
            [0.068 * s, 1.505 + 0.02 * avant, -0.012 + 0.075 * co],
            [0.032, 0.03, 0.03],
            nuance(c, 0.97),
        );
    }
    m.ellipsoide([0.0, 1.535, -0.015], [0.075, 0.045, 0.085], nuance(c, 0.97));
    vec![(Role::Satine, m)]
}

fn echelle(c: Couleur) -> Vec<(Role, Maillage)> {
    let (mut m, mut laiton) = (Maillage::default(), Maillage::default());
    // Appuyée vers l'arrière, avec un étai pour tenir seule.
    let place = |t: f32| [0.0, 2.06 * t, 0.26 - 0.5 * t];
    for s in [-1.0, 1.0] {
        let bas = place(0.0);
        let haut = place(1.0);
        m.tube(
            [s * 0.2, bas[1] + 0.02, bas[2]],
            [s * 0.2, haut[1], haut[2]],
            0.02,
            c,
        );
        m.tube(
            [s * 0.17, 0.02, -0.3],
            [s * 0.17, haut[1] * 0.96, haut[2] - 0.01],
            0.014,
            nuance(c, 0.85),
        );
        laiton.ellipsoide([s * 0.2, 0.025, bas[2]], [0.026, 0.025, 0.026], LAITON);
        laiton.ellipsoide([s * 0.2, haut[1], haut[2]], [0.026; 3], LAITON);
    }
    for i in 1..8 {
        let p = place(i as f32 / 8.0);
        m.bloc(
            [-0.2, p[1] - 0.012, p[2] - 0.045],
            [0.2, p[1] + 0.012, p[2] + 0.045],
            nuance(c, 1.08),
        );
    }
    vec![(Role::Satine, m), (Role::Laiton, laiton)]
}

/// Quatre baguettes autour d'un rectangle ouvert.
fn encadrement(m: &mut Maillage, [l, h, p]: V, b: f32, c: Couleur) {
    let (x, z) = (l / 2.0, p / 2.0);
    m.bloc([-x, 0.0, -z], [x, b, z], c);
    m.bloc([-x, h - b, -z], [x, h, z], c);
    m.bloc([-x, b, -z], [-x + b, h - b, z], nuance(c, 0.94));
    m.bloc([x - b, b, -z], [x, h - b, z], nuance(c, 0.94));
}

fn plan(x: f32, y0: f32, y1: f32, z: f32, c: Couleur) -> Maillage {
    let mut m = Maillage::default();
    m.face([[-x, y0, z], [x, y0, z], [x, y1, z], [-x, y1, z]], c);
    m
}

fn cadre([l, h, p]: V, c: Couleur) -> Vec<(Role, Maillage)> {
    let mut m = Maillage::default();
    let b = (l.min(h) * 0.08).clamp(0.015, 0.06);
    encadrement(&mut m, [l, h, p], b, c);
    let image = plan(l / 2.0 - b, b, h - b, 0.0, BLANC);
    vec![(Role::Satine, m), (Role::Image, image)]
}

fn horloge(c: Couleur) -> Vec<(Role, Maillage)> {
    let (mut bois, mut mat) = (Maillage::default(), Maillage::default());
    bois.tour(
        [0.0; 3],
        &[
            (0.18, 0.0),
            (0.18, 0.035),
            (0.165, 0.05),
            (0.15, 0.05),
            (0.15, 0.03),
        ],
        c,
    );
    mat.tour([0.0; 3], &[(0.155, 0.03), (0.0, 0.03)], [246, 240, 226]);
    for i in 0..60 {
        let (s, co) = (i as f32 / 60.0 * TAU).sin_cos();
        let (long, demi) = match i % 15 {
            0 => (0.034, 0.005),
            _ if i % 5 == 0 => (0.024, 0.003),
            _ => (0.008, 0.001),
        };
        let p = |r: f32, d: f32| [r * s + d * co, 0.0312, r * co - d * s];
        let (r0, r1) = (0.14 - long, 0.14);
        mat.face(
            [p(r0, -demi), p(r1, -demi), p(r1, demi), p(r0, demi)],
            [40, 32, 28],
        );
        // L'autre sens, selon le côté du cadran : une seule des faces se voit.
    }
    bois.coucher();
    mat.coucher();
    vec![(Role::Satine, bois), (Role::Mat, mat)]
}

fn porte([l, h, p]: V, c: Couleur) -> Vec<(Role, Maillage)> {
    let (mut m, mut laiton) = (Maillage::default(), Maillage::default());
    let (x, z) = (l / 2.0, p / 2.0);
    let b = 0.07_f32.min(l * 0.15);
    let clair = nuance(c, 1.15);
    m.bloc([-x, 0.0, -z], [-x + b, h, z], clair);
    m.bloc([x - b, 0.0, -z], [x, h, z], clair);
    m.bloc([-x + b, h - b, -z], [x - b, h, z], clair);
    let (v, avant) = (x - b, z - 0.022);
    m.bloc([-v, 0.0, -z], [v, h - b, avant], c);
    // Deux panneaux moulurés.
    for (bas, haut) in [(0.08, 0.42), (0.52, 0.94)] {
        let (y0, y1, px) = ((h - b) * bas, (h - b) * haut, v * 0.76);
        m.bloc([-px, y0, avant], [px, y1, avant + 0.006], nuance(c, 0.82));
        let r = 0.03;
        m.bloc(
            [-px + r, y0 + r, avant + 0.006],
            [px - r, y1 - r, avant + 0.014],
            nuance(c, 1.06),
        );
    }
    let (px, py) = (v * 0.88, (h * 0.48).min(1.02));
    laiton.bloc(
        [px - 0.018, py - 0.07, avant],
        [px + 0.018, py + 0.07, avant + 0.006],
        LAITON,
    );
    laiton.tube([px, py, avant], [px, py, z - 0.006], 0.008, LAITON);
    laiton.tube(
        [px, py, z - 0.008],
        [px - 0.1, py, z - 0.008],
        0.008,
        LAITON,
    );
    vec![(Role::Satine, m), (Role::Laiton, laiton)]
}

fn fenetre([l, h, p]: V, c: Couleur) -> Vec<(Role, Maillage)> {
    let mut m = Maillage::default();
    let b = 0.055_f32.min(l.min(h) * 0.12);
    encadrement(&mut m, [l, h, p], b, c);
    let z = p / 2.0;
    let t = b * 0.45;
    m.bloc([-t, b, -z], [t, h - b, z * 0.5], c);
    if h > 0.8 {
        let y = h * 0.62;
        m.bloc(
            [-l / 2.0 + b, y - t * 0.6, -z],
            [-t, y + t * 0.6, z * 0.5],
            c,
        );
        m.bloc([t, y - t * 0.6, -z], [l / 2.0 - b, y + t * 0.6, z * 0.5], c);
    }
    let x = l / 2.0 - b;
    vec![
        (Role::Satine, m),
        (Role::Ciel, plan(x, b, h - b, -z + 0.004, BLANC)),
        (Role::Verre, plan(x, b, h - b, 0.0, BLANC)),
    ]
}

/// Les formes d'un décor, sauf celles d'un modèle importé.
pub fn construire(d: &Decor) -> Vec<(Role, Maillage)> {
    let c = d.couleur;
    let mut parties = match d.objet {
        Objet::Plante => plante(c),
        Objet::Fauteuil => fauteuil(c),
        Objet::Table => return table(d.taille, c),
        Objet::Lampe => lampe(c),
        Objet::Tapis => return tapis(d.taille, c, d.image.is_some()),
        Objet::Globe => globe(c),
        Objet::Buste => buste(c),
        Objet::Echelle => echelle(c),
        Objet::Cadre => return cadre(d.taille, c),
        Objet::Horloge => horloge(c),
        Objet::Porte => return porte(d.taille, c),
        Objet::Fenetre => return fenetre(d.taille, c),
        Objet::Modele => return Vec::new(),
    };
    remplir(&mut parties, d.taille);
    parties
}

/// Terres émergées simplifiées : (longitude, latitude).
const TERRES: [&[(f32, f32)]; 16] = [
    &[
        (-168.0, 66.0),
        (-156.0, 71.0),
        (-125.0, 70.0),
        (-95.0, 72.0),
        (-82.0, 68.0),
        (-94.0, 59.0),
        (-82.0, 55.0),
        (-79.0, 52.0),
        (-77.0, 62.0),
        (-65.0, 59.0),
        (-56.0, 52.0),
        (-66.0, 45.0),
        (-74.0, 40.0),
        (-81.0, 31.0),
        (-80.0, 25.0),
        (-84.0, 30.0),
        (-97.0, 27.0),
        (-97.0, 20.0),
        (-90.0, 21.0),
        (-87.0, 16.0),
        (-83.0, 10.0),
        (-78.0, 8.0),
        (-85.0, 10.0),
        (-95.0, 16.0),
        (-105.0, 20.0),
        (-112.0, 30.0),
        (-121.0, 35.0),
        (-124.0, 47.0),
        (-135.0, 58.0),
        (-150.0, 60.0),
        (-163.0, 55.0),
        (-165.0, 62.0),
    ],
    &[
        (-78.0, 8.0),
        (-72.0, 12.0),
        (-60.0, 9.0),
        (-50.0, 1.0),
        (-35.0, -6.0),
        (-39.0, -16.0),
        (-48.0, -27.0),
        (-57.0, -36.0),
        (-65.0, -43.0),
        (-68.0, -52.0),
        (-74.0, -52.0),
        (-73.0, -38.0),
        (-70.0, -20.0),
        (-80.0, -5.0),
    ],
    &[
        (-16.0, 15.0),
        (-16.0, 24.0),
        (-9.0, 32.0),
        (-5.0, 36.0),
        (10.0, 37.0),
        (12.0, 33.0),
        (20.0, 31.0),
        (32.0, 31.0),
        (37.0, 20.0),
        (43.0, 11.0),
        (51.0, 12.0),
        (42.0, -1.0),
        (40.0, -14.0),
        (34.0, -24.0),
        (28.0, -33.0),
        (18.0, -34.0),
        (12.0, -18.0),
        (13.0, -6.0),
        (9.0, 4.0),
        (-5.0, 5.0),
        (-13.0, 9.0),
    ],
    &[
        (-9.0, 37.0),
        (-9.0, 43.0),
        (-1.0, 44.0),
        (-4.0, 48.0),
        (3.0, 51.0),
        (8.0, 54.0),
        (10.0, 57.0),
        (12.0, 54.0),
        (21.0, 55.0),
        (24.0, 59.0),
        (30.0, 60.0),
        (22.0, 61.0),
        (25.0, 65.0),
        (18.0, 62.0),
        (16.0, 56.0),
        (11.0, 59.0),
        (5.0, 60.0),
        (14.0, 68.0),
        (26.0, 71.0),
        (41.0, 67.0),
        (60.0, 69.0),
        (72.0, 72.0),
        (100.0, 77.0),
        (115.0, 73.0),
        (140.0, 72.0),
        (170.0, 69.0),
        (180.0, 67.0),
        (178.0, 63.0),
        (163.0, 60.0),
        (157.0, 51.0),
        (155.0, 59.0),
        (136.0, 54.0),
        (140.0, 48.0),
        (129.0, 41.0),
        (128.0, 35.0),
        (122.0, 39.0),
        (121.0, 30.0),
        (110.0, 21.0),
        (108.0, 11.0),
        (101.0, 13.0),
        (103.0, 2.0),
        (98.0, 9.0),
        (94.0, 17.0),
        (88.0, 22.0),
        (80.0, 14.0),
        (77.0, 8.0),
        (72.0, 20.0),
        (61.0, 25.0),
        (50.0, 30.0),
        (56.0, 25.0),
        (59.0, 22.0),
        (45.0, 13.0),
        (35.0, 28.0),
        (36.0, 36.0),
        (27.0, 37.0),
        (28.0, 41.0),
        (41.0, 41.0),
        (37.0, 46.0),
        (28.0, 44.0),
        (26.0, 40.0),
        (22.0, 37.0),
        (19.0, 42.0),
        (13.0, 45.0),
        (18.0, 40.0),
        (16.0, 38.0),
        (9.0, 44.0),
        (3.0, 43.0),
        (0.0, 39.0),
        (-5.0, 36.0),
    ],
    &[
        (114.0, -22.0),
        (122.0, -18.0),
        (130.0, -12.0),
        (136.0, -12.0),
        (140.0, -17.0),
        (142.0, -11.0),
        (147.0, -19.0),
        (153.0, -26.0),
        (150.0, -37.0),
        (140.0, -38.0),
        (135.0, -33.0),
        (124.0, -33.0),
        (115.0, -34.0),
    ],
    &[
        (-180.0, -90.0),
        (-180.0, -78.0),
        (-150.0, -77.0),
        (-100.0, -73.0),
        (-62.0, -64.0),
        (-60.0, -75.0),
        (-20.0, -73.0),
        (20.0, -70.0),
        (60.0, -67.0),
        (110.0, -66.0),
        (160.0, -70.0),
        (180.0, -78.0),
        (180.0, -90.0),
    ],
    &[
        (-55.0, 60.0),
        (-43.0, 60.0),
        (-22.0, 70.0),
        (-18.0, 80.0),
        (-35.0, 83.0),
        (-60.0, 82.0),
        (-70.0, 77.0),
        (-54.0, 70.0),
    ],
    &[
        (44.0, -25.0),
        (47.0, -25.0),
        (50.0, -15.0),
        (49.0, -12.0),
        (44.0, -17.0),
    ],
    &[
        (-5.0, 50.0),
        (1.0, 51.0),
        (0.0, 54.0),
        (-2.0, 57.0),
        (-5.0, 58.0),
        (-5.0, 54.0),
    ],
    &[(-10.0, 52.0), (-6.0, 52.0), (-6.0, 55.0), (-9.0, 54.0)],
    &[
        (130.0, 32.0),
        (135.0, 34.0),
        (140.0, 35.0),
        (142.0, 40.0),
        (145.0, 44.0),
        (141.0, 45.0),
        (139.0, 38.0),
        (131.0, 34.0),
    ],
    &[
        (95.0, 5.0),
        (104.0, -2.0),
        (106.0, -6.0),
        (115.0, -8.0),
        (105.0, -7.0),
        (98.0, 1.0),
    ],
    &[
        (109.0, 1.0),
        (117.0, 7.0),
        (118.0, 1.0),
        (115.0, -4.0),
        (110.0, -3.0),
    ],
    &[
        (131.0, -1.0),
        (141.0, -3.0),
        (150.0, -10.0),
        (142.0, -9.0),
        (138.0, -8.0),
    ],
    &[
        (173.0, -35.0),
        (178.0, -38.0),
        (174.0, -42.0),
        (168.0, -46.0),
        (167.0, -45.0),
        (173.0, -40.0),
    ],
    &[(-24.0, 65.0), (-16.0, 64.0), (-14.0, 66.0), (-22.0, 66.0)],
];

pub const COTE_TERRE: (usize, usize) = (1024, 512);

/// Planisphère d'un globe ancien, en RGBA.
pub fn planisphere() -> Vec<u8> {
    let (l, h) = COTE_TERRE;
    let dedans = |lon: f32, lat: f32, p: &[(f32, f32)]| {
        let mut d = false;
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if (a.1 > lat) != (b.1 > lat) && lon < (b.0 - a.0) * (lat - a.1) / (b.1 - a.1) + a.0 {
                d = !d;
            }
        }
        d
    };
    let mut o = Vec::with_capacity(l * h * 4);
    for y in 0..h {
        for x in 0..l {
            let (lon, lat) = (
                (x as f32 + 0.5) / l as f32 * 360.0 - 180.0,
                90.0 - (y as f32 + 0.5) / h as f32 * 180.0,
            );
            // Un léger tremblé rend les côtes moins géométriques.
            let t = 1.1 * (lon * 0.9).sin() * (lat * 1.3).cos() + 0.7 * (lon * 2.3 + lat).sin();
            let terre = TERRES.iter().any(|p| dedans(lon + t, lat + t * 0.6, p));
            let c: Couleur = if terre {
                [206, 176, 118]
            } else {
                [92, 130, 136]
            };
            let grille = (lon.rem_euclid(30.0) < 0.5) || (lat.rem_euclid(30.0) < 0.5);
            o.extend(nuance(c, if grille { 0.82 } else { 1.0 }));
            o.push(255);
        }
    }
    o
}

pub const COTE_PAYSAGE: usize = 256;

/// Ce que l'on voit par la fenêtre, en RGBA.
pub fn paysage(jour: bool) -> Vec<u8> {
    let n = COTE_PAYSAGE;
    let mut o = Vec::with_capacity(n * n * 4);
    let melange = |a: V, b: V, t: f32| -> V { std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t) };
    for j in 0..n {
        for i in 0..n {
            let (x, y) = (i as f32 / n as f32, 1.0 - j as f32 / n as f32);
            let onde = |f: f32, p: f32| (x * f * TAU + p).sin();
            let loin = 0.36 + 0.05 * onde(1.0, 0.6) + 0.02 * onde(3.0, 2.0);
            let pres = 0.22 + 0.04 * onde(1.0, 3.4) + 0.008 * onde(9.0, 0.0);
            let mut c = if jour {
                let ciel = melange([214.0, 232.0, 244.0], [112.0, 170.0, 226.0], y);
                let nuage =
                    (onde(2.0, y * 9.0) + onde(3.0, 2.0 - y * 14.0) + onde(5.0, y * 23.0)) / 3.0;
                melange(
                    ciel,
                    [255.0; 3],
                    ((nuage - 0.25) * 1.6).clamp(0.0, 0.85) * (y - 0.3).max(0.0),
                )
            } else {
                let ciel = melange(
                    [92.0, 74.0, 98.0],
                    [12.0, 18.0, 44.0],
                    ((y - 0.3) * 1.7).clamp(0.0, 1.0),
                );
                let grain = (i * 7919 + j * 104_729) % 1543;
                let lune = (x - 0.72).hypot(y - 0.78);
                if lune < 0.05 {
                    [246.0, 240.0, 214.0]
                } else if grain == 0 && y > 0.45 {
                    [220.0, 224.0, 240.0]
                } else {
                    melange(ciel, [150.0, 150.0, 160.0], (0.1 - lune).max(0.0) * 4.0)
                }
            };
            for (crete, teinte) in [(loin, [128.0, 160.0, 140.0]), (pres, [84.0, 124.0, 70.0])] {
                if y < crete {
                    c = if jour {
                        teinte
                    } else {
                        teinte.map(|v: f32| v * 0.16)
                    };
                }
            }
            o.extend(c.map(|v| v.clamp(0.0, 255.0) as u8));
            o.push(255);
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_formes_tiennent_dans_leur_boite_et_sont_bien_orientees() {
        for objet in Objet::CATALOGUE {
            let mut d = Decor::new(objet);
            for k in [1.0, 0.6, 1.7] {
                d.taille = objet.mesures().map(|t| t * k);
                let parties = construire(&d);
                assert!(!parties.is_empty());
                for (role, m) in &parties {
                    let n = m.points.len();
                    assert!(
                        n > 0 && m.normales.len() == n && m.uv.len() == n && m.couleurs.len() == n
                    );
                    for p in &m.points {
                        let [l, h, prof] = d.taille;
                        assert!(
                            p[0].abs() <= l / 2.0 + 1e-3
                                && p[2].abs() <= prof / 2.0 + 1e-3
                                && (-1e-3..=h + 1e-3).contains(&p[1]),
                            "{objet:?} {role:?} {p:?}"
                        );
                    }
                    for v in &m.normales {
                        let l = v.iter().map(|c| c * c).sum::<f32>().sqrt();
                        assert!((l - 1.0).abs() < 0.01, "{objet:?} {role:?} {v:?}");
                    }
                    let (mut bons, mut total) = (0, 0);
                    for t in m.indices.as_chunks::<3>().0 {
                        let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.points[i as usize]);
                        let u: V = std::array::from_fn(|k| b[k] - a[k]);
                        let v: V = std::array::from_fn(|k| c[k] - a[k]);
                        let f = [
                            u[1] * v[2] - u[2] * v[1],
                            u[2] * v[0] - u[0] * v[2],
                            u[0] * v[1] - u[1] * v[0],
                        ];
                        let nn = m.normales[t[0] as usize];
                        let s: f32 = (0..3).map(|k| f[k] * nn[k]).sum();
                        if f.iter().map(|c| c * c).sum::<f32>() > 1e-14 {
                            total += 1;
                            bons += (s > 0.0) as usize;
                        }
                    }
                    assert!(
                        bons * 100 >= total * 97,
                        "{objet:?} {role:?} {bons}/{total}"
                    );
                }
            }
        }
    }

    #[test]
    fn le_planisphere_place_paris_et_l_atlantique() {
        let p = planisphere();
        let (l, h) = COTE_TERRE;
        let terre = |lon: f32, lat: f32| {
            let x = ((lon + 180.0) / 360.0 * l as f32) as usize;
            let y = ((90.0 - lat) / 180.0 * h as f32) as usize;
            p[(y * l + x) * 4] > 130
        };
        for (lon, lat) in [
            (2.4, 47.5),
            (-100.0, 40.0),
            (20.0, 5.0),
            (100.0, 50.0),
            (134.0, -25.0),
            (-55.0, -10.0),
        ] {
            assert!(terre(lon, lat), "{lon} {lat}");
        }
        for (lon, lat) in [(-35.0, 35.0), (-140.0, 10.0), (75.0, -25.0), (-15.0, -30.0)] {
            assert!(!terre(lon, lat), "{lon} {lat}");
        }
    }
}
