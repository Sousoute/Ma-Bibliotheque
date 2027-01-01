//! Onglet « Décor » : catalogue, modèles importés et réglages d'un objet.

use bevy_egui::egui;
use bibliotheque_3d::{
    decors::{Decor, Objet},
    modele::Refus,
};

use super::{
    etat::{Destination, Etat},
    panneaux::{choisir_image, couleur, reglage, titre},
    taches,
};

pub fn ajouter(etat: &mut Etat, d: Decor) {
    match etat.projet.ajouter_decor(d) {
        Some(id) => etat.selection = Some(id),
        None => etat.dire("Il n'y a plus de place libre pour cet objet."),
    }
}

pub fn decor(ui: &mut egui::Ui, etat: &mut Etat) {
    titre(ui, "Ajouter un objet");
    ui.horizontal_wrapped(|ui| {
        for objet in Objet::CATALOGUE {
            if ui.button(objet.nom()).clicked() {
                ajouter(etat, Decor::new(objet));
            }
        }
    });
    let occupe = etat.taches.modele_en_cours;
    let bouton = egui::Button::new("Importer un modèle 3D…");
    if ui
        .add_enabled(!occupe, bouton)
        .on_hover_text("Fichiers GLB ou glTF, jusqu'à 50 Mo")
        .clicked()
    {
        taches::importer_modele(etat);
    }
    ui.add_space(4.0);
    ui.separator();

    let Some(d) = etat.selection.and_then(|id| etat.projet.decor(id)) else {
        ui.add_space(8.0);
        ui.label(
            "Cliquez sur un objet pour le régler, ou faites-le glisser pour le déplacer. \
             Portes, fenêtres, cadres et horloges glissent le long des murs.",
        );
        return;
    };
    let mut n = d.clone();
    let plafond = etat.projet.piece.hauteur;
    titre(ui, n.objet.nom());
    if n.objet.se_deforme() {
        reglage(ui, "Largeur", &mut n.taille[0], (0.2, 5.0), 0.05, " m");
        if n.objet != Objet::Tapis {
            let haut = (
                0.2,
                if n.objet == Objet::Table {
                    1.2
                } else {
                    plafond
                },
            );
            reglage(ui, "Hauteur", &mut n.taille[1], haut, 0.05, " m");
        }
        if matches!(n.objet, Objet::Tapis | Objet::Table) {
            reglage(ui, "Profondeur", &mut n.taille[2], (0.2, 5.0), 0.05, " m");
        }
    } else {
        // Une seule mesure : l'objet garde ses proportions.
        let grand = |t: [f32; 3]| t.into_iter().fold(0.0, f32::max);
        let habituelle = grand(Decor::new(n.objet).taille);
        let bornes = if n.objet == Objet::Modele {
            (0.05, 5.0)
        } else {
            (habituelle * 0.4, habituelle * 2.0)
        };
        let mut taille = grand(n.taille);
        if reglage(ui, "Taille", &mut taille, bornes, 0.01, " m") {
            let k = taille / grand(n.taille);
            n.taille = n.taille.map(|t| (t * k).max(0.01));
        }
    }
    if !n.objet.accroche() {
        reglage(ui, "Angle", &mut n.angle, (0.0, 345.0), 15.0, "°");
    } else if n.objet != Objet::Porte {
        let haut = (0.0, (plafond - n.taille[1]).max(0.0));
        reglage(ui, "Hauteur du bas", &mut n.y, haut, 0.05, " m");
    }
    if n.objet != Objet::Modele {
        ui.add_space(4.0);
        couleur(ui, &mut n.couleur);
    }
    let id = n.id;
    if n.objet.accepte_image() {
        titre(ui, "Image");
        ui.horizontal(|ui| {
            if ui.button("Choisir une image…").clicked() {
                choisir_image(etat, Destination::Decor(id));
            }
            if n.image.is_some() && ui.button("Retirer").clicked() {
                n.image = None;
            }
        });
    }
    if etat.projet.decor(id) != Some(&n)
        && let Err(refus) = etat.projet.ajuster_decor(n.clone())
    {
        etat.dire(match refus {
            Refus::Chevauchement => "Impossible : l'objet en toucherait un autre.",
            autre => autre.message(),
        });
    }
    ui.add_space(8.0);
    ui.separator();
    ui.horizontal(|ui| {
        if !n.objet.accroche() && ui.button("Tourner").on_hover_text("R").clicked() {
            etat.tourner_selection(90.0);
        }
        if ui.button("Dupliquer").on_hover_text("Ctrl + D").clicked() {
            etat.dupliquer_selection();
        }
        if ui.button("Supprimer").on_hover_text("Suppr").clicked() {
            etat.supprimer_selection();
        }
    });
}
