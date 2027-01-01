//! Recherche des fiches hors du fil d'affichage, une à la fois pour ménager
//! les services publics interrogés.

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Mutex, mpsc},
    thread,
};

use bibliotheque_3d::{
    modele::Couleur,
    notices::{self, Notice},
    stockage::enregistrer_couverture,
};

pub struct Reception {
    pub isbn: String,
    pub notice: Option<Notice>,
    pub couverture: Option<(String, Option<Couleur>)>,
    pub incomplete: bool,
}

pub struct Recherches {
    demandes: mpsc::Sender<String>,
    receptions: Mutex<mpsc::Receiver<Reception>>,
    en_cours: HashSet<String>,
}

impl Recherches {
    pub fn new(couvertures: PathBuf) -> Self {
        let (demandes, a_faire) = mpsc::channel::<String>();
        let (envoi, receptions) = mpsc::channel();
        thread::spawn(move || {
            for isbn in a_faire {
                let r = notices::chercher(&isbn);
                let couverture = r
                    .couverture
                    .and_then(|o| enregistrer_couverture(&o, &isbn, &couvertures).ok());
                let reception = Reception {
                    isbn,
                    notice: r.notice,
                    couverture,
                    incomplete: r.incomplete,
                };
                if envoi.send(reception).is_err() {
                    return;
                }
            }
        });
        Self {
            demandes,
            receptions: Mutex::new(receptions),
            en_cours: HashSet::new(),
        }
    }

    pub fn demander(&mut self, isbn: &str) {
        if self.en_cours.insert(isbn.into()) {
            let _ = self.demandes.send(isbn.into());
        }
    }

    pub fn nombre(&self) -> usize {
        self.en_cours.len()
    }

    pub fn cherche(&self, isbn: &str) -> bool {
        self.en_cours.contains(isbn)
    }

    pub fn suivante(&mut self) -> Option<Reception> {
        let r = self.receptions.get_mut().ok()?.try_recv().ok()?;
        self.en_cours.remove(&r.isbn);
        Some(r)
    }
}
