use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

use bevy::prelude::*;
use bibliotheque_3d::{
    decors::Decor,
    historique::Historique,
    isbn,
    livres::{Critere, Livre},
    modele::{Bibliotheque, Couleur, Projet, Surface},
    notices::Notice,
    sauvegarde::Restauration,
    stockage::Stockage,
};

use super::{
    recherches::{Reception, Recherches},
    taches::{Import, Taches},
    webcam::Webcam,
};

#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Construire,
    Visiter,
}

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Onglet {
    #[default]
    Piece,
    Meubles,
    Decor,
    Livres,
    Donnees,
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

/// Ce que l'on peut choisir et déplacer dans la pièce.
#[derive(Clone)]
pub enum Element {
    Meuble(Bibliotheque),
    Decor(Decor),
}

impl Element {
    pub fn id(&self) -> u32 {
        match self {
            Self::Meuble(b) => b.id,
            Self::Decor(d) => d.id,
        }
    }

    /// Bas du volume, et boîte dont la hauteur est le sommet.
    pub fn volume(&self) -> (f32, Bibliotheque) {
        match self {
            Self::Meuble(b) => (0.0, b.clone()),
            Self::Decor(d) => (d.y, d.boite()),
        }
    }
}

/// Objet en cours de déplacement : il ne rejoint le projet qu'une fois posé.
pub struct Glissement {
    pub depart: Element,
    pub candidat: Element,
    pub valide: bool,
    /// Plan horizontal suivi par la souris, et écart au centre de l'objet.
    pub hauteur: f32,
    pub decalage: Vec2,
    /// Le long d'un mur : écart au bas de l'objet, de côté et en hauteur.
    pub decalage_mur: Option<Vec2>,
    pub curseur: Vec2,
    pub commence: bool,
}

/// Livre en cours de déplacement vers une étagère.
pub struct EnMain {
    pub id: u32,
    pub curseur: Vec2,
    pub commence: bool,
    /// Posé au prochain clic, au lieu d'être tiré à la souris.
    pub au_clic: bool,
    /// Meuble, étagère et abscisse visés.
    pub cible: Option<(u32, u32, f32)>,
}

#[derive(Clone, Copy)]
pub enum Destination {
    Surface(Cible),
    Couverture(u32),
    Decor(u32),
}

/// Nom du fichier copié et couleur dominante.
pub type ImageChoisie = (Destination, Result<(String, Option<Couleur>), String>);

pub struct Message {
    pub texte: String,
    pub fin: Instant,
    pub alerte: bool,
}

#[derive(Resource)]
pub struct Etat {
    pub projet: Projet,
    /// Dernier état noté dans l'historique et enregistré.
    reference: Projet,
    enregistre: Projet,
    historique: Historique<Projet>,
    pub stockage: Mutex<Stockage>,
    pub erreur_enregistrement: Option<String>,
    pub selection: Option<u32>,
    pub glissement: Option<Glissement>,
    pub aimant: bool,
    /// Affichage allégé, pour un ordinateur modeste.
    pub legere: bool,
    pub message: Option<Message>,
    pub onglet: Onglet,
    pub livre: Option<u32>,
    pub en_main: Option<EnMain>,
    pub critere: Critere,
    /// Un texte de la fiche est en cours de frappe.
    pub saisie: bool,
    /// ISBN déjà présent, en attente d'une décision.
    pub doublon: Option<String>,
    pub recherches: Recherches,
    pub webcam: Option<Webcam>,
    pub taches: Taches,
    /// Fichiers importés, en attente d'un livre.
    pub imports: VecDeque<Import>,
    /// Sauvegarde vérifiée, en attente de confirmation.
    pub restauration: Option<Restauration>,
    /// Un état d'avant restauration est conservé.
    pub precedent: bool,
    pub envoi_image: mpsc::Sender<ImageChoisie>,
    pub images: Mutex<mpsc::Receiver<ImageChoisie>>,
}

impl Etat {
    pub fn new(stockage: Stockage, projet: Projet) -> Self {
        let (envoi_image, images) = mpsc::channel();
        Self {
            precedent: stockage.precedent().is_some(),
            legere: stockage.qualite_legere(),
            recherches: Recherches::new(stockage.dossier_couvertures()),
            reference: projet.clone(),
            enregistre: projet.clone(),
            projet,
            historique: default(),
            stockage: Mutex::new(stockage),
            erreur_enregistrement: None,
            selection: None,
            glissement: None,
            aimant: true,
            message: None,
            onglet: default(),
            livre: None,
            en_main: None,
            critere: default(),
            saisie: false,
            doublon: None,
            webcam: None,
            taches: default(),
            imports: default(),
            restauration: None,
            envoi_image,
            images: Mutex::new(images),
        }
    }

    pub fn dire(&mut self, message: impl Into<String>) {
        self.annoncer(message.into(), true);
    }

    /// Pour un message long, ou affiché pendant une autre action.
    pub fn dire_longtemps(&mut self, message: impl Into<String>) {
        self.dire(message);
        if let Some(m) = &mut self.message {
            m.fin += Duration::from_secs(10);
        }
    }

    pub fn informer(&mut self, message: impl Into<String>) {
        self.annoncer(message.into(), false);
    }

    fn annoncer(&mut self, texte: String, alerte: bool) {
        let fin = Instant::now() + Duration::from_secs(4);
        self.message = Some(Message { texte, fin, alerte });
    }

    /// Enregistre sans créer d'étape à annuler, pendant une frappe.
    pub fn enregistrer_brouillon(&mut self) {
        if self.projet != self.enregistre {
            self.enregistrer();
        }
    }

    fn enregistrer(&mut self) {
        let resultat = match self.stockage.get_mut() {
            Ok(s) => s.enregistrer(&self.projet).map_err(|e| e.to_string()),
            Err(_) => Err("stockage indisponible".into()),
        };
        self.erreur_enregistrement = resultat.err();
        self.enregistre = self.projet.clone();
    }

    /// Note l'action terminée dans l'historique, puis enregistre.
    pub fn valider(&mut self) {
        if self.projet == self.reference {
            return;
        }
        let exces = self.projet.renvoyer_les_exces();
        if exces > 0 {
            self.informer(match exces {
                1 => "Un livre est revenu dans « À ranger ».".into(),
                n => format!("{n} livres sont revenus dans « À ranger »."),
            });
        }
        if self.historique.noter(&self.reference, &self.projet) {
            self.reference = self.projet.clone();
            self.enregistrer();
        }
    }

    fn revenir(&mut self, etat: Option<Projet>) {
        if let Some(etat) = etat {
            self.reference = etat.clone();
            self.projet = etat;
            self.selection = self.selection.filter(|id| self.projet.element_existe(*id));
            self.livre = self.livre.filter(|id| self.projet.livre(*id).is_some());
            self.en_main = None;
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

    /// Ajoute un livre d'après son code. Un doublon attend une confirmation.
    pub fn ajouter_isbn(&mut self, saisie: &str) {
        let isbn = match isbn::normaliser(saisie) {
            Ok(isbn) => isbn,
            Err(e) => return self.dire(e.message()),
        };
        if self
            .projet
            .livres
            .iter()
            .any(|l| l.isbn.as_ref() == Some(&isbn))
        {
            self.doublon = Some(isbn);
            return;
        }
        self.doublon = None;
        self.recherches.demander(&isbn);
        let id = self.projet.ajouter_livre(Livre::new(Some(isbn.clone())));
        self.livre = Some(id);
        self.informer(format!("Livre ajouté : {isbn}"));
    }

    pub fn ajouter_second_exemplaire(&mut self) {
        let Some(isbn) = self.doublon.take() else {
            return;
        };
        let modele = self
            .projet
            .livres
            .iter()
            .find(|l| l.isbn.as_ref() == Some(&isbn));
        if let Some(copie) = modele.map(|l| (**l).clone()) {
            self.livre = Some(self.projet.ajouter_livre(copie));
        }
    }

    /// Une fenêtre attend une réponse : la pièce ne réagit plus.
    pub fn dialogue(&self) -> bool {
        self.restauration.is_some() || !self.imports.is_empty()
    }

    /// Rattache un fichier au livre choisi, ou à un nouveau livre. Les
    /// informations du fichier ne remplissent que les champs vides.
    pub fn rattacher(&mut self, import: Import) {
        let id = match import.livre.filter(|id| self.projet.livre(*id).is_some()) {
            Some(id) => id,
            None => {
                let isbn = import.infos.isbn.clone();
                if let Some(isbn) = &isbn {
                    self.recherches.demander(isbn);
                }
                self.projet.ajouter_livre(Livre::new(isbn))
            }
        };
        let Some(l) = self.projet.livre_mut(id) else {
            return;
        };
        let i = import.infos;
        Notice {
            titre: i.titre,
            auteur: i.auteur,
            editeur: i.editeur,
            annee: i.annee,
            pages: i.pages,
            ..Default::default()
        }
        .remplir(l);
        if let (None, Some((nom, couleur))) = (&l.couverture, import.couverture) {
            l.couverture = Some(nom);
            l.couleur = couleur.unwrap_or(l.couleur);
        }
        if !l.fichiers.contains(&import.fichier) {
            l.fichiers.push(import.fichier);
        }
        let titre = l.titre_affiche();
        self.livre = Some(id);
        self.informer(format!("{} rattaché à « {titre} ».", import.format.nom()));
    }

    /// Remplace tout le projet ; l'état courant est gardé à part.
    pub fn remplacer_projet(&mut self, projet: Projet) {
        self.valider();
        let garde = self
            .stockage
            .get_mut()
            .is_ok_and(|s| s.garder_precedent(&self.projet).is_ok());
        if !garde {
            self.dire("L'état actuel n'a pas pu être mis de côté : rien n'a été remplacé.");
            return;
        }
        self.precedent = true;
        self.projet = projet;
        (self.selection, self.livre, self.en_main, self.glissement) = (None, None, None, None);
        self.doublon = None;
        self.valider();
        self.informer("Bibliothèque restaurée.");
    }

    /// Intègre une fiche reçue, y compris dans les états annulables : annuler
    /// une autre action ne doit pas la faire disparaître.
    pub fn recevoir(&mut self, r: &Reception) {
        // Les états partagent leurs fiches : on garde ce partage.
        let mut faits: HashMap<*const Livre, (Arc<Livre>, Arc<Livre>)> = HashMap::new();
        let mut appliquer = |p: &mut Projet| {
            for l in &mut p.livres {
                if l.isbn.as_ref() != Some(&r.isbn) {
                    continue;
                }
                let (_, neuf) = faits.entry(Arc::as_ptr(l)).or_insert_with(|| {
                    let mut n = (**l).clone();
                    if let Some(notice) = &r.notice {
                        notice.remplir(&mut n);
                    }
                    if let (None, Some((nom, couleur))) = (&n.couverture, &r.couverture) {
                        n.couverture = Some(nom.clone());
                        n.couleur = couleur.unwrap_or(n.couleur);
                    }
                    // L'original reste vivant : son adresse ne peut pas
                    // être réutilisée pendant le parcours.
                    (l.clone(), Arc::new(n))
                });
                *l = neuf.clone();
            }
        };
        appliquer(&mut self.projet);
        appliquer(&mut self.reference);
        self.historique.partout(appliquer);
        self.enregistrer();
    }

    pub fn tourner_selection(&mut self, degres: f32) {
        if let Some(mut d) = self.selection.and_then(|id| self.projet.decor(id)).cloned() {
            if d.objet.accroche() {
                return;
            }
            d.angle = (d.angle + degres).rem_euclid(360.0);
            if let Err(refus) = self.projet.ajuster_decor(d) {
                self.dire(refus.message());
            }
            return;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annuler_ne_perd_pas_une_fiche_recue_entre_temps() {
        let d = tempfile::tempdir().unwrap();
        let mut e = Etat::new(Stockage::ouvrir(d.path()).unwrap(), Projet::default());
        // Ajoutés sans recherche, pour ne pas dépendre du réseau.
        for isbn in ["9782070360024", "9782070612758"] {
            e.projet.ajouter_livre(Livre::new(Some(isbn.into())));
            e.valider();
        }
        e.recevoir(&Reception {
            isbn: "9782070360024".into(),
            notice: Some(Notice {
                titre: "L'Étranger".into(),
                ..Default::default()
            }),
            couverture: None,
            incomplete: false,
        });
        e.annuler();
        assert_eq!(e.projet.livres.len(), 1);
        assert_eq!(e.projet.livres[0].titre, "L'Étranger");
        e.retablir();
        assert_eq!(e.projet.livres[0].titre, "L'Étranger");
        let lu = e.stockage.get_mut().unwrap().charger().unwrap().unwrap();
        assert_eq!(lu, e.projet);
    }

    #[test]
    fn un_doublon_attend_une_confirmation() {
        let d = tempfile::tempdir().unwrap();
        let mut e = Etat::new(Stockage::ouvrir(d.path()).unwrap(), Projet::default());
        e.projet.ajouter_livre(Livre {
            titre: "L'Étranger".into(),
            ..Livre::new(Some("9782070360024".into()))
        });
        e.ajouter_isbn("2-07-036002-4");
        assert_eq!((e.projet.livres.len(), e.doublon.is_some()), (1, true));
        e.ajouter_second_exemplaire();
        assert_eq!(e.projet.livres.len(), 2);
        assert_eq!(e.projet.livres[1].titre, "L'Étranger");
        assert_ne!(e.projet.livres[0].id, e.projet.livres[1].id);
    }

    #[test]
    fn restaurer_s_annule_et_survit_a_la_fermeture() {
        let d = tempfile::tempdir().unwrap();
        let mut e = Etat::new(Stockage::ouvrir(d.path()).unwrap(), Projet::default());
        e.projet.ajouter_livre(Livre::new(None));
        let avant = e.projet.clone();
        e.remplacer_projet(Projet::default());
        assert!(e.projet.livres.is_empty());
        e.annuler();
        assert_eq!(e.projet, avant);
        e.retablir();
        drop(e);
        let s = Stockage::ouvrir(d.path()).unwrap();
        assert_eq!(s.precedent(), Some(avant));
        let p = s.charger().unwrap().unwrap();
        assert!(p.livres.is_empty() && Etat::new(s, p).precedent);
    }
}
