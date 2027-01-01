//! La pièce et ses meubles. Unités : mètres et degrés.
//!
//! Le sol est le plan (x, z), centré sur l'origine. Un meuble d'angle 0 est
//! tourné vers +z ; son dos est donc du côté -z.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{decors::Decor, livres::Livre, rangement::Rayon};

pub const COTE_MIN: f32 = 2.0;
pub const COTE_MAX: f32 = 20.0;
pub const HAUTEUR_MIN: f32 = 2.0;
pub const HAUTEUR_MAX: f32 = 6.0;
/// Deux meubles qui se touchent ne se chevauchent pas.
const TOLERANCE: f32 = 0.002;
const PAS_GRILLE: f32 = 0.05;
const PORTEE_MUR: f32 = 0.35;
const PORTEE_VOISIN: f32 = 0.12;

pub type Couleur = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Matiere {
    Parquet,
    Carrelage,
    Pierre,
    Moquette,
    Peinture,
    PapierPeint,
    Brique,
    Bois,
    Poutres,
}

impl Matiere {
    pub const TOUTES: [Matiere; 9] = [
        Self::Parquet,
        Self::Carrelage,
        Self::Pierre,
        Self::Moquette,
        Self::Peinture,
        Self::PapierPeint,
        Self::Brique,
        Self::Bois,
        Self::Poutres,
    ];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Parquet => "Parquet",
            Self::Carrelage => "Carrelage",
            Self::Pierre => "Pierre",
            Self::Moquette => "Moquette",
            Self::Peinture => "Peinture",
            Self::PapierPeint => "Papier peint",
            Self::Brique => "Brique",
            Self::Bois => "Bois",
            Self::Poutres => "Poutres",
        }
    }

    pub fn couleur_habituelle(self) -> Couleur {
        match self {
            Self::Parquet => [168, 116, 70],
            Self::Carrelage => [214, 208, 196],
            Self::Pierre => [164, 156, 142],
            Self::Moquette => [110, 48, 52],
            Self::Peinture => [226, 218, 200],
            Self::PapierPeint => [62, 92, 82],
            Self::Brique => [158, 82, 62],
            Self::Bois => [128, 84, 52],
            Self::Poutres => [92, 62, 42],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    pub matiere: Matiere,
    pub couleur: Couleur,
    /// Nom d'un fichier du dossier `images`, qui remplace la matière.
    pub image: Option<String>,
    /// Agrandissement du motif (1 = taille réelle).
    pub echelle: f32,
}

impl Surface {
    pub fn new(matiere: Matiere) -> Self {
        Self {
            matiere,
            couleur: matiere.couleur_habituelle(),
            image: None,
            echelle: 1.0,
        }
    }
}

/// Les murs, dans l'ordre de `Piece::murs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mur {
    Fond,
    Droite,
    Entree,
    Gauche,
}

impl Mur {
    pub const TOUS: [Mur; 4] = [Self::Fond, Self::Droite, Self::Entree, Self::Gauche];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Fond => "Mur du fond",
            Self::Droite => "Mur de droite",
            Self::Entree => "Mur d'entrée",
            Self::Gauche => "Mur de gauche",
        }
    }

    fn d_angle(angle: f32) -> Self {
        match (angle / 90.0).round().rem_euclid(4.0) as i32 {
            1 => Self::Gauche,
            2 => Self::Entree,
            3 => Self::Droite,
            _ => Self::Fond,
        }
    }

    /// Angle d'un meuble adossé à ce mur et tourné vers la pièce.
    pub fn angle(self) -> f32 {
        match self {
            Self::Fond => 0.0,
            Self::Gauche => 90.0,
            Self::Entree => 180.0,
            Self::Droite => 270.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub largeur: f32,
    pub profondeur: f32,
    pub hauteur: f32,
    pub sol: Surface,
    pub plafond: Surface,
    pub murs: [Surface; 4],
    #[serde(default)]
    pub ambiance: Ambiance,
    /// Force des lampes du plafond ; 0 les éteint.
    #[serde(default = "plein")]
    pub eclairage: f32,
}

fn plein() -> f32 {
    1.0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Ambiance {
    Jour,
    #[default]
    Soir,
}

impl Ambiance {
    pub const TOUTES: [Ambiance; 2] = [Self::Jour, Self::Soir];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Jour => "Jour",
            Self::Soir => "Soir",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Style {
    Classique,
    Moderne,
    Industriel,
    Echelle,
    Vitrine,
}

impl Style {
    pub const TOUS: [Style; 5] = [
        Self::Classique,
        Self::Moderne,
        Self::Industriel,
        Self::Echelle,
        Self::Vitrine,
    ];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Classique => "Classique",
            Self::Moderne => "Moderne",
            Self::Industriel => "Industrielle",
            Self::Echelle => "Échelle",
            Self::Vitrine => "Vitrine",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Finition {
    Bois,
    Laque,
    Metal,
}

impl Finition {
    pub const TOUTES: [Finition; 3] = [Self::Bois, Self::Laque, Self::Metal];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Bois => "Bois",
            Self::Laque => "Laque",
            Self::Metal => "Métal",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bibliotheque {
    pub id: u32,
    pub style: Style,
    pub finition: Finition,
    pub couleur: Couleur,
    pub x: f32,
    pub z: f32,
    pub angle: f32,
    pub largeur: f32,
    pub hauteur: f32,
    pub profondeur: f32,
    pub etageres: u32,
}

impl Bibliotheque {
    pub const LARGEUR: (f32, f32) = (0.4, 4.0);
    pub const HAUTEUR: (f32, f32) = (0.5, 5.0);
    pub const PROFONDEUR: (f32, f32) = (0.2, 0.8);

    pub fn new(style: Style) -> Self {
        let (finition, couleur, largeur, hauteur, profondeur, etageres) = match style {
            Style::Classique => (Finition::Bois, [112, 68, 40], 1.2, 2.2, 0.35, 6),
            Style::Moderne => (Finition::Laque, [236, 234, 228], 1.4, 1.9, 0.33, 5),
            Style::Industriel => (Finition::Bois, [156, 112, 72], 1.4, 2.0, 0.35, 5),
            Style::Echelle => (Finition::Bois, [184, 142, 96], 0.7, 1.9, 0.45, 5),
            Style::Vitrine => (Finition::Bois, [84, 48, 34], 1.0, 2.1, 0.4, 5),
        };
        Self {
            id: 0,
            style,
            finition,
            couleur,
            x: 0.0,
            z: 0.0,
            angle: 0.0,
            largeur,
            hauteur,
            profondeur,
            etageres,
        }
    }

    /// Il faut au moins 20 cm par étagère pour y loger un livre de poche.
    pub fn etageres_max(&self) -> u32 {
        ((self.hauteur / 0.2) as u32).clamp(1, 16)
    }

    /// Axes unitaires au sol : (côté droit, avant).
    fn axes(&self) -> [(f32, f32); 2] {
        let (s, c) = self.angle.to_radians().sin_cos();
        [(c, -s), (s, c)]
    }

    pub fn coins(&self) -> [(f32, f32); 4] {
        let [d, a] = self.axes();
        let (l, p) = (self.largeur / 2.0, self.profondeur / 2.0);
        [(-l, -p), (l, -p), (l, p), (-l, p)]
            .map(|(u, v)| (self.x + d.0 * u + a.0 * v, self.z + d.1 * u + a.1 * v))
    }

    /// Coordonnées d'un point du sol dans le repère du meuble.
    pub fn vers_local(&self, x: f32, z: f32) -> (f32, f32) {
        let [d, a] = self.axes();
        let (dx, dz) = (x - self.x, z - self.z);
        (dx * d.0 + dz * d.1, dx * a.0 + dz * a.1)
    }

    /// Demi-encombrement au sol, parallèlement aux murs.
    fn demi_emprise(&self) -> (f32, f32) {
        let [d, a] = self.axes();
        let (l, p) = (self.largeur / 2.0, self.profondeur / 2.0);
        (d.0.abs() * l + a.0.abs() * p, d.1.abs() * l + a.1.abs() * p)
    }

    fn chevauche(&self, autre: &Self) -> bool {
        // Théorème des axes séparateurs, sur les axes des deux rectangles.
        let (ca, cb) = (self.coins(), autre.coins());
        self.axes().into_iter().chain(autre.axes()).all(|axe| {
            let etendue = |coins: &[(f32, f32); 4]| {
                coins.iter().fold((f32::MAX, f32::MIN), |(min, max), c| {
                    let p = c.0 * axe.0 + c.1 * axe.1;
                    (min.min(p), max.max(p))
                })
            };
            let (a, b) = (etendue(&ca), etendue(&cb));
            a.1 - TOLERANCE > b.0 && b.1 - TOLERANCE > a.0
        })
    }

    /// Distance (signée) entre un point du sol et le meuble.
    pub fn distance(&self, x: f32, z: f32) -> f32 {
        let (u, v) = self.vers_local(x, z);
        let (du, dv) = (
            u.abs() - self.largeur / 2.0,
            v.abs() - self.profondeur / 2.0,
        );
        du.max(0.0).hypot(dv.max(0.0)) + du.max(dv).min(0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refus {
    HorsPiece,
    TropHaut,
    Chevauchement,
}

impl Refus {
    pub fn message(self) -> &'static str {
        match self {
            Self::HorsPiece => "Impossible : l'objet sortirait de la pièce.",
            Self::TropHaut => "Impossible : l'objet serait plus haut que le plafond.",
            Self::Chevauchement => "Impossible : il n'y a pas la place à cet endroit.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Projet {
    pub piece: Piece,
    pub bibliotheques: Vec<Bibliotheque>,
    prochain_id: u32,
    #[serde(default)]
    pub livres: Vec<Arc<Livre>>,
    #[serde(default)]
    pub rayons: Vec<Rayon>,
    #[serde(default)]
    pub decors: Vec<Decor>,
}

impl Default for Projet {
    fn default() -> Self {
        let mur = || Surface::new(Matiere::Peinture);
        let mut projet = Self {
            piece: Piece {
                largeur: 5.0,
                profondeur: 4.0,
                hauteur: 2.7,
                sol: Surface::new(Matiere::Parquet),
                plafond: Surface {
                    couleur: [242, 238, 230],
                    ..mur()
                },
                murs: [mur(), mur(), mur(), mur()],
                ambiance: Ambiance::Soir,
                eclairage: 1.0,
            },
            bibliotheques: Vec::new(),
            prochain_id: 1,
            livres: Vec::new(),
            rayons: Vec::new(),
            decors: Vec::new(),
        };
        projet.ajouter(Style::Classique);
        projet
    }
}

impl Projet {
    pub fn bibliotheque(&self, id: u32) -> Option<&Bibliotheque> {
        self.bibliotheques.iter().find(|b| b.id == id)
    }

    /// Refuse un projet qui mettrait l'application en défaut, par exemple
    /// une sauvegarde modifiée à la main.
    pub fn verifier(&self) -> Result<(), &'static str> {
        let entre = |v: f32, (min, max): (f32, f32)| (min - 0.01..=max + 0.01).contains(&v);
        let p = &self.piece;
        let cotes = (COTE_MIN, COTE_MAX);
        if !entre(p.largeur, cotes)
            || !entre(p.profondeur, cotes)
            || !entre(p.hauteur, (HAUTEUR_MIN, HAUTEUR_MAX))
            || !entre(p.eclairage, (0.0, 2.0))
            || [&p.sol, &p.plafond]
                .into_iter()
                .chain(&p.murs)
                .any(|s| !entre(s.echelle, (0.1, 10.0)))
        {
            return Err("pièce hors limites");
        }
        let mut ids = std::collections::HashSet::new();
        for b in &self.bibliotheques {
            let bon = entre(b.largeur, Bibliotheque::LARGEUR)
                && entre(b.hauteur, Bibliotheque::HAUTEUR)
                && entre(b.profondeur, Bibliotheque::PROFONDEUR)
                && entre(b.x, (-COTE_MAX, COTE_MAX))
                && entre(b.z, (-COTE_MAX, COTE_MAX))
                && b.angle.is_finite()
                && (1..=b.etageres_max().max(1)).contains(&b.etageres);
            if !bon || !ids.insert(b.id) || b.id >= self.prochain_id {
                return Err("bibliothèque hors limites");
            }
        }
        for d in &self.decors {
            let bon = d.taille.iter().all(|t| entre(*t, (0.01, COTE_MAX)))
                && entre(d.x, (-COTE_MAX, COTE_MAX))
                && entre(d.z, (-COTE_MAX, COTE_MAX))
                && entre(d.y, (0.0, HAUTEUR_MAX))
                && d.angle.is_finite();
            if !bon || !ids.insert(d.id) || d.id >= self.prochain_id {
                return Err("décor hors limites");
            }
        }
        let mut ids = std::collections::HashSet::new();
        if !self.livres.iter().all(|l| ids.insert(l.id)) {
            return Err("livre en double");
        }
        let mut places = std::collections::HashSet::new();
        let mut rayons = std::collections::HashSet::new();
        for r in &self.rayons {
            if !rayons.insert((r.meuble, r.etagere)) {
                return Err("étagère en double");
            }
            if !r
                .livres
                .iter()
                .all(|id| ids.contains(id) && places.insert(*id))
            {
                return Err("rangement incohérent");
            }
        }
        Ok(())
    }

    /// Ce qui occupe la pièce : bas du volume, et boîte posée au sol dont
    /// `hauteur` est le sommet.
    fn volumes(&self) -> Vec<(f32, Bibliotheque)> {
        self.bibliotheques
            .iter()
            .map(|b| (0.0, b.clone()))
            .chain(
                self.decors
                    .iter()
                    .filter(|d| !d.objet.se_traverse())
                    .map(|d| (d.y, d.boite())),
            )
            .collect()
    }

    fn volume_valide(
        &self,
        bas: f32,
        b: &Bibliotheque,
        autres: &[(f32, Bibliotheque)],
    ) -> Result<(), Refus> {
        let (ex, ez) = b.demi_emprise();
        if b.x.abs() + ex > self.piece.largeur / 2.0 + TOLERANCE
            || b.z.abs() + ez > self.piece.profondeur / 2.0 + TOLERANCE
        {
            return Err(Refus::HorsPiece);
        }
        if b.hauteur > self.piece.hauteur + TOLERANCE {
            return Err(Refus::TropHaut);
        }
        if autres.iter().any(|(autre_bas, autre)| {
            autre.id != b.id
                && bas < autre.hauteur - TOLERANCE
                && *autre_bas < b.hauteur - TOLERANCE
                && b.chevauche(autre)
        }) {
            return Err(Refus::Chevauchement);
        }
        Ok(())
    }

    /// Vérifie un emplacement, en ignorant le meuble de même identifiant.
    pub fn placement_valide(&self, b: &Bibliotheque) -> Result<(), Refus> {
        self.volume_valide(0.0, b, &self.volumes())
    }

    pub fn decor_valide(&self, d: &Decor) -> Result<(), Refus> {
        let autres = if d.objet.se_traverse() {
            Vec::new()
        } else {
            self.volumes()
        };
        self.volume_valide(d.y, &d.boite(), &autres)
    }

    pub fn element_existe(&self, id: u32) -> bool {
        self.bibliotheque(id).is_some() || self.decor(id).is_some()
    }

    pub fn decor(&self, id: u32) -> Option<&Decor> {
        self.decors.iter().find(|d| d.id == id)
    }

    /// Ramène un décor dans la pièce, contre son mur s'il est accroché.
    fn ramener_decor(&self, d: &mut Decor, mur: Option<Mur>) {
        let h = self.piece.hauteur;
        d.y = if d.objet.accroche() {
            d.y.clamp(0.0, (h - d.taille[1]).max(0.0))
        } else {
            0.0
        };
        let mut b = d.boite();
        if let Some(mur) = mur {
            self.adosser(&mut b, mur);
        }
        self.ramener(&mut b);
        (d.x, d.z, d.angle) = (b.x, b.z, b.angle);
    }

    pub fn remplacer_decor(&mut self, d: Decor) -> Result<(), Refus> {
        self.decor_valide(&d)?;
        if let Some(place) = self.decors.iter_mut().find(|a| a.id == d.id) {
            *place = d;
        }
        Ok(())
    }

    /// Change les mesures, l'angle ou l'aspect d'un décor.
    pub fn ajuster_decor(&mut self, mut d: Decor) -> Result<(), Refus> {
        let mur = d.objet.accroche().then(|| Mur::d_angle(d.angle));
        self.ramener_decor(&mut d, mur);
        self.remplacer_decor(d)
    }

    /// Aimante un décor que l'on déplace. Un objet accroché reste sur un mur.
    pub fn aligner_decor(&self, mut d: Decor, aimant: bool) -> Decor {
        let (mur, distance) = self.mur_proche(d.x, d.z);
        let colle = d.objet.accroche()
            || (aimant && d.objet.s_adosse() && distance < d.taille[2] / 2.0 + PORTEE_MUR);
        if aimant {
            for v in [&mut d.x, &mut d.z, &mut d.y] {
                *v = (*v / PAS_GRILLE).round() * PAS_GRILLE;
            }
        }
        if d.objet == crate::decors::Objet::Porte {
            d.y = 0.0;
        }
        self.ramener_decor(&mut d, colle.then_some(mur));
        d
    }

    /// Ajoute un décor à une place libre ; `None` s'il n'y en a plus.
    pub fn ajouter_decor(&mut self, mut d: Decor) -> Option<u32> {
        let k = (self.piece.hauteur / d.taille[1]).min(1.0);
        if d.objet.se_deforme() {
            d.taille[1] *= k;
        } else {
            d.taille = d.taille.map(|t| t * k);
        }
        d.y = d.y.min(self.piece.hauteur - d.taille[1]);
        d.id = u32::MAX;
        let autres = if d.objet.se_traverse() {
            Vec::new()
        } else {
            self.volumes()
        };
        let (x, z, angle) = if d.objet.accroche() || d.objet.s_adosse() {
            self.place_libre_parmi(&d.boite(), d.y, &autres, !d.objet.accroche())?
        } else {
            self.place_centrale(&d.boite(), &autres)?
        };
        (d.x, d.z, d.angle) = (x, z, angle);
        d.id = self.prochain_id;
        self.prochain_id += 1;
        let id = d.id;
        self.decors.push(d);
        Some(id)
    }

    /// La place libre la plus proche du centre de la pièce.
    fn place_centrale(
        &self,
        modele: &Bibliotheque,
        autres: &[(f32, Bibliotheque)],
    ) -> Option<(f32, f32, f32)> {
        let pas = 0.2;
        let (nx, nz) = (
            (self.piece.largeur / 2.0 / pas) as i32,
            (self.piece.profondeur / 2.0 / pas) as i32,
        );
        let mut places: Vec<(f32, f32)> = (-nx..=nx)
            .flat_map(|i| (-nz..=nz).map(move |j| (i as f32 * pas, j as f32 * pas)))
            .collect();
        places.sort_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
        places.into_iter().find_map(|(x, z)| {
            let essai = Bibliotheque {
                x,
                z,
                angle: 0.0,
                ..modele.clone()
            };
            self.volume_valide(0.0, &essai, autres)
                .is_ok()
                .then_some((x, z, 0.0))
        })
    }

    /// Remplace le meuble de même identifiant si le résultat est valide.
    pub fn remplacer(&mut self, b: Bibliotheque) -> Result<(), Refus> {
        self.placement_valide(&b)?;
        if let Some(place) = self.bibliotheques.iter_mut().find(|a| a.id == b.id) {
            *place = b;
        }
        Ok(())
    }

    /// Change les mesures ou l'angle d'un meuble. Son dos reste en place, et
    /// il est ramené dans la pièce s'il en dépasse.
    pub fn ajuster(&mut self, mut b: Bibliotheque) -> Result<(), Refus> {
        let Some(avant) = self.bibliotheque(b.id) else {
            return Ok(());
        };
        if avant.angle == b.angle {
            let recul = (b.profondeur - avant.profondeur) / 2.0;
            let [_, a] = b.axes();
            b.x += a.0 * recul;
            b.z += a.1 * recul;
        }
        b.etageres = b.etageres.clamp(1, b.etageres_max());
        self.ramener(&mut b);
        self.remplacer(b)
    }

    pub fn supprimer(&mut self, id: u32) {
        self.bibliotheques.retain(|b| b.id != id);
        self.decors.retain(|d| d.id != id);
    }

    fn inserer(&mut self, mut b: Bibliotheque) -> Option<u32> {
        let (x, z, angle) = self.place_libre(&b)?;
        (b.x, b.z, b.angle) = (x, z, angle);
        b.id = self.prochain_id;
        self.prochain_id += 1;
        let id = b.id;
        self.bibliotheques.push(b);
        Some(id)
    }

    /// Ajoute une bibliothèque contre un mur ; `None` s'il n'y a plus de place.
    pub fn ajouter(&mut self, style: Style) -> Option<u32> {
        let mut b = Bibliotheque::new(style);
        b.hauteur = b.hauteur.min(self.piece.hauteur);
        b.etageres = b.etageres.min(b.etageres_max());
        self.inserer(b)
    }

    /// Duplique un meuble, juste à côté de l'original si c'est possible.
    pub fn dupliquer(&mut self, id: u32) -> Option<u32> {
        if let Some(d) = self.decor(id).cloned() {
            return self.dupliquer_decor(d);
        }
        let original = self.bibliotheque(id)?.clone();
        for sens in [1.0, -1.0] {
            let mut copie = original.clone();
            let [d, _] = copie.axes();
            copie.id = self.prochain_id;
            copie.x += d.0 * copie.largeur * sens;
            copie.z += d.1 * copie.largeur * sens;
            if self.placement_valide(&copie).is_ok() {
                self.prochain_id += 1;
                let id = copie.id;
                self.bibliotheques.push(copie);
                return Some(id);
            }
        }
        self.inserer(original)
    }

    fn dupliquer_decor(&mut self, original: Decor) -> Option<u32> {
        for sens in [1.0, -1.0] {
            let mut copie = original.clone();
            let [d, _] = copie.boite().axes();
            copie.id = self.prochain_id;
            copie.x += d.0 * copie.taille[0] * sens;
            copie.z += d.1 * copie.taille[0] * sens;
            if self.decor_valide(&copie).is_ok() {
                self.prochain_id += 1;
                let id = copie.id;
                self.decors.push(copie);
                return Some(id);
            }
        }
        self.ajouter_decor(original)
    }

    fn place_libre(&self, modele: &Bibliotheque) -> Option<(f32, f32, f32)> {
        self.place_libre_parmi(modele, 0.0, &self.volumes(), true)
    }

    /// Cherche une place contre les murs, puis, si `milieu`, dans la pièce.
    fn place_libre_parmi(
        &self,
        modele: &Bibliotheque,
        bas: f32,
        autres: &[(f32, Bibliotheque)],
        milieu: bool,
    ) -> Option<(f32, f32, f32)> {
        let mut essai = modele.clone();
        essai.id = u32::MAX;
        for mur in Mur::TOUS {
            essai.angle = mur.angle();
            let course = match mur {
                Mur::Fond | Mur::Entree => self.piece.largeur,
                Mur::Gauche | Mur::Droite => self.piece.profondeur,
            } - essai.largeur;
            for i in 0..=(course.max(0.0) / 0.1) as i32 {
                // Du centre du mur vers ses extrémités.
                let ecart = ((i + 1) / 2) as f32 * if i % 2 == 0 { 0.1 } else { -0.1 };
                (essai.x, essai.z) = match mur {
                    Mur::Fond | Mur::Entree => (ecart, 0.0),
                    Mur::Gauche | Mur::Droite => (0.0, ecart),
                };
                self.adosser(&mut essai, mur);
                if self.volume_valide(bas, &essai, autres).is_ok() {
                    return Some((essai.x, essai.z, essai.angle));
                }
            }
        }
        if !milieu {
            return None;
        }
        essai.angle = 0.0;
        let pas = 0.25;
        let (nx, nz) = (
            (self.piece.largeur / pas) as i32,
            (self.piece.profondeur / pas) as i32,
        );
        for i in 0..=nz {
            for j in 0..=nx {
                essai.x = j as f32 * pas - self.piece.largeur / 2.0;
                essai.z = i as f32 * pas - self.piece.profondeur / 2.0;
                if self.volume_valide(bas, &essai, autres).is_ok() {
                    return Some((essai.x, essai.z, essai.angle));
                }
            }
        }
        None
    }

    fn adosser(&self, b: &mut Bibliotheque, mur: Mur) {
        b.angle = mur.angle();
        let x = (self.piece.largeur - b.profondeur) / 2.0;
        let z = (self.piece.profondeur - b.profondeur) / 2.0;
        match mur {
            Mur::Fond => b.z = -z,
            Mur::Entree => b.z = z,
            Mur::Gauche => b.x = -x,
            Mur::Droite => b.x = x,
        }
    }

    fn ramener(&self, b: &mut Bibliotheque) {
        let (ex, ez) = b.demi_emprise();
        let (mx, mz) = (
            (self.piece.largeur / 2.0 - ex).max(0.0),
            (self.piece.profondeur / 2.0 - ez).max(0.0),
        );
        b.x = b.x.clamp(-mx, mx);
        b.z = b.z.clamp(-mz, mz);
    }

    fn mur_proche(&self, x: f32, z: f32) -> (Mur, f32) {
        let (dx, dz) = (self.piece.largeur / 2.0, self.piece.profondeur / 2.0);
        [
            (Mur::Fond, z + dz),
            (Mur::Entree, dz - z),
            (Mur::Gauche, x + dx),
            (Mur::Droite, dx - x),
        ]
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .expect("quatre murs")
    }

    /// Aimante un meuble que l'on déplace : murs, puis voisins, puis grille.
    pub fn aligner(&self, mut b: Bibliotheque) -> Bibliotheque {
        let (mur, distance) = self.mur_proche(b.x, b.z);
        b.x = (b.x / PAS_GRILLE).round() * PAS_GRILLE;
        b.z = (b.z / PAS_GRILLE).round() * PAS_GRILLE;
        if distance < b.profondeur / 2.0 + PORTEE_MUR {
            self.adosser(&mut b, mur);
        }
        for voisin in &self.bibliotheques {
            let meme_angle = (voisin.angle - b.angle).rem_euclid(360.0);
            if voisin.id == b.id || meme_angle.min(360.0 - meme_angle) > 0.5 {
                continue;
            }
            let (u, v) = voisin.vers_local(b.x, b.z);
            let contact = (voisin.largeur + b.largeur) / 2.0;
            // Les dos s'alignent, même si les profondeurs diffèrent.
            let dos = (b.profondeur - voisin.profondeur) / 2.0;
            if (u.abs() - contact).abs() < PORTEE_VOISIN && (v - dos).abs() < PORTEE_VOISIN {
                let [d, a] = voisin.axes();
                let u = contact.copysign(u);
                b.x = voisin.x + d.0 * u + a.0 * dos;
                b.z = voisin.z + d.1 * u + a.1 * dos;
                break;
            }
        }
        self.ramener(&mut b);
        b
    }

    /// Redimensionne la pièce. Les meubles adossés suivent leur mur. Si un
    /// meuble ne tient plus, rien ne change.
    pub fn redimensionner_piece(
        &mut self,
        largeur: f32,
        profondeur: f32,
        hauteur: f32,
    ) -> Result<(), Refus> {
        let mut essai = self.clone();
        essai.piece.largeur = largeur.clamp(COTE_MIN, COTE_MAX);
        essai.piece.profondeur = profondeur.clamp(COTE_MIN, COTE_MAX);
        essai.piece.hauteur = hauteur.clamp(HAUTEUR_MIN, HAUTEUR_MAX);
        let gx = (essai.piece.largeur - self.piece.largeur) / 2.0;
        let gz = (essai.piece.profondeur - self.piece.profondeur) / 2.0;
        for b in &mut essai.bibliotheques {
            let (ex, ez) = b.demi_emprise();
            if self.piece.largeur / 2.0 - b.x.abs() - ex < 0.02 {
                b.x += gx.copysign(gx * b.x);
            }
            if self.piece.profondeur / 2.0 - b.z.abs() - ez < 0.02 {
                b.z += gz.copysign(gz * b.z);
            }
        }
        let plafond = essai.piece.hauteur;
        for d in &mut essai.decors {
            let (ex, ez) = d.boite().demi_emprise();
            if self.piece.largeur / 2.0 - d.x.abs() - ex < 0.02 {
                d.x += gx.copysign(gx * d.x);
            }
            if self.piece.profondeur / 2.0 - d.z.abs() - ez < 0.02 {
                d.z += gz.copysign(gz * d.z);
            }
            // Un cadre descend avec le plafond, tant qu'il a la place.
            d.y = d.y.min((plafond - d.taille[1]).max(0.0));
        }
        let volumes = essai.volumes();
        for (bas, b) in &volumes {
            essai.volume_valide(*bas, b, &volumes)?;
        }
        for d in &essai.decors {
            essai.decor_valide(d)?;
        }
        *self = essai;
        Ok(())
    }

    /// Ce que l'on contourne en marchant.
    fn obstacles(&self) -> Vec<Bibliotheque> {
        let decors = self
            .decors
            .iter()
            .filter(|d| !d.objet.se_traverse() && !d.objet.accroche());
        self.bibliotheques
            .iter()
            .cloned()
            .chain(decors.map(Decor::boite))
            .collect()
    }

    fn libre(&self, obstacles: &[Bibliotheque], x: f32, z: f32, rayon: f32) -> bool {
        x.abs() + rayon <= self.piece.largeur / 2.0
            && z.abs() + rayon <= self.piece.profondeur / 2.0
            && obstacles.iter().all(|b| b.distance(x, z) >= rayon)
    }

    /// Point libre d'où commencer la visite : côté entrée, face au fond.
    pub fn depart_visite(&self, rayon: f32) -> Option<(f32, f32)> {
        let obstacles = self.obstacles();
        let pas = 0.1;
        let (nx, nz) = (
            (self.piece.largeur / 2.0 / pas) as i32,
            (self.piece.profondeur / 2.0 / pas) as i32,
        );
        (-nx..=nx)
            .flat_map(|i| (-nz..=nz).map(move |j| (i as f32 * pas, j as f32 * pas)))
            .filter(|&(x, z)| self.libre(&obstacles, x, z, rayon))
            .min_by(|a, b| {
                let ecart = |p: &(f32, f32)| p.0.hypot(p.1 - self.piece.profondeur * 0.3);
                ecart(a).total_cmp(&ecart(b))
            })
    }

    /// Avance d'un pas de visite, en glissant le long des obstacles.
    pub fn deplacer(
        &self,
        (mut x, mut z): (f32, f32),
        (dx, dz): (f32, f32),
        rayon: f32,
    ) -> (f32, f32) {
        // Petits pas : on ne traverse pas un meuble, même si l'image saccade.
        let obstacles = self.obstacles();
        let n = (dx.hypot(dz) / 0.05).ceil().max(1.0) as i32;
        let (px, pz) = (dx / n as f32, dz / n as f32);
        for _ in 0..n {
            if self.libre(&obstacles, x + px, z + pz, rayon) {
                x += px;
                z += pz;
            } else if self.libre(&obstacles, x + px, z, rayon) {
                x += px;
            } else if self.libre(&obstacles, x, z + pz, rayon) {
                z += pz;
            } else {
                break;
            }
        }
        (x, z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vide() -> Projet {
        let mut p = Projet::default();
        p.bibliotheques.clear();
        p
    }

    fn poser(p: &mut Projet, x: f32, z: f32, angle: f32) -> u32 {
        let id = p.ajouter(Style::Classique).unwrap();
        let b = p.bibliotheques.last_mut().unwrap();
        (b.x, b.z, b.angle) = (x, z, angle);
        id
    }

    #[test]
    fn hors_piece_trop_haut_et_chevauchement_sont_refuses() {
        let mut p = vide();
        let id = poser(&mut p, 0.0, 0.0, 0.0);
        let b = p.bibliotheque(id).unwrap().clone();
        assert_eq!(p.placement_valide(&b), Ok(()));
        let dehors = Bibliotheque {
            x: 2.0,
            ..b.clone()
        };
        assert_eq!(p.placement_valide(&dehors), Err(Refus::HorsPiece));
        let haut = Bibliotheque {
            hauteur: 2.8,
            ..b.clone()
        };
        assert_eq!(p.placement_valide(&haut), Err(Refus::TropHaut));
        let dessus = Bibliotheque {
            id: 99,
            x: 0.5,
            ..b
        };
        assert_eq!(p.placement_valide(&dessus), Err(Refus::Chevauchement));
    }

    #[test]
    fn un_cadre_tient_au_dessus_d_un_meuble_bas_mais_pas_derriere_un_haut() {
        use crate::decors::{Decor, Objet};
        let mut p = vide();
        let id = p.ajouter(Style::Classique).unwrap();
        let mut bas = p.bibliotheque(id).unwrap().clone();
        (bas.hauteur, bas.etageres) = (1.0, 3);
        p.remplacer(bas.clone()).unwrap();
        let cadre = p.ajouter_decor(Decor::new(Objet::Cadre)).unwrap();
        let c = p.decor(cadre).unwrap().clone();
        assert!((c.x - bas.x).abs() < 1e-3 && c.y > 1.0, "{c:?}");
        bas.hauteur = 2.2;
        assert_eq!(p.remplacer(bas), Err(Refus::Chevauchement));
    }

    #[test]
    fn tous_les_decors_se_posent_se_dupliquent_et_s_ajustent() {
        use crate::decors::{Decor, Objet};
        let mut p = vide();
        p.redimensionner_piece(8.0, 8.0, 2.7).unwrap();
        for o in Objet::CATALOGUE {
            let id = p.ajouter_decor(Decor::new(o)).unwrap();
            let copie = p.dupliquer(id).unwrap();
            let mut d = p.decor(copie).unwrap().clone();
            assert!(p.decor_valide(&d).is_ok(), "{d:?}");
            d.taille = d.taille.map(|t| t * 0.9);
            p.ajuster_decor(d).unwrap();
        }
        assert!(p.verifier().is_ok());
        p.supprimer(p.decors[0].id);
        assert_eq!(p.decors.len(), Objet::CATALOGUE.len() * 2 - 1);
    }

    #[test]
    fn un_objet_mural_reste_au_mur_et_suit_la_piece() {
        use crate::decors::{Decor, Objet};
        let mut p = vide();
        let id = p.ajouter_decor(Decor::new(Objet::Fenetre)).unwrap();
        let mut d = p.decor(id).unwrap().clone();
        (d.x, d.z, d.y) = (2.0, 0.4, 9.0);
        let d = p.aligner_decor(d, true);
        assert_eq!(d.angle, 270.0);
        assert!((d.x + d.taille[2] / 2.0 - 2.5).abs() < 1e-4);
        assert!((d.y + d.taille[1] - 2.7).abs() < 1e-4);
        p.remplacer_decor(d).unwrap();
        p.redimensionner_piece(7.0, 4.0, 2.4).unwrap();
        let d = p.decor(id).unwrap();
        assert!((d.x + d.taille[2] / 2.0 - 3.5).abs() < 1e-4);
        assert!(p.decor_valide(d).is_ok());
    }

    #[test]
    fn on_marche_sur_un_tapis_mais_pas_a_travers_un_fauteuil() {
        use crate::decors::{Decor, Objet};
        let mut p = vide();
        p.ajouter_decor(Decor::new(Objet::Tapis)).unwrap();
        let (x, _) = p.deplacer((-2.0, 0.0), (4.0, 0.0), 0.25);
        assert!(x > 1.9);
        p.ajouter_decor(Decor::new(Objet::Fauteuil)).unwrap();
        let (x, _) = p.deplacer((-2.0, 0.0), (4.0, 0.0), 0.25);
        assert!(x < -0.5);
    }

    #[test]
    fn le_chevauchement_tient_compte_de_la_rotation() {
        let mut p = vide();
        let id = poser(&mut p, 0.0, 0.0, 0.0);
        // À 0,6 m devant : libre de face, mais pas une fois tourné à 90°.
        let mut b = Bibliotheque {
            id: 99,
            z: 0.6,
            ..p.bibliotheque(id).unwrap().clone()
        };
        assert!(p.placement_valide(&b).is_ok());
        b.angle = 90.0;
        assert_eq!(p.placement_valide(&b), Err(Refus::Chevauchement));
        // Cas où seuls les axes du meuble tourné séparent les rectangles.
        b.angle = 45.0;
        (b.x, b.z) = (0.85, 0.55);
        assert!(p.placement_valide(&b).is_ok());
    }

    #[test]
    fn l_aimant_adosse_au_mur_et_tourne_vers_la_piece() {
        let mut p = vide();
        let id = poser(&mut p, 0.0, 0.0, 0.0);
        let b = p.bibliotheque(id).unwrap().clone();
        for (x, z, angle, avant) in [
            (0.3, -1.7, 0.0, (0.0, 1.0)),
            (0.3, 1.7, 180.0, (0.0, -1.0)),
            (-2.3, 0.3, 90.0, (1.0, 0.0)),
            (2.3, 0.3, 270.0, (-1.0, 0.0)),
        ] {
            let c = p.aligner(Bibliotheque { x, z, ..b.clone() });
            assert_eq!(c.angle, angle);
            let [_, a] = c.axes();
            assert!((a.0 - avant.0).abs() < 1e-5 && (a.1 - avant.1).abs() < 1e-5);
            // Le dos touche le mur.
            let (bx, bz) = (
                c.x - a.0 * c.profondeur / 2.0,
                c.z - a.1 * c.profondeur / 2.0,
            );
            let mur = if avant.0 == 0.0 {
                2.0 - bz.abs()
            } else {
                2.5 - bx.abs()
            };
            assert!(mur.abs() < 1e-4);
            assert!(p.placement_valide(&c).is_ok());
        }
    }

    #[test]
    fn l_aimant_colle_deux_meubles_voisins() {
        let mut p = vide();
        let id = poser(&mut p, 0.0, -1.825, 0.0);
        let b = Bibliotheque {
            id: 99,
            x: 1.27,
            z: -1.7,
            ..p.bibliotheque(id).unwrap().clone()
        };
        let c = p.aligner(b);
        assert!((c.x - 1.2).abs() < 1e-4, "{}", c.x);
        assert!(p.placement_valide(&c).is_ok());
    }

    #[test]
    fn retrecir_la_piece_sous_un_meuble_est_refuse_sans_rien_changer() {
        let mut p = vide();
        poser(&mut p, -1.9, -1.825, 0.0);
        poser(&mut p, 1.9, -1.825, 0.0);
        poser(&mut p, 0.0, 0.0, 0.0);
        let avant = p.clone();
        assert!(p.redimensionner_piece(2.2, 4.0, 2.7).is_err());
        assert_eq!(p.redimensionner_piece(5.0, 4.0, 2.0), Err(Refus::TropHaut));
        assert_eq!(p, avant);
    }

    #[test]
    fn les_meubles_adosses_suivent_leur_mur() {
        let mut p = vide();
        poser(&mut p, -1.9, -1.825, 0.0);
        poser(&mut p, 0.0, 1.825, 180.0);
        p.redimensionner_piece(7.0, 6.0, 2.7).unwrap();
        let b = &p.bibliotheques;
        assert!((b[0].x + 2.9).abs() < 1e-4 && (b[0].z + 2.825).abs() < 1e-4);
        assert!(b[1].x.abs() < 1e-4 && (b[1].z - 2.825).abs() < 1e-4);
        p.redimensionner_piece(5.0, 4.0, 2.7).unwrap();
        assert!((p.bibliotheques[0].x + 1.9).abs() < 1e-4);
    }

    #[test]
    fn les_dimensions_de_la_piece_sont_bornees() {
        let mut p = vide();
        p.redimensionner_piece(100.0, 0.0, 9.0).unwrap();
        assert_eq!(
            (p.piece.largeur, p.piece.profondeur, p.piece.hauteur),
            (20.0, 2.0, 6.0)
        );
    }

    #[test]
    fn approfondir_un_meuble_adosse_garde_son_dos_au_mur() {
        let mut p = vide();
        let id = poser(&mut p, 0.0, -1.825, 0.0);
        let b = Bibliotheque {
            profondeur: 0.55,
            hauteur: 0.6,
            ..p.bibliotheque(id).unwrap().clone()
        };
        p.ajuster(b).unwrap();
        let b = p.bibliotheque(id).unwrap();
        assert!((b.z - b.profondeur / 2.0 + 2.0).abs() < 1e-4);
        assert_eq!(
            b.etageres, 3,
            "pas plus d'étagères que la hauteur n'en permet"
        );
    }

    #[test]
    fn ajouter_jusqu_a_saturation_reste_valide() {
        let mut p = Projet::default();
        while p.ajouter(Style::Classique).is_some() {
            assert!(p.bibliotheques.len() < 200);
        }
        assert!(p.bibliotheques.len() > 8);
        for b in &p.bibliotheques {
            assert_eq!(p.placement_valide(b), Ok(()));
        }
        let mut ids: Vec<_> = p.bibliotheques.iter().map(|b| b.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), p.bibliotheques.len());
    }

    #[test]
    fn ajouter_sous_un_plafond_bas_raccourcit_le_meuble() {
        let mut p = vide();
        p.redimensionner_piece(5.0, 4.0, 2.0).unwrap();
        let id = p.ajouter(Style::Classique).unwrap();
        assert_eq!(p.bibliotheque(id).unwrap().hauteur, 2.0);
    }

    #[test]
    fn dupliquer_place_la_copie_a_cote() {
        let mut p = Projet::default();
        let id = p.dupliquer(p.bibliotheques[0].id).unwrap();
        let (a, b) = (&p.bibliotheques[0], p.bibliotheque(id).unwrap());
        assert!(((a.x - b.x).abs() - a.largeur).abs() < 1e-4 && a.z == b.z);
        assert_eq!(p.placement_valide(b), Ok(()));
    }

    #[test]
    fn la_visite_commence_sur_un_point_libre() {
        let mut p = vide();
        poser(&mut p, 0.0, 0.0, 0.0);
        let (x, z) = p.depart_visite(0.25).unwrap();
        assert!(p.libre(&p.obstacles(), x, z, 0.25));
    }

    #[test]
    fn le_visiteur_ne_traverse_rien_et_glisse() {
        let mut p = vide();
        poser(&mut p, 0.0, 0.0, 0.0);
        // Un grand pas droit dans le meuble s'arrête devant.
        let (_, z) = p.deplacer((0.0, 1.5), (0.0, -3.0), 0.25);
        assert!((0.42..0.5).contains(&z), "{z}");
        // En biais, on glisse le long du mur sans sortir.
        let (x, z) = p.deplacer((0.0, 1.5), (4.0, 1.0), 0.25);
        assert!(x > 2.1 && x <= 2.25 && z <= 1.75);
    }
}
