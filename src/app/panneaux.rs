//! Panneaux de l'éditeur.

use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy_egui::{
    EguiContexts,
    egui::{self, Color32, RichText},
};
use bibliotheque_3d::{
    modele::{
        Ambiance, Bibliotheque, COTE_MAX, COTE_MIN, Finition, HAUTEUR_MAX, HAUTEUR_MIN, Matiere,
        Mur, Style, Surface,
    },
    stockage::{couleur_image, importer_image},
};

use super::{
    camera::Vue,
    etat::{Cible, Destination, Etat, Mode, Onglet},
    panneau_decor, panneau_donnees,
    panneau_livres::{self, PanneauLivres},
    visite::{RAYON, Visite},
};

pub const ACCENT: Color32 = Color32::from_rgb(214, 158, 66);
pub const ALERTE: Color32 = Color32::from_rgb(235, 110, 90);

#[derive(Resource)]
pub struct Interface {
    cible: Cible,
    vue_selection: Option<u32>,
    prete: bool,
    livres: PanneauLivres,
    recherche_import: String,
}

pub fn installer(mut commandes: Commands) {
    commandes.insert_resource(Interface {
        cible: Cible::Sol,
        vue_selection: None,
        prete: false,
        livres: default(),
        recherche_import: String::new(),
    });
}

fn nom(cible: Cible) -> &'static str {
    match cible {
        Cible::Sol => "Sol",
        Cible::Plafond => "Plafond",
        Cible::Mur(i) => Mur::TOUS[i].nom(),
    }
}

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.slider_width = 130.0;
        for police in s.text_styles.values_mut() {
            police.size *= 1.12;
        }
        s.visuals.selection.bg_fill = Color32::from_rgb(132, 88, 28);
        s.visuals.selection.stroke.color = Color32::WHITE;
        s.visuals.override_text_color = Some(Color32::from_gray(228));
        s.visuals.panel_fill = Color32::from_rgb(32, 34, 39);
    });
}

pub fn titre(ui: &mut egui::Ui, texte: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(texte).strong().color(ACCENT));
}

pub fn reglage(
    ui: &mut egui::Ui,
    nom: &str,
    valeur: &mut f32,
    (min, max): (f32, f32),
    pas: f64,
    unite: &str,
) -> bool {
    ui.add(
        egui::Slider::new(valeur, min..=max)
            .step_by(pas)
            .custom_formatter(move |v, _| {
                let decimales = if pas < 1.0 { 2 } else { 0 };
                format!("{v:.decimales$}").replace('.', ",")
            })
            .custom_parser(|t| t.trim().replace(',', ".").parse().ok())
            .update_while_editing(false)
            .suffix(unite)
            .text(nom),
    )
    .changed()
}

pub fn afficher(
    mut contextes: EguiContexts,
    mut etat: ResMut<Etat>,
    mut interface: ResMut<Interface>,
    mut vue: ResMut<Vue>,
    visite: Res<Visite>,
    mode: Res<State<Mode>>,
    mut mode_suivant: ResMut<NextState<Mode>>,
) -> Result {
    let ctx = contextes.ctx_mut()?.clone();
    if !interface.prete {
        style(&ctx);
        interface.prete = true;
    }
    if *mode.get() == Mode::Visiter {
        panneau_livres::en_visite(&ctx, &mut etat, &visite, &mut interface.livres);
        if visite.ouvert.is_none() && visite.debut.elapsed() < Duration::from_secs(6) {
            bandeau(
                &ctx,
                ctx.viewport_rect(),
                "Z Q S D ou flèches : marcher    Souris : regarder    Clic : prendre un livre    Échap : quitter",
                Color32::WHITE,
            );
        }
        return Ok(());
    }

    // Choisir un meuble dans la pièce ouvre ses réglages.
    if etat.selection != interface.vue_selection {
        interface.vue_selection = etat.selection;
        if let Some(id) = etat.selection {
            etat.onglet = if etat.projet.decor(id).is_some() {
                Onglet::Decor
            } else {
                Onglet::Meubles
            };
        }
    }

    let mut racine = egui::Ui::new(
        ctx.clone(),
        "racine".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    let etat = &mut *etat;
    let barre = egui::Panel::top("barre").show(&mut racine, |ui| {
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(etat.peut_annuler(), egui::Button::new("Annuler"))
                .clicked()
            {
                etat.annuler();
            }
            if ui
                .add_enabled(etat.peut_retablir(), egui::Button::new("Rétablir"))
                .clicked()
            {
                etat.retablir();
            }
            ui.separator();
            ui.selectable_value(&mut vue.dessus, false, "Vue libre");
            ui.selectable_value(&mut vue.dessus, true, "Vue de dessus");
            if ui.button("Recentrer").clicked() {
                vue.recadrer(&etat.projet.piece);
            }
            ui.separator();
            ui.checkbox(&mut etat.aimant, "Alignement")
                .on_hover_text("Colle les meubles aux murs, à leurs voisins et à la grille");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let bouton =
                    egui::Button::new(RichText::new("Visiter").strong().color(Color32::BLACK))
                        .fill(ACCENT);
                if ui.add(bouton).clicked() {
                    if etat.projet.depart_visite(RAYON).is_some() {
                        mode_suivant.set(Mode::Visiter);
                    } else {
                        etat.dire("Impossible d'entrer : les meubles occupent toute la pièce.");
                    }
                }
            });
        });
        ui.add_space(3.0);
    });
    let cote = egui::Panel::left("reglages")
        .resizable(false)
        .exact_size(330.0)
        .show(&mut racine, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.spacing_mut().button_padding.x = 7.0;
                ui.selectable_value(&mut etat.onglet, Onglet::Piece, "Pièce");
                ui.selectable_value(&mut etat.onglet, Onglet::Meubles, "Meubles");
                ui.selectable_value(&mut etat.onglet, Onglet::Decor, "Décor");
                ui.selectable_value(&mut etat.onglet, Onglet::Livres, "Livres");
                ui.selectable_value(&mut etat.onglet, Onglet::Donnees, "Données");
            });
            ui.separator();
            if etat.onglet == Onglet::Livres {
                // La liste défile seule : l'ajout reste toujours visible.
                panneau_livres::liste(ui, etat, &mut vue, &mut interface.livres);
                return;
            }
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| match etat.onglet {
                    Onglet::Piece => piece(ui, etat, &mut interface.cible),
                    Onglet::Decor => panneau_decor::decor(ui, etat),
                    Onglet::Donnees => panneau_donnees::donnees(ui, etat, &mut vue),
                    _ => meubles(ui, etat),
                });
        });
    etat.saisie = false;
    let mut droite = ctx.viewport_rect().right();
    if etat.onglet == Onglet::Livres {
        if let Some(id) = etat.livre {
            let fiche = egui::Panel::right("fiche")
                .resizable(false)
                .exact_size(330.0)
                .show(&mut racine, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink(false)
                        .show(ui, |ui| {
                            panneau_livres::fiche(ui, etat, id, &mut interface.livres)
                        });
                });
            droite = fiche.response.rect.left();
        }
    } else {
        // La webcam ne reste jamais allumée à l'insu de l'utilisateur.
        etat.webcam = None;
        etat.en_main = None;
    }

    let ecran = ctx.viewport_rect();
    let libre = egui::Rect::from_min_max(
        egui::pos2(cote.response.rect.right(), barre.response.rect.bottom()),
        egui::pos2(droite, ecran.bottom()),
    );
    vue.zone = Rect::new(libre.min.x, libre.min.y, libre.max.x, libre.max.y);

    panneau_donnees::dialogues(&ctx, etat, &mut vue, &mut interface.recherche_import);

    if let Some(erreur) = &etat.erreur_enregistrement {
        bandeau(
            &ctx,
            libre,
            &format!("Modifications non enregistrées. {erreur}"),
            ALERTE,
        );
    } else if let Some(m) = &etat.message {
        if Instant::now() < m.fin {
            let couleur = if m.alerte { ALERTE } else { Color32::WHITE };
            bandeau(&ctx, libre, &m.texte, couleur);
            ctx.request_repaint_after(Duration::from_millis(500));
        } else {
            etat.message = None;
        }
    }
    Ok(())
}

fn bandeau(ctx: &egui::Context, zone: egui::Rect, texte: &str, couleur: Color32) {
    egui::Area::new("bandeau".into())
        .order(egui::Order::Foreground)
        .interactable(false)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(zone.center_bottom() - egui::vec2(0.0, 28.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(215))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(18, 12))
                .show(ui, |ui| {
                    ui.set_max_width(zone.width() * 0.8);
                    ui.label(RichText::new(texte).size(17.0).color(couleur));
                });
        });
}

fn piece(ui: &mut egui::Ui, etat: &mut Etat, cible: &mut Cible) {
    titre(ui, "Dimensions");
    let p = &etat.projet.piece;
    let (mut l, mut d, mut h) = (p.largeur, p.profondeur, p.hauteur);
    let cotes = (COTE_MIN, COTE_MAX);
    let mut change = reglage(ui, "Largeur", &mut l, cotes, 0.1, " m");
    change |= reglage(ui, "Profondeur", &mut d, cotes, 0.1, " m");
    change |= reglage(ui, "Hauteur", &mut h, (HAUTEUR_MIN, HAUTEUR_MAX), 0.1, " m");
    if change && etat.projet.redimensionner_piece(l, d, h).is_err() {
        etat.dire("La pièce ne peut pas être plus petite : un meuble n'y tiendrait plus.");
    }

    titre(ui, "Lumière");
    let p = &mut etat.projet.piece;
    ui.horizontal(|ui| {
        for a in Ambiance::TOUTES {
            ui.selectable_value(&mut p.ambiance, a, a.nom());
        }
    });
    let mut force = p.eclairage * 100.0;
    if reglage(ui, "Lampes", &mut force, (0.0, 200.0), 5.0, " %") {
        p.eclairage = force / 100.0;
    }

    titre(ui, "Surface à décorer");
    egui::ComboBox::from_id_salt("surface")
        .width(200.0)
        .selected_text(nom(*cible))
        .show_ui(ui, |ui| {
            for c in Cible::TOUTES {
                ui.selectable_value(cible, c, nom(c));
            }
        });
    let cible = *cible;
    let mut s: Surface = cible.surface(&etat.projet).clone();

    titre(ui, "Matière");
    egui::Grid::new("matieres").num_columns(3).show(ui, |ui| {
        for (i, m) in Matiere::TOUTES.into_iter().enumerate() {
            let choisie = s.image.is_none() && s.matiere == m;
            if ui.selectable_label(choisie, m.nom()).clicked() && !choisie {
                s = Surface {
                    echelle: s.echelle,
                    ..Surface::new(m)
                };
            }
            if i % 3 == 2 {
                ui.end_row();
            }
        }
    });
    ui.add_enabled_ui(s.image.is_none(), |ui| couleur(ui, &mut s.couleur));
    reglage(
        ui,
        "Taille du motif",
        &mut s.echelle,
        (0.25, 4.0),
        0.05,
        " ×",
    );

    titre(ui, "Image personnelle");
    ui.horizontal(|ui| {
        if ui.button("Choisir une image…").clicked() {
            choisir_image(etat, Destination::Surface(cible));
        }
        if s.image.is_some() && ui.button("Retirer").clicked() {
            s.image = None;
        }
    });
    *cible.surface_mut(&mut etat.projet) = s.clone();

    if let Cible::Mur(_) = cible {
        ui.add_space(8.0);
        if ui.button("Appliquer aux quatre murs").clicked() {
            etat.projet.piece.murs = [s.clone(), s.clone(), s.clone(), s];
        }
    }

    let mut legere = etat.legere;
    titre(ui, "Affichage");
    ui.checkbox(&mut legere, "Allégé, si l'image saccade")
        .on_hover_text("Sans ombres ni lissage. Ce choix ne vaut que pour cet ordinateur.");
    if legere != etat.legere {
        etat.legere = legere;
        if let Ok(stockage) = etat.stockage.get_mut()
            && let Err(e) = stockage.regler_qualite(legere)
        {
            etat.dire(e.to_string());
        }
    }
}

pub fn couleur(ui: &mut egui::Ui, c: &mut [u8; 3]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size = egui::vec2(60.0, 26.0);
        ui.color_edit_button_srgb(c);
        ui.label("Couleur");
    });
}

/// La fenêtre de choix et la copie se font à part, sans figer l'application.
pub fn choisir_image(etat: &mut Etat, destination: Destination) {
    let Ok(dossier) = etat.stockage.get_mut().map(|s| match destination {
        Destination::Surface(_) | Destination::Decor(_) => s.dossier_images(),
        Destination::Couverture(_) => s.dossier_couvertures(),
    }) else {
        return;
    };
    let envoi = etat.envoi_image.clone();
    std::thread::spawn(move || {
        let choix = rfd::FileDialog::new()
            .set_title("Choisir une image")
            .add_filter(
                "Images",
                &["png", "jpg", "jpeg", "webp", "PNG", "JPG", "JPEG", "WEBP"],
            )
            .pick_file();
        if let Some(chemin) = choix {
            let resultat = importer_image(&chemin, &dossier)
                .map(|nom| {
                    let couleur = couleur_image(&dossier.join(&nom));
                    (nom, couleur)
                })
                .map_err(|e| e.to_string());
            let _ = envoi.send((destination, resultat));
        }
    });
}

fn meubles(ui: &mut egui::Ui, etat: &mut Etat) {
    titre(ui, "Ajouter une bibliothèque");
    ui.horizontal_wrapped(|ui| {
        for style in Style::TOUS {
            if ui.button(style.nom()).clicked() {
                match etat.projet.ajouter(style) {
                    Some(id) => etat.selection = Some(id),
                    None => etat.dire("Il n'y a plus assez de place pour ce meuble."),
                }
            }
        }
    });
    ui.add_space(4.0);
    ui.separator();

    let Some(b) = etat.selection.and_then(|id| etat.projet.bibliotheque(id)) else {
        ui.add_space(8.0);
        ui.label(
            "Cliquez sur une bibliothèque pour la régler, ou faites-la glisser pour la déplacer.",
        );
        ui.add_space(8.0);
        ui.weak("Clic droit : tourner autour de la pièce\nClic molette : décaler la vue\nMolette : zoomer");
        return;
    };
    let mut n: Bibliotheque = b.clone();

    titre(ui, "Style");
    ui.horizontal_wrapped(|ui| {
        for style in Style::TOUS {
            ui.selectable_value(&mut n.style, style, style.nom());
        }
    });
    titre(ui, "Mesures");
    reglage(
        ui,
        "Largeur",
        &mut n.largeur,
        Bibliotheque::LARGEUR,
        0.05,
        " m",
    );
    let plafond = Bibliotheque::HAUTEUR.1.min(etat.projet.piece.hauteur);
    reglage(
        ui,
        "Hauteur",
        &mut n.hauteur,
        (Bibliotheque::HAUTEUR.0, plafond),
        0.05,
        " m",
    );
    reglage(
        ui,
        "Profondeur",
        &mut n.profondeur,
        Bibliotheque::PROFONDEUR,
        0.01,
        " m",
    );
    let max = n.etageres_max();
    ui.add(egui::Slider::new(&mut n.etageres, 1..=max).text("Étagères"));
    reglage(ui, "Angle", &mut n.angle, (0.0, 345.0), 15.0, "°");

    titre(ui, "Finition");
    ui.horizontal(|ui| {
        for f in Finition::TOUTES {
            ui.selectable_value(&mut n.finition, f, f.nom());
        }
    });
    couleur(ui, &mut n.couleur);

    if etat.projet.bibliotheque(n.id) != Some(&n)
        && let Err(refus) = etat.projet.ajuster(n)
    {
        etat.dire(refus.message());
    }

    ui.add_space(8.0);
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button("Tourner").on_hover_text("R").clicked() {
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
