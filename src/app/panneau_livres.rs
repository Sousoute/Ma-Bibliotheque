//! Onglet Livres, fiche d'un livre, et livre présenté en visite.

use std::{collections::HashMap, sync::Arc, time::Duration};

use bevy_egui::egui::{self, Color32, RichText};
use bibliotheque_3d::{
    livres::{Critere, Livre, Statut, correspond},
    tranches::encre,
};

use super::{
    camera::Vue,
    etat::{Destination, EnMain, Etat},
    livres::aller_au_livre,
    panneaux::{ACCENT, ALERTE, choisir_image, couleur, titre},
    taches,
    visite::Visite,
    webcam::Webcam,
};

#[derive(Default)]
pub struct PanneauLivres {
    isbn: String,
    recherche: String,
    seulement_a_ranger: bool,
    apercu: Option<egui::TextureHandle>,
    couvertures: HashMap<String, Option<egui::TextureHandle>>,
}

impl PanneauLivres {
    fn couverture(
        &mut self,
        ctx: &egui::Context,
        etat: &mut Etat,
        nom: &str,
    ) -> Option<egui::TextureHandle> {
        if self.couvertures.len() > 40 {
            self.couvertures.clear();
        }
        self.couvertures
            .entry(nom.into())
            .or_insert_with(|| {
                let dossier = etat.stockage.get_mut().ok()?.dossier_couvertures();
                let image = image::open(dossier.join(nom)).ok()?.to_rgb8();
                let taille = [image.width() as usize, image.height() as usize];
                Some(ctx.load_texture(
                    nom,
                    egui::ColorImage::from_rgb(taille, &image),
                    egui::TextureOptions::LINEAR,
                ))
            })
            .clone()
    }
}

pub fn liste(ui: &mut egui::Ui, etat: &mut Etat, vue: &mut Vue, panneau: &mut PanneauLivres) {
    titre(ui, "Ajouter un livre");
    ui.horizontal(|ui| {
        let champ = ui.add(
            egui::TextEdit::singleline(&mut panneau.isbn)
                .hint_text("ISBN ou douchette")
                .desired_width(170.0),
        );
        let entree = champ.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.button("Ajouter").clicked() || entree) && !panneau.isbn.trim().is_empty() {
            etat.ajouter_isbn(&panneau.isbn);
            panneau.isbn.clear();
            // Prêt pour le livre suivant : la douchette enchaîne.
            champ.request_focus();
        }
    });
    ui.horizontal(|ui| {
        let allumee = etat.webcam.is_some();
        if ui
            .button(if allumee {
                "Éteindre la webcam"
            } else {
                "Scanner à la webcam"
            })
            .clicked()
        {
            etat.webcam = (!allumee).then(Webcam::allumer);
            panneau.apercu = None;
        }
        if ui.button("Sans code-barres").clicked() {
            etat.livre = Some(etat.projet.ajouter_livre(Livre::new(None)));
        }
    });
    ui.horizontal(|ui| {
        if ui.button("Importer des PDF ou EPUB…").clicked() {
            taches::choisir_fichiers(etat, None);
        }
        if etat.taches.importe() {
            ui.spinner();
        }
    });
    if let Some(webcam) = &etat.webcam {
        if let Some(g) = webcam.image() {
            let taille = [g.largeur as usize, g.hauteur as usize];
            let image = egui::ColorImage::from_gray(taille, &g.octets);
            match &mut panneau.apercu {
                Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                None => {
                    panneau.apercu = Some(ui.ctx().load_texture(
                        "webcam",
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
        }
        match &panneau.apercu {
            Some(t) => {
                ui.add(
                    egui::Image::new(t)
                        .max_width(300.0)
                        // En miroir : viser devient naturel.
                        .uv(egui::Rect::from_min_max(
                            egui::pos2(1.0, 0.0),
                            egui::pos2(0.0, 1.0),
                        )),
                );
                ui.weak("Présentez le code-barres à 15 ou 20 cm, bien éclairé.");
            }
            None => {
                ui.weak("Ouverture de la webcam…");
            }
        }
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }
    if etat.doublon.is_some() {
        ui.colored_label(ALERTE, "Vous avez déjà ce livre.");
        ui.horizontal(|ui| {
            if ui.button("Ajouter un second exemplaire").clicked() {
                etat.ajouter_second_exemplaire();
            }
            if ui.button("Ignorer").clicked() {
                etat.doublon = None;
            }
        });
    }
    match etat.recherches.nombre() {
        0 => {
            let manquants: Vec<String> = etat
                .projet
                .livres
                .iter()
                .filter(|l| l.titre.trim().is_empty())
                .filter_map(|l| l.isbn.clone())
                .collect();
            if !manquants.is_empty()
                && ui
                    .button(format!(
                        "Chercher les fiches manquantes ({})",
                        manquants.len()
                    ))
                    .clicked()
            {
                manquants.iter().for_each(|i| etat.recherches.demander(i));
            }
        }
        n => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(if n == 1 {
                    "Recherche d'une fiche…".into()
                } else {
                    format!("Recherche de {n} fiches…")
                });
            });
        }
    }

    titre(ui, "Ranger");
    let attente = etat.projet.a_ranger().len();
    ui.horizontal(|ui| {
        ui.label("Classer par");
        egui::ComboBox::from_id_salt("critere")
            .selected_text(etat.critere.nom())
            .show_ui(ui, |ui| {
                for c in Critere::TOUS {
                    ui.selectable_value(&mut etat.critere, c, c.nom());
                }
            });
    });
    ui.horizontal(|ui| {
        let reste = if ui
            .add_enabled(attente > 0, egui::Button::new("Ranger les nouveaux"))
            .on_hover_text("Les ajoute sans déplacer les livres déjà en place")
            .clicked()
        {
            Some(etat.projet.ranger_nouveaux(etat.critere))
        } else if ui
            .add_enabled(
                !etat.projet.livres.is_empty(),
                egui::Button::new("Tout reclasser"),
            )
            .on_hover_text("Reprend tout le rangement ; « Annuler » le rétablit")
            .clicked()
        {
            Some(etat.projet.tout_ranger(etat.critere))
        } else {
            None
        };
        match reste {
            Some(1) => etat.dire("Un livre n'a pas trouvé de place : ajoutez une bibliothèque."),
            Some(n) if n > 1 => etat.dire(format!(
                "{n} livres n'ont pas trouvé de place : ajoutez une bibliothèque."
            )),
            _ => {}
        }
    });

    ui.add_space(6.0);
    ui.separator();
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut panneau.recherche)
                .hint_text("Chercher un livre")
                .desired_width(160.0),
        );
        ui.checkbox(
            &mut panneau.seulement_a_ranger,
            format!("À ranger ({attente})"),
        );
    });
    let mut livres: Vec<Arc<Livre>> = if panneau.seulement_a_ranger {
        etat.projet.a_ranger().into_iter().cloned().collect()
    } else {
        etat.projet.livres.clone()
    };
    livres.retain(|l| correspond(l, &panneau.recherche));
    livres.sort_by_cached_key(|l| etat.critere.cle(l));
    if livres.is_empty() {
        ui.add_space(8.0);
        ui.label(if etat.projet.livres.is_empty() {
            "Scannez un premier livre : il apparaîtra ici."
        } else {
            "Aucun livre ne correspond."
        });
        return;
    }
    let hauteur = 40.0;
    egui::ScrollArea::vertical().auto_shrink(false).show_rows(
        ui,
        hauteur,
        livres.len(),
        |ui, rangs| {
            for l in &livres[rangs] {
                let (zone, reponse) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), hauteur),
                    egui::Sense::click(),
                );
                let choisi = etat.livre == Some(l.id);
                let fond = if choisi {
                    ui.visuals().selection.bg_fill
                } else if reponse.hovered() {
                    Color32::from_gray(52)
                } else {
                    Color32::TRANSPARENT
                };
                let p = ui.painter_at(zone);
                p.rect_filled(zone, 4.0, fond);
                let [r, v, b] = l.couleur;
                p.rect_filled(
                    egui::Rect::from_min_size(
                        zone.min + egui::vec2(4.0, 5.0),
                        egui::vec2(5.0, hauteur - 10.0),
                    ),
                    1.0,
                    Color32::from_rgb(r, v, b),
                );
                let ecrire = |y: f32, texte: String, taille: f32, couleur: Color32| {
                    let mut travail = egui::text::LayoutJob::simple_singleline(
                        texte,
                        egui::FontId::proportional(taille),
                        couleur,
                    );
                    travail.wrap = egui::text::TextWrapping::truncate_at_width(zone.width() - 24.0);
                    let g = p.layout_job(travail);
                    p.galley(zone.min + egui::vec2(16.0, y), g, couleur);
                };
                ecrire(3.0, l.titre_affiche(), 15.0, Color32::from_gray(235));
                let sous = match l.auteur.trim() {
                    "" => "Auteur à compléter",
                    a => a,
                };
                ecrire(21.0, sous.into(), 12.5, Color32::from_gray(165));
                if reponse.clicked() {
                    etat.livre = Some(l.id);
                    aller_au_livre(&etat.projet, l.id, vue);
                }
            }
        },
    );
}

pub fn fiche(ui: &mut egui::Ui, etat: &mut Etat, id: u32, panneau: &mut PanneauLivres) {
    let Some(avant) = etat.projet.livre(id).cloned() else {
        etat.livre = None;
        return;
    };
    let mut l = (*avant).clone();
    let mut saisie = false;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Fiche du livre").strong().color(ACCENT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Fermer").clicked() {
                etat.livre = None;
            }
        });
    });
    ui.horizontal(|ui| {
        let image = l
            .couverture
            .as_ref()
            .and_then(|nom| panneau.couverture(ui.ctx(), etat, nom));
        if let Some(t) = image {
            ui.add(egui::Image::new(&t).max_size(egui::vec2(95.0, 135.0)));
        }
        ui.vertical(|ui| {
            if ui.button("Couverture…").clicked() {
                choisir_image(etat, Destination::Couverture(id));
            }
            if l.couverture.is_some() && ui.button("Retirer l'image").clicked() {
                l.couverture = None;
            }
            couleur(ui, &mut l.couleur);
        });
    });

    let mut ligne = |ui: &mut egui::Ui, nom: &str, texte: &mut String, aide: &str| {
        ui.label(RichText::new(nom).small());
        saisie |= ui
            .add(
                egui::TextEdit::singleline(texte)
                    .hint_text(aide)
                    .desired_width(f32::INFINITY),
            )
            .has_focus();
    };
    ligne(ui, "Titre", &mut l.titre, "");
    ligne(ui, "Auteur", &mut l.auteur, "Prénom Nom");
    ligne(ui, "Éditeur", &mut l.editeur, "");
    ligne(ui, "Année", &mut l.annee, "");
    ligne(ui, "Genre", &mut l.genre, "Roman, théâtre, poésie…");
    ligne(ui, "Thèmes", &mut l.themes, "");
    ui.horizontal(|ui| {
        ui.label("Niveau");
        for n in ["6e", "5e", "4e", "3e"] {
            let choisi = l.niveau == n;
            if ui.selectable_label(choisi, n).clicked() {
                l.niveau = if choisi { String::new() } else { n.into() };
            }
        }
    });
    ui.horizontal(|ui| {
        for s in Statut::TOUS {
            ui.selectable_value(&mut l.statut, s, s.nom());
        }
    });
    ui.horizontal(|ui| {
        let (mut pages, mut mm) = (l.pages.unwrap_or(0), l.hauteur.unwrap_or(0));
        let p = ui.add(
            egui::DragValue::new(&mut pages)
                .range(0..=5000)
                .custom_formatter(|v, _| match v {
                    0.0 => "Pages ?".into(),
                    v => format!("{v} pages"),
                })
                .custom_parser(|t| t.trim().trim_end_matches("pages").trim().parse().ok()),
        );
        let mut cm = mm as f32 / 10.0;
        let h = ui
            .add(
                egui::DragValue::new(&mut cm)
                    .range(0.0..=42.0)
                    .speed(0.1)
                    .custom_formatter(|v, _| match v {
                        0.0 => "Hauteur ?".into(),
                        v => format!("{v:.1} cm de haut").replace('.', ","),
                    })
                    .custom_parser(|t| {
                        let t = t.trim().trim_end_matches("cm de haut").trim();
                        t.replace(',', ".").parse().ok()
                    }),
            )
            .on_hover_text("Glissez pour régler, ou cliquez pour taper. À 0, l'application choisit un format courant.");
        saisie |= p.has_focus() || h.has_focus();
        if p.changed() {
            l.pages = (pages > 0).then_some(pages);
        }
        if h.changed() {
            mm = (cm * 10.0).round() as u32;
            l.hauteur = (mm > 0).then_some(mm);
        }
    });
    titre(ui, "Mon mot, lu en visite");
    saisie |= ui
        .add(
            egui::TextEdit::multiline(&mut l.mot)
                .desired_rows(4)
                .desired_width(f32::INFINITY),
        )
        .has_focus();
    titre(ui, "PDF et EPUB");
    let mut detache = None;
    for (i, f) in l.fichiers.iter().enumerate() {
        ui.horizontal(|ui| {
            let format = f.format().map_or("le fichier", |f| f.nom());
            if ui
                .button(format!("Ouvrir ({format})"))
                .on_hover_text(f.nom())
                .clicked()
            {
                taches::ouvrir(etat, f);
            }
            if ui.button("Détacher").clicked() {
                detache = Some(i);
            }
        });
    }
    if let Some(i) = detache {
        l.fichiers.remove(i);
    }
    if ui.button("Ajouter un fichier…").clicked() {
        taches::choisir_fichiers(etat, Some(id));
    }
    etat.saisie = saisie;
    if l != *avant
        && let Some(place) = etat.projet.livre_mut(id)
    {
        *place = l;
    }

    ui.add_space(6.0);
    if let Some(isbn) = &avant.isbn {
        ui.weak(format!("ISBN {isbn}"));
        let cherche = etat.recherches.cherche(isbn);
        if ui
            .add_enabled(!cherche, egui::Button::new("Compléter en ligne"))
            .on_hover_text("Ne remplit que les champs vides. Seul l'ISBN est envoyé.")
            .clicked()
        {
            etat.recherches.demander(isbn);
        }
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let en_main = etat.en_main.as_ref().is_some_and(|m| m.au_clic);
        if ui
            .add(egui::Button::new("Poser sur une étagère").selected(en_main))
            .clicked()
        {
            etat.en_main = (!en_main).then(|| EnMain {
                id,
                curseur: Default::default(),
                commence: true,
                au_clic: true,
                cible: None,
            });
        }
        if etat.projet.place_de(id).is_some() && ui.button("Retirer de l'étagère").clicked() {
            etat.projet.retirer(id);
        }
        if ui
            .button("Supprimer le livre")
            .on_hover_text("« Annuler » le fait revenir")
            .clicked()
        {
            etat.projet.supprimer_livre(id);
            etat.livre = None;
        }
    });
    if etat.en_main.as_ref().is_some_and(|m| m.au_clic) {
        ui.colored_label(ACCENT, "Cliquez sur l'étagère voulue. Échap pour renoncer.");
    }
}

/// Le livre pris en main, lisible depuis le fond d'une classe.
pub fn en_visite(
    ctx: &egui::Context,
    etat: &mut Etat,
    visite: &Visite,
    panneau: &mut PanneauLivres,
) {
    let ecran = ctx.viewport_rect();
    let fond = ctx.layer_painter(egui::LayerId::background());
    let Some(l) = visite.ouvert.and_then(|id| etat.projet.livre(id)).cloned() else {
        fond.circle_filled(ecran.center(), 3.5, Color32::from_white_alpha(190));
        if let Some(l) = visite.vise.and_then(|id| etat.projet.livre(id)) {
            let taille = ecran.height() * 0.03;
            let galley = fond.layout(
                l.titre_affiche(),
                egui::FontId::proportional(taille),
                Color32::WHITE,
                ecran.width() * 0.6,
            );
            let coin = ecran.center() + egui::vec2(-galley.size().x / 2.0, ecran.height() * 0.06);
            let cadre = egui::Rect::from_min_size(coin, galley.size()).expand(taille * 0.4);
            fond.rect_filled(cadre, 6.0, Color32::from_black_alpha(190));
            fond.galley(coin, galley, Color32::WHITE);
        }
        return;
    };
    fond.rect_filled(ecran, 0.0, Color32::from_black_alpha(205));
    let h = ecran.height();
    let image = l
        .couverture
        .as_ref()
        .and_then(|nom| panneau.couverture(ctx, etat, nom));
    let place = egui::Rect::from_center_size(
        egui::pos2(ecran.left() + ecran.width() * 0.25, ecran.center().y),
        egui::vec2(ecran.width() * 0.36, h * 0.76),
    );
    match image {
        Some(t) => {
            let s = t.size_vec2();
            let k = (place.width() / s.x).min(place.height() / s.y);
            fond.image(
                t.id(),
                egui::Rect::from_center_size(place.center(), s * k),
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        None => {
            // Couverture simple, aux couleurs de la tranche.
            let l_couv = (place.height() * 0.66).min(place.width());
            let c = egui::Rect::from_center_size(place.center(), egui::vec2(l_couv, l_couv / 0.66));
            let [r, v, b] = l.couleur;
            let [er, ev, eb] = encre(l.couleur);
            let encre = Color32::from_rgb(er, ev, eb);
            fond.rect_filled(c, 4.0, Color32::from_rgb(r, v, b));
            fond.rect_stroke(
                c.shrink(l_couv * 0.05),
                2.0,
                egui::Stroke::new(2.0, encre),
                egui::StrokeKind::Inside,
            );
            let centre = |y: f32, texte: String, taille: f32| {
                let mut t = egui::text::LayoutJob::simple(
                    texte,
                    egui::FontId::proportional(taille),
                    encre,
                    l_couv * 0.8,
                );
                t.halign = egui::Align::Center;
                t.wrap.max_rows = 6;
                fond.galley(egui::pos2(c.center().x, y), fond.layout_job(t), encre);
            };
            centre(c.top() + c.height() * 0.2, l.titre_affiche(), l_couv * 0.1);
            centre(
                c.top() + c.height() * 0.78,
                l.auteur.clone(),
                l_couv * 0.065,
            );
        }
    }

    let gauche = ecran.left() + ecran.width() * 0.48;
    let largeur = ecran.width() * 0.47;
    let bas = ecran.bottom() - h * 0.07;
    let mut y = ecran.top() + h * 0.13;
    let mut ecrire = |texte: String, taille: f32, couleur: Color32, apres: f32| {
        if texte.trim().is_empty() {
            return;
        }
        // Un très long texte rétrécit plutôt que de sortir de l'écran.
        let mut taille = h * taille;
        let galley = loop {
            let g = fond.layout(
                texte.clone(),
                egui::FontId::proportional(taille),
                couleur,
                largeur,
            );
            if y + g.size().y <= bas || taille < h * 0.018 {
                break g;
            }
            taille *= 0.9;
        };
        let suite = y + galley.size().y + h * apres;
        fond.galley(egui::pos2(gauche, y), galley, couleur);
        y = suite;
    };
    ecrire(l.titre_affiche(), 0.068, Color32::WHITE, 0.015);
    ecrire(l.auteur.clone(), 0.044, ACCENT, 0.012);
    let details: Vec<&str> = [l.editeur.as_str(), &l.annee, &l.genre, &l.niveau]
        .into_iter()
        .filter(|t| !t.trim().is_empty())
        .collect();
    ecrire(details.join("  ·  "), 0.028, Color32::from_gray(190), 0.045);
    ecrire(l.mot.clone(), 0.042, Color32::from_rgb(250, 243, 226), 0.0);
}
