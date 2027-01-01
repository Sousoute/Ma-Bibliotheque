//! Onglet Données, et fenêtres de confirmation d'import et de restauration.

use bevy_egui::egui::{self, RichText};
use bibliotheque_3d::livres::correspond;

use super::{
    camera::Vue,
    etat::Etat,
    panneaux::{ACCENT, titre},
    taches::{self, pluriel},
};

pub fn donnees(ui: &mut egui::Ui, etat: &mut Etat, vue: &mut Vue) {
    titre(ui, "Mettre à l'abri");
    ui.label("Une sauvegarde réunit la pièce, les livres, les couvertures, les PDF et les EPUB dans un seul fichier. Gardez-la sur une clé USB ou un autre ordinateur.");
    let libre = etat.taches.occupe.is_none();
    ui.add_space(4.0);
    if ui
        .add_enabled(libre, egui::Button::new("Sauvegarder…"))
        .clicked()
    {
        taches::sauvegarder(etat);
    }
    titre(ui, "Reprendre une sauvegarde");
    ui.label("Elle est vérifiée avant de remplacer quoi que ce soit.");
    ui.add_space(4.0);
    if ui
        .add_enabled(libre, egui::Button::new("Restaurer…"))
        .clicked()
    {
        taches::restaurer(etat);
    }
    if etat.precedent
        && ui
            .button("Revenir à l'état d'avant la dernière restauration")
            .clicked()
        && let Some(p) = etat.stockage.get_mut().ok().and_then(|s| s.precedent())
    {
        etat.remplacer_projet(p);
        vue.recadrer(&etat.projet.piece);
    }
    if let Some(texte) = etat.taches.occupe {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(texte);
        });
    }
    titre(ui, "Emplacement");
    if let Ok(s) = etat.stockage.get_mut() {
        ui.weak(s.dossier().display().to_string());
    }
    ui.weak("Tout est enregistré sur cet ordinateur, au fur et à mesure.");
}

pub fn dialogues(ctx: &egui::Context, etat: &mut Etat, vue: &mut Vue, recherche: &mut String) {
    if etat.restauration.is_some() {
        restauration(ctx, etat, vue);
    } else if !etat.imports.is_empty() {
        import(ctx, etat, recherche);
    }
}

fn restauration(ctx: &egui::Context, etat: &mut Etat, vue: &mut Vue) {
    let Some(r) = &etat.restauration else { return };
    let (livres, meubles, absents) = (
        r.projet.livres.len(),
        r.projet.bibliotheques.len(),
        r.absents,
    );
    let actuels = etat.projet.livres.len();
    let mut choix = None;
    egui::Modal::new("restauration".into()).show(ctx, |ui| {
        ui.set_width(430.0);
        ui.heading("Restaurer cette sauvegarde ?");
        ui.add_space(6.0);
        ui.label(format!(
            "Elle contient {} et {}.",
            pluriel(livres, "livre", "livres"),
            pluriel(meubles, "bibliothèque", "bibliothèques")
        ));
        if absents > 0 {
            ui.label(format!(
                "{} déjà quand elle a été faite.",
                pluriel(absents, "fichier manquait", "fichiers manquaient")
            ));
        }
        ui.label(format!(
            "Elle remplacera la pièce actuelle, qui contient {}. \
             Vous pourrez revenir en arrière depuis l'onglet Données.",
            pluriel(actuels, "livre", "livres")
        ));
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui
                .button(RichText::new("Restaurer").color(ACCENT))
                .clicked()
            {
                choix = Some(true);
            }
            if ui.button("Annuler").clicked() {
                choix = Some(false);
            }
        });
    });
    if let Some(oui) = choix
        && let Some(r) = etat.restauration.take()
        && oui
    {
        etat.remplacer_projet(r.projet);
        vue.recadrer(&etat.projet.piece);
    }
}

fn import(ctx: &egui::Context, etat: &mut Etat, recherche: &mut String) {
    let nombre = etat.imports.len();
    let Some(mut i) = etat.imports.pop_front() else {
        return;
    };
    let (mut valide, mut ignore, mut tous) = (false, false, false);
    egui::Modal::new("import".into()).show(ctx, |ui| {
        ui.set_width(460.0);
        ui.heading(format!("{} : {}", i.format.nom(), i.fichier.nom()));
        if nombre > 1 {
            ui.weak(format!("Encore {nombre} fichiers à traiter"));
        }
        titre(ui, "À quel livre appartient-il ?");
        if ui.radio(i.livre.is_none(), "À un nouveau livre").clicked() {
            i.livre = None;
        }
        if i.livre.is_none() {
            ui.indent("nouveau", |ui| {
                egui::Grid::new("infos").num_columns(2).show(ui, |ui| {
                    for (nom, texte) in [
                        ("Titre", &mut i.infos.titre),
                        ("Auteur", &mut i.infos.auteur),
                    ] {
                        ui.label(nom);
                        ui.add(egui::TextEdit::singleline(texte).desired_width(330.0));
                        ui.end_row();
                    }
                });
                if let Some(isbn) = &i.infos.isbn {
                    ui.weak(format!("ISBN {isbn}, trouvé dans le fichier"));
                }
            });
        }
        if !etat.projet.livres.is_empty() {
            let choisi = i.livre.and_then(|id| etat.projet.livre(id));
            let texte = match choisi {
                Some(l) if l.auteur.is_empty() => format!("À « {} »", l.titre_affiche()),
                Some(l) => format!("À « {} », {}", l.titre_affiche(), l.auteur),
                None => "À un livre de la bibliothèque :".into(),
            };
            ui.add(egui::RadioButton::new(choisi.is_some(), texte));
            ui.indent("existant", |ui| {
                ui.add(
                    egui::TextEdit::singleline(recherche)
                        .hint_text("Chercher un autre livre")
                        .desired_width(330.0),
                );
                if !recherche.trim().is_empty() {
                    let trouves = etat
                        .projet
                        .livres
                        .iter()
                        .filter(|l| correspond(l, recherche))
                        .take(6);
                    for l in trouves {
                        let texte = format!("{}  ·  {}", l.titre_affiche(), l.auteur);
                        if ui.selectable_label(i.livre == Some(l.id), texte).clicked() {
                            i.livre = Some(l.id);
                        }
                    }
                }
            });
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            valide = ui.button(RichText::new("Valider").color(ACCENT)).clicked();
            if nombre > 1 {
                tous = ui
                    .button("Tout accepter")
                    .on_hover_text("Suit la proposition de l'application pour chaque fichier")
                    .clicked();
            }
            ignore = ui.button("Ignorer ce fichier").clicked();
        });
    });
    if valide || tous {
        recherche.clear();
        etat.rattacher(i);
        while tous && let Some(mut suivant) = etat.imports.pop_front() {
            // Les livres créés à l'instant comptent aussi : le PDF et l'EPUB
            // d'un même titre vont ensemble.
            suivant.livre = suivant
                .livre
                .or_else(|| bibliotheque_3d::fichiers::proposer(&etat.projet, &suivant.infos));
            etat.rattacher(suivant);
        }
    } else if ignore {
        recherche.clear();
    } else {
        etat.imports.push_front(i);
    }
    if (valide || ignore)
        && let Some(suivant) = etat.imports.front()
        && suivant.livre.is_none()
    {
        let propose = bibliotheque_3d::fichiers::proposer(&etat.projet, &suivant.infos);
        if let Some(suivant) = etat.imports.front_mut() {
            suivant.livre = propose;
        }
    }
}
