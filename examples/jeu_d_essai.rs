//! Remplit un dossier de données avec de faux livres, pour les essais :
//! `cargo run --example jeu_d_essai -- <dossier> <nombre>`.

use std::path::Path;

use bibliotheque_3d::{
    livres::{Critere, Livre},
    modele::{Projet, Style},
    stockage::Stockage,
};

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(dossier), Some(Ok(nombre))) = (args.next(), args.next().map(|n| n.parse())) else {
        panic!("usage : jeu_d_essai <dossier> <nombre>");
    };
    let stockage = Stockage::ouvrir(Path::new(&dossier)).expect("ouverture");
    let mut p = Projet::default();
    p.redimensionner_piece(12.0, 10.0, 2.8).expect("dimensions");
    let titres = [
        "Les Misérables",
        "Germinal",
        "Bel-Ami",
        "Antigone",
        "Le Cid",
        "L'Avare",
        "Vendredi ou la Vie sauvage",
        "Cyrano de Bergerac",
        "Le Horla",
        "Candide",
    ];
    let auteurs = [
        "Victor Hugo",
        "Émile Zola",
        "Guy de Maupassant",
        "Jean Anouilh",
        "Pierre Corneille",
        "Molière",
        "Michel Tournier",
        "Edmond Rostand",
        "Voltaire",
    ];
    for i in 0..nombre {
        let i: u32 = i;
        p.ajouter_livre(Livre {
            titre: format!("{} {}", titres[i as usize % titres.len()], i / 10 + 1),
            auteur: auteurs[i as usize % auteurs.len()].into(),
            pages: Some(60 + i * 37 % 700),
            niveau: ["6e", "5e", "4e", "3e"][i as usize % 4].into(),
            mot: "Un livre à lire d'une traite, puis à relire lentement.".into(),
            ..Livre::new(Some(format!("faux-{i}")))
        });
    }
    let mut reste = p.tout_ranger(Critere::Auteur);
    for style in Style::TOUS.into_iter().cycle().take(40) {
        if reste == 0 || p.ajouter(style).is_none() {
            break;
        }
        reste = p.tout_ranger(Critere::Auteur);
    }
    stockage.enregistrer(&p).expect("enregistrement");
    println!(
        "{nombre} livres, {} meubles, {reste} à ranger",
        p.bibliotheques.len()
    );
}
