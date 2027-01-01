use std::{
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
};

use bevy::prelude::*;
use bibliotheque_3d::{
    historique::Historique,
    modele::{Bibliotheque, Projet, Surface},
    stockage::Stockage,
};

#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Construire,
    Visiter,
}

/// Une des six surfaces de la pièce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cible {
    Sol,
    Plafond,
    Mur(usize),
}

impl Cible {
    pub const TOUTES: [Cible; 6] = [
        Self::Sol,
        Self::Plafond,
        Self::Mur(0),
        Self::Mur(1),
        Self::Mur(2),
        Self::Mur(3),
    ];

    pub fn surface(self, projet: &Projet) -> &Surface {
        match self {
            Self::Sol => &projet.piece.sol,
            Self::Plafond => &projet.piece.plafond,
            Self::Mur(i) => &projet.piece.murs[i],
        }
    }

    pub fn surface_mut(self, projet: &mut Projet) -> &mut Surface {
        match self {
            Self::Sol => &mut projet.piece.sol,
            Self::Plafond => &mut projet.piece.plafond,
            Self::Mur(i) => &mut projet.piece.murs[i],
        }
    }
}

/// Meuble en cours de déplacement : il ne rejoint le projet qu'une fois posé.
pub struct Glissement {
    pub depart: Bibliotheque,
    pub candidat: Bibliotheque,
    pub valide: bool,
    /// Plan horizontal suivi par la souris, et écart au centre du meuble.
    pub hauteur: f32,
    pub decalage: Vec2,
    pub curseur: Vec2,
    pub commence: bool,
}

pub type ImageChoisie = (Cible, Result<String, String>);

#[derive(Resource)]
pub struct Etat {
    pub projet: Projet,
    /// Dernier état noté dans l'historique et enregistré.
    reference: Projet,
    historique: Historique<Projet>,
    pub stockage: Mutex<Stockage>,
    pub erreur_enregistrement: Option<String>,
    pub selection: Option<u32>,
    pub glissement: Option<Glissement>,
    pub aimant: bool,
    pub message: Option<(String, Instant)>,
    pub envoi_image: mpsc::Sender<ImageChoisie>,
    pub images: Mutex<mpsc::Receiver<ImageChoisie>>,
}

impl Etat {
    pub fn new(stockage: Stockage, projet: Projet) -> Self {
        let (envoi_image, images) = mpsc::channel();
        Self {
            reference: projet.clone(),
            projet,
            historique: default(),
            stockage: Mutex::new(stockage),
            erreur_enregistrement: None,
            selection: None,
            glissement: None,
            aimant: true,
            message: None,
            envoi_image,
            images: Mutex::new(images),
        }
    }

    pub fn dire(&mut self, message: impl Into<String>) {
        self.message = Some((message.into(), Instant::now() + Duration::from_secs(4)));
    }

    fn enregistrer(&mut self) {
        let resultat = match self.stockage.get_mut() {
            Ok(s) => s.enregistrer(&self.projet).map_err(|e| e.to_string()),
            Err(_) => Err("stockage indisponible".into()),
        };
        self.erreur_enregistrement = resultat.err();
    }

    /// Note l'action terminée dans l'historique, puis enregistre.
    pub fn valider(&mut self) {
        if self.historique.noter(&self.reference, &self.projet) {
            self.reference = self.projet.clone();
            self.enregistrer();
        }
    }

    fn revenir(&mut self, etat: Option<Projet>) {
        if let Some(etat) = etat {
            self.reference = etat.clone();
            self.projet = etat;
            self.selection = self
                .selection
                .filter(|id| self.projet.bibliotheque(*id).is_some());
            self.enregistrer();
        }
    }

    pub fn annuler(&mut self) {
        self.valider();
        let etat = self.historique.annuler(&self.projet);
        self.revenir(etat);
    }

    pub fn retablir(&mut self) {
        self.valider();
        let etat = self.historique.retablir(&self.projet);
        self.revenir(etat);
    }

    pub fn peut_annuler(&self) -> bool {
        self.historique.peut_annuler()
    }

    pub fn peut_retablir(&self) -> bool {
        self.historique.peut_retablir()
    }

    pub fn tourner_selection(&mut self, degres: f32) {
        let Some(mut b) = self
            .selection
            .and_then(|id| self.projet.bibliotheque(id))
            .cloned()
        else {
            return;
        };
        b.angle = (b.angle + degres).rem_euclid(360.0);
        if let Err(refus) = self.projet.ajuster(b) {
            self.dire(refus.message());
        }
    }

    pub fn dupliquer_selection(&mut self) {
        let Some(id) = self.selection else { return };
        match self.projet.dupliquer(id) {
            Some(copie) => self.selection = Some(copie),
            None => self.dire("Il n'y a plus assez de place pour une copie."),
        }
    }

    pub fn supprimer_selection(&mut self) {
        if let Some(id) = self.selection.take() {
            self.projet.supprimer(id);
        }
    }
}
