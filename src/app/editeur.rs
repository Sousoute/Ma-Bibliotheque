//! Souris et clavier dans la pièce en construction.

use bevy::{input::keyboard::Key, prelude::*, window::PrimaryWindow};
use bevy_egui::input::EguiWantsInput;
use bibliotheque_3d::{
    decors::Decor,
    modele::{Bibliotheque, Mur, Piece, Projet},
};

use super::{
    camera::{CameraPiece, Vue, rayon},
    decor::de_dos,
    etat::{Destination, Element, Etat, Glissement, Onglet},
    livres::traverser,
};

/// Distance à laquelle un rayon touche un volume.
pub fn toucher((bas, b): &(f32, Bibliotheque), r: &Ray3d) -> Option<f32> {
    let bout = r.origin + *r.direction;
    let (ox, oz) = b.vers_local(r.origin.x, r.origin.z);
    let (bx, bz) = b.vers_local(bout.x, bout.z);
    let (l, p) = (b.largeur / 2.0, b.profondeur / 2.0);
    traverser(
        Vec3::new(ox, r.origin.y, oz),
        Vec3::new(bx - ox, r.direction.y, bz - oz),
        [-l, *bas, -p],
        [l, b.hauteur, p],
    )
}

pub fn souris(
    mut etat: ResMut<Etat>,
    vue: Res<Vue>,
    fenetre: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<CameraPiece>>,
    boutons: Res<ButtonInput<MouseButton>>,
    egui: Res<EguiWantsInput>,
) {
    let etat = &mut *etat;
    if etat.onglet == Onglet::Livres || etat.dialogue() {
        return;
    }
    let visee = rayon(&fenetre, camera.0, camera.1);

    if boutons.just_pressed(MouseButton::Left)
        && let Some((curseur, r)) = visee
        && vue.zone.contains(curseur)
        && !egui.is_popup_open()
    {
        let oeil = camera.1.translation();
        let touche = elements(&etat.projet)
            .filter(|e| match e {
                Element::Decor(d) => vue.dessus || !de_dos(d, oeil),
                Element::Meuble(_) => true,
            })
            .filter_map(|e| toucher(&e.volume(), &r).map(|d| (d, e)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        etat.selection = touche.as_ref().map(|(_, e)| e.id());
        let piece = &etat.projet.piece;
        etat.glissement = touche.map(|(d, e)| {
            let point = r.get_point(d);
            let (bas, b) = e.volume();
            let accroche = matches!(&e, Element::Decor(d) if d.objet.accroche());
            let decalage_mur = sur_un_mur(piece, &r).filter(|_| accroche).map(|(p, _)| {
                let cote = Quat::from_rotation_y(b.angle.to_radians()) * Vec3::X;
                Vec2::new(
                    (Vec3::new(b.x, 0.0, b.z) - p.with_y(0.0)).dot(cote),
                    bas - p.y,
                )
            });
            Glissement {
                depart: e.clone(),
                candidat: e,
                valide: true,
                hauteur: point.y,
                decalage: Vec2::new(b.x - point.x, b.z - point.z),
                decalage_mur,
                curseur,
                commence: false,
            }
        });
    }

    let Some(g) = &mut etat.glissement else {
        return;
    };
    if boutons.pressed(MouseButton::Left) {
        let Some((curseur, r)) = visee else { return };
        g.commence |= curseur.distance(g.curseur) > 4.0;
        if !g.commence {
            return;
        }
        let mut candidat = g.depart.clone();
        if let (Element::Decor(d), Some(ecart), Some((p, angle))) = (
            &mut candidat,
            g.decalage_mur,
            sur_un_mur(&etat.projet.piece, &r),
        ) {
            let cote = Quat::from_rotation_y(angle.to_radians()) * Vec3::X;
            let p = p + cote * ecart.x;
            (d.x, d.y, d.z) = (p.x, p.y + ecart.y, p.z);
        } else {
            let plan = Vec3::Y * g.hauteur;
            let Some(p) = r
                .plane_intersection_point(plan, InfinitePlane3d::new(Vec3::Y))
                .filter(|p| p.xz().length() < 60.0)
            else {
                return;
            };
            let (x, z) = (p.x + g.decalage.x, p.z + g.decalage.y);
            match &mut candidat {
                Element::Meuble(b) => (b.x, b.z) = (x, z),
                Element::Decor(d) => (d.x, d.z) = (x, z),
            }
        }
        (g.candidat, g.valide) = match candidat {
            Element::Meuble(mut b) => {
                if etat.aimant {
                    b = etat.projet.aligner(b);
                }
                let valide = etat.projet.placement_valide(&b).is_ok();
                (Element::Meuble(b), valide)
            }
            Element::Decor(d) => {
                let d = etat.projet.aligner_decor(d, etat.aimant);
                let valide = etat.projet.decor_valide(&d).is_ok();
                (Element::Decor(d), valide)
            }
        };
    } else if let Some(g) = etat.glissement.take()
        && g.commence
    {
        let pose = match g.candidat {
            Element::Meuble(b) => etat.projet.remplacer(b),
            Element::Decor(d) => etat.projet.remplacer_decor(d),
        };
        if let Err(refus) = pose {
            etat.dire(refus.message());
        }
    }
}

fn elements(p: &Projet) -> impl Iterator<Item = Element> {
    let meubles = p.bibliotheques.iter().cloned().map(Element::Meuble);
    meubles.chain(p.decors.iter().cloned().map(Element::Decor))
}

/// Point visé sur un mur vu de l'intérieur, et angle de ce mur.
fn sur_un_mur(p: &Piece, r: &Ray3d) -> Option<(Vec3, f32)> {
    let demi = Vec3::new(p.largeur / 2.0, 0.0, p.profondeur / 2.0);
    Mur::TOUS.into_iter().find_map(|mur| {
        let avant = Quat::from_rotation_y(mur.angle().to_radians()) * Vec3::Z;
        if r.direction.dot(avant) > -1e-3 {
            return None;
        }
        let q = r.plane_intersection_point(-avant * demi, InfinitePlane3d::new(avant))?;
        let dedans = q.x.abs() < demi.x + 1e-3
            && q.z.abs() < demi.z + 1e-3
            && (0.0..p.hauteur).contains(&q.y);
        dedans.then_some((q, mur.angle()))
    })
}

/// Raccourcis selon la lettre tapée, et non la position de la touche :
/// « Z » est au même endroit pour l'utilisateur en AZERTY comme en QWERTY.
pub fn raccourcis(
    mut etat: ResMut<Etat>,
    touches: Res<ButtonInput<Key>>,
    physiques: Res<ButtonInput<KeyCode>>,
    boutons: Res<ButtonInput<MouseButton>>,
    egui: Res<EguiWantsInput>,
) {
    if etat.dialogue() || egui.wants_any_keyboard_input() || boutons.get_pressed().len() > 0 {
        return;
    }
    let lettre = |l: &str| {
        touches
            .get_just_pressed()
            .any(|t| matches!(t, Key::Character(c) if c.to_lowercase() == l))
    };
    // « Enfoncée ou à l'instant » : un raccourci bref peut tenir en une image.
    let tenue = |t: [KeyCode; 2]| physiques.any_pressed(t) || physiques.any_just_pressed(t);
    let ctrl = tenue([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let maj = tenue([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if ctrl {
        if lettre("y") || (maj && lettre("z")) {
            etat.retablir();
        } else if lettre("z") {
            etat.annuler();
        } else if lettre("d") && etat.onglet != Onglet::Livres {
            etat.dupliquer_selection();
        }
    } else if etat.onglet == Onglet::Livres {
        if touches.just_pressed(Key::Escape) {
            if etat.en_main.take().is_none() {
                etat.livre = None;
            }
        } else if touches.any_just_pressed([Key::Delete, Key::Backspace])
            && let Some(id) = etat.livre
        {
            etat.projet.retirer(id);
        }
    } else if lettre("r") {
        etat.tourner_selection(if maj { -90.0 } else { 90.0 });
    } else if touches.any_just_pressed([Key::Delete, Key::Backspace]) {
        etat.supprimer_selection();
    } else if touches.just_pressed(Key::Escape) {
        etat.selection = None;
    }
}

/// Une action est terminée quand la souris est relâchée : un glissement de
/// curseur ne compte ainsi que pour une seule annulation.
/// De même, la frappe d'un texte ne compte que pour une.
pub fn valider(
    mut etat: ResMut<Etat>,
    boutons: Res<ButtonInput<MouseButton>>,
    temps: Res<Time>,
    mut depuis: Local<f32>,
) {
    let etat = etat.bypass_change_detection();
    if etat.saisie {
        *depuis += temps.delta_secs();
        if *depuis > 2.0 {
            *depuis = 0.0;
            etat.enregistrer_brouillon();
        }
    } else if !boutons.pressed(MouseButton::Left) {
        etat.valider();
    }
}

/// Une frappe ou un geste en cours est enregistré avant la fermeture.
pub fn avant_de_quitter(mut etat: ResMut<Etat>, mut fin: MessageReader<AppExit>) {
    if fin.read().next().is_some() {
        etat.valider();
        etat.enregistrer_brouillon();
    }
}

pub fn images_choisies(mut etat: ResMut<Etat>) {
    let Some((destination, resultat)) = etat
        .bypass_change_detection()
        .images
        .get_mut()
        .ok()
        .and_then(|r| r.try_recv().ok())
    else {
        return;
    };
    match resultat {
        Ok((nom, couleur)) => match destination {
            Destination::Surface(cible) => {
                cible.surface_mut(&mut etat.projet).image = Some(nom);
            }
            Destination::Decor(id) => {
                if let Some(d) = etat.projet.decor(id).cloned() {
                    let _ = etat.projet.ajuster_decor(Decor {
                        image: Some(nom),
                        ..d
                    });
                }
            }
            Destination::Couverture(id) => {
                if let Some(l) = etat.projet.livre_mut(id) {
                    l.couverture = Some(nom);
                    l.couleur = couleur.unwrap_or(l.couleur);
                }
            }
        },
        Err(message) => etat.dire(message),
    }
}

/// Contour du meuble sélectionné, rouge s'il ne peut pas être posé ici.
pub fn contours(etat: Res<Etat>, mut traits: Gizmos) {
    if etat.onglet == Onglet::Livres {
        return;
    }
    let (element, valide) = match (&etat.glissement, etat.selection) {
        (Some(g), _) if g.commence => (g.candidat.clone(), g.valide),
        (_, Some(id)) => match elements(&etat.projet).find(|e| e.id() == id) {
            Some(e) => (e, true),
            None => return,
        },
        _ => return,
    };
    let (bas, b) = element.volume();
    let couleur = if valide {
        Color::srgb(0.95, 0.72, 0.25)
    } else {
        Color::srgb(1.0, 0.15, 0.1)
    };
    traits.cube(
        Transform::from_xyz(b.x, (bas + b.hauteur) / 2.0, b.z)
            .with_rotation(Quat::from_rotation_y(b.angle.to_radians()))
            .with_scale(Vec3::new(b.largeur, b.hauteur - bas, b.profondeur) + 0.015),
        couleur,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibliotheque_3d::modele::Style;

    #[test]
    fn le_rayon_touche_le_meuble_tourne() {
        let b = Bibliotheque {
            x: 1.0,
            angle: 90.0,
            ..Bibliotheque::new(Style::Classique)
        };
        let r = |x, z| Ray3d::new(Vec3::new(x, 1.0, z), Dir3::NEG_Z);
        // Tourné à 90°, le meuble s'étend de 1,2 m en z et de 0,35 m en x.
        assert!((toucher(&(0.0, b.clone()), &r(1.0, 5.0)).unwrap() - 4.4).abs() < 1e-4);
        assert!(toucher(&(0.0, b.clone()), &r(1.5, 5.0)).is_none());
        assert!(
            toucher(&(0.0, b.clone()), &r(1.0, -5.0)).is_none(),
            "le meuble est derrière"
        );
    }
}
