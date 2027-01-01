//! Imports, sauvegardes et ouvertures, hors du fil d'affichage.

use std::{
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Mutex, mpsc},
    thread,
};

use bevy::prelude::*;
use bibliotheque_3d::{
    decors::{Decor, Objet},
    fichiers::{self, Fichier, Format, Infos},
    modele::{Couleur, Projet},
    modeles3d,
    sauvegarde::{self, Bilan, Restauration},
    stockage::enregistrer_couverture,
};

use super::{etat::Etat, panneau_decor};

/// Un fichier copié, qui attend de savoir à quel livre il appartient.
pub struct Import {
    pub fichier: Fichier,
    pub format: Format,
    pub infos: Infos,
    pub couverture: Option<(String, Option<Couleur>)>,
    /// Livre choisi ; `None` pour en créer un.
    pub livre: Option<u32>,
}

enum Nouvelle {
    /// Fichiers choisis, et livre auquel les rattacher d'office.
    Choisis(Vec<PathBuf>, Option<u32>),
    Importe(Box<Import>, Option<u32>),
    Refuse(String),
    LotFini,
    Sauvegarde(Result<Bilan, String>),
    Restauration(Result<Box<Restauration>, String>),
    Modele(Option<Result<(String, [f32; 3]), String>>),
    Abandon,
    Panne(String),
}

pub struct Taches {
    envoi: mpsc::Sender<Nouvelle>,
    nouvelles: Mutex<mpsc::Receiver<Nouvelle>>,
    lots: usize,
    refus: Vec<String>,
    /// Sauvegarde ou restauration en cours.
    pub occupe: Option<&'static str>,
    pub modele_en_cours: bool,
}

impl Default for Taches {
    fn default() -> Self {
        let (envoi, nouvelles) = mpsc::channel();
        Self {
            envoi,
            nouvelles: Mutex::new(nouvelles),
            lots: 0,
            refus: Vec::new(),
            occupe: None,
            modele_en_cours: false,
        }
    }
}

impl Taches {
    pub fn importe(&self) -> bool {
        self.lots > 0
    }

    fn lancer(&self, f: impl FnOnce(&mpsc::Sender<Nouvelle>) + Send + 'static) {
        let envoi = self.envoi.clone();
        thread::spawn(move || f(&envoi));
    }
}

fn donnees(etat: &mut Etat) -> Option<PathBuf> {
    Some(etat.stockage.get_mut().ok()?.dossier().to_owned())
}

pub fn choisir_fichiers(etat: &mut Etat, livre: Option<u32>) {
    etat.taches.lancer(move |envoi| {
        let choix = rfd::FileDialog::new()
            .set_title("Importer des PDF ou des EPUB")
            .add_filter("PDF et EPUB", &["pdf", "epub", "PDF", "EPUB"])
            .pick_files();
        if let Some(chemins) = choix {
            let _ = envoi.send(Nouvelle::Choisis(chemins, livre));
        }
    });
}

pub fn importer(etat: &mut Etat, chemins: Vec<PathBuf>, livre: Option<u32>) {
    let Some(donnees) = donnees(etat) else { return };
    etat.taches.lots += 1;
    etat.taches.lancer(move |envoi| {
        for chemin in chemins {
            let nom = chemin
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let resultat = fichiers::analyser(&chemin).and_then(|(format, mut infos)| {
                let fichier = fichiers::importer(&chemin, format, &donnees.join("fichiers"))?;
                let empreinte = fichier.chemin.split('/').next().unwrap_or_default();
                let couverture = infos.couverture.take().and_then(|o| {
                    let dossier = donnees.join("couvertures");
                    enregistrer_couverture(&o, &format!("fichier-{empreinte}"), &dossier).ok()
                });
                Ok(Import {
                    fichier,
                    format,
                    infos,
                    couverture,
                    livre: None,
                })
            });
            let _ = envoi.send(match resultat {
                Ok(import) => Nouvelle::Importe(Box::new(import), livre),
                Err(e) => Nouvelle::Refuse(format!("« {nom} » n'a pas été importé : {e}.")),
            });
        }
        let _ = envoi.send(Nouvelle::LotFini);
    });
}

pub fn importer_modele(etat: &mut Etat) {
    let Some(donnees) = donnees(etat) else { return };
    etat.taches.modele_en_cours = true;
    etat.taches.lancer(move |envoi| {
        let choix = rfd::FileDialog::new()
            .set_title("Importer un modèle 3D")
            .add_filter("Modèles glTF", &["glb", "gltf", "GLB", "GLTF"])
            .pick_file();
        let resultat = choix.map(|c| modeles3d::importer(&c, &donnees.join("modeles")));
        let _ = envoi.send(Nouvelle::Modele(resultat));
    });
}

pub fn sauvegarder(etat: &mut Etat) {
    let Some(donnees) = donnees(etat) else { return };
    etat.valider();
    let projet: Projet = etat.projet.clone();
    etat.taches.occupe = Some("Sauvegarde en cours…");
    etat.taches.lancer(move |envoi| {
        let choix = rfd::FileDialog::new()
            .set_title("Sauvegarder la bibliothèque")
            .set_file_name("ma-bibliotheque.zip")
            .add_filter("Sauvegarde", &["zip"])
            .save_file();
        let Some(mut cible) = choix else {
            let _ = envoi.send(Nouvelle::Abandon);
            return;
        };
        if cible.extension().is_none() {
            cible.set_extension("zip");
            // Ce nom-là n'a pas été confirmé dans la fenêtre de choix.
            if cible.exists() {
                let _ = envoi.send(Nouvelle::Sauvegarde(Err(
                    "Un fichier de ce nom existe déjà. Choisissez un autre nom.".into(),
                )));
                return;
            }
        }
        let r = sauvegarde::sauvegarder(&projet, &donnees, &cible);
        let _ = envoi.send(Nouvelle::Sauvegarde(r));
    });
}

pub fn restaurer(etat: &mut Etat) {
    let Some(donnees) = donnees(etat) else { return };
    etat.taches.occupe = Some("Vérification de la sauvegarde…");
    etat.taches.lancer(move |envoi| {
        let choix = rfd::FileDialog::new()
            .set_title("Restaurer une sauvegarde")
            .add_filter("Sauvegarde", &["zip", "ZIP"])
            .pick_file();
        let _ = envoi.send(match choix {
            Some(c) => Nouvelle::Restauration(sauvegarde::lire(&c, &donnees).map(Box::new)),
            None => Nouvelle::Abandon,
        });
    });
}

/// Ouvre un fichier dans le lecteur habituel de l'ordinateur.
pub fn ouvrir(etat: &mut Etat, fichier: &Fichier) {
    let chemin = donnees(etat)
        .and_then(|d| fichiers::chemin_complet(&d.join("fichiers"), fichier))
        .filter(|c| c.is_file());
    let Some(chemin) = chemin else {
        etat.dire(
            "Ce fichier n'est plus dans les données de l'application. Importez-le de nouveau.",
        );
        return;
    };
    let format = fichier.format().map_or("fichiers", Format::nom);
    etat.taches.lancer(move |envoi| {
        let ouvert = Command::new("xdg-open")
            .arg(&chemin)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !ouvert {
            let _ = envoi.send(Nouvelle::Panne(format!(
                "Aucune application n'a pu ouvrir ce fichier. Installez un lecteur de {format}."
            )));
        }
    });
}

fn taille(octets: u64) -> String {
    match octets {
        o if o >= 1 << 30 => format!("{:.1} Go", o as f64 / (1_u64 << 30) as f64),
        o if o >= 1 << 20 => format!("{:.1} Mo", o as f64 / (1 << 20) as f64),
        o => format!("{} ko", o.div_ceil(1024)),
    }
    .replace('.', ",")
}

pub fn pluriel(n: usize, un: &str, plusieurs: &str) -> String {
    if n > 1 {
        format!("{n} {plusieurs}")
    } else {
        format!("{n} {un}")
    }
}

pub fn recevoir(mut etat: ResMut<Etat>) {
    let etat = etat.bypass_change_detection();
    loop {
        let Some(nouvelle) = etat
            .taches
            .nouvelles
            .get_mut()
            .ok()
            .and_then(|n| n.try_recv().ok())
        else {
            return;
        };
        match nouvelle {
            Nouvelle::Choisis(chemins, livre) => importer(etat, chemins, livre),
            Nouvelle::Importe(mut import, livre) => {
                let deja = etat
                    .projet
                    .livres
                    .iter()
                    .find(|l| l.fichiers.contains(&import.fichier));
                if let Some(l) = deja {
                    let message =
                        format!("Ce fichier est déjà rattaché à « {} ».", l.titre_affiche());
                    etat.dire(message);
                } else if etat.imports.iter().any(|i| i.fichier == import.fichier) {
                    etat.dire("Ce fichier a été choisi deux fois : il ne compte qu'une fois.");
                } else if let Some(id) = livre.filter(|id| etat.projet.livre(*id).is_some()) {
                    import.livre = Some(id);
                    etat.rattacher(*import);
                } else {
                    import.livre = fichiers::proposer(&etat.projet, &import.infos);
                    etat.imports.push_back(*import);
                }
            }
            Nouvelle::Panne(message) => etat.dire(message),
            Nouvelle::Refuse(message) => etat.taches.refus.push(message),
            Nouvelle::LotFini => {
                etat.taches.lots = etat.taches.lots.saturating_sub(1);
                let refus = std::mem::take(&mut etat.taches.refus);
                if !refus.is_empty() {
                    let mut texte = refus[..refus.len().min(5)].join("\n");
                    if refus.len() > 5 {
                        texte += &format!("\nEt {} autres refus.", refus.len() - 5);
                    }
                    etat.dire_longtemps(texte);
                }
            }
            Nouvelle::Modele(r) => {
                etat.taches.modele_en_cours = false;
                match r {
                    Some(Ok((chemin, taille))) => {
                        let d = Decor {
                            modele: Some(chemin),
                            taille,
                            ..Decor::new(Objet::Modele)
                        };
                        panneau_decor::ajouter(etat, d);
                    }
                    Some(Err(e)) => {
                        etat.dire_longtemps(format!("Ce modèle n'a pas été importé : {e}."));
                    }
                    None => {}
                }
            }
            Nouvelle::Abandon => etat.taches.occupe = None,
            Nouvelle::Sauvegarde(r) => {
                etat.taches.occupe = None;
                match r {
                    Ok(b) => {
                        let mut texte = format!(
                            "Sauvegarde vérifiée : {}, {}.",
                            pluriel(b.livres, "livre", "livres"),
                            taille(b.taille)
                        );
                        if b.absents > 0 {
                            texte += &format!(
                                " Attention : {} dans les données.",
                                pluriel(b.absents, "fichier manquait", "fichiers manquaient")
                            );
                        }
                        etat.informer(texte);
                    }
                    Err(e) => etat.dire(e),
                }
            }
            Nouvelle::Restauration(r) => {
                etat.taches.occupe = None;
                match r {
                    Ok(r) => etat.restauration = Some(*r),
                    Err(e) => etat.dire(e),
                }
            }
        }
    }
}
