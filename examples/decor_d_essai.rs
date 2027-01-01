//! Ajoute tout le catalogue de décors à un dossier de données, pour les essais :
//! `cargo run --example decor_d_essai -- <dossier>`.

use std::path::Path;

use bibliotheque_3d::{
    decors::{Decor, Objet},
    modele::Projet,
    stockage::Stockage,
};

fn main() {
    let dossier = std::env::args()
        .nth(1)
        .expect("usage : decor_d_essai <dossier>");
    let stockage = Stockage::ouvrir(Path::new(&dossier)).expect("ouverture");
    let mut p = stockage
        .charger()
        .expect("lecture")
        .unwrap_or_else(Projet::default);
    if p.piece.largeur < 7.0 {
        p.redimensionner_piece(7.0, 6.0, 2.8).expect("dimensions");
    }
    for objet in Objet::CATALOGUE {
        p.ajouter_decor(Decor::new(objet)).expect("place libre");
    }
    stockage.enregistrer(&p).expect("enregistrement");
}
