//! Souris et clavier dans la pièce en construction.

use bevy::{input::keyboard::Key, prelude::*, window::PrimaryWindow};
use bevy_egui::input::EguiWantsInput;
use bibliotheque_3d::modele::Bibliotheque;

use super::{
    camera::{CameraPiece, Vue, rayon},
    etat::{Destination, Etat, Glissement, Onglet},
    livres::traverser,
};

/// Distance à laquelle un rayon touche un meuble.
pub fn toucher(b: &Bibliotheque, r: &Ray3d) -> Option<f32> {
    let bout = r.origin + *r.direction;
    let (ox, oz) = b.vers_local(r.origin.x, r.origin.z);
    let (bx, bz) = b.vers_local(bout.x, bout.z);
    let (l, p) = (b.largeur / 2.0, b.profondeur / 2.0);
    traverser(
        Vec3::new(ox, r.origin.y, oz),
        Vec3::new(bx - ox, r.direction.y, bz - oz),
        [-l, 0.0, -p],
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
        let touche = etat
            .projet
            .bibliotheques
            .iter()
            .filter_map(|b| toucher(b, &r).map(|d| (d, b)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        etat.selection = touche.map(|(_, b)| b.id);
        etat.glissement = touche.map(|(d, b)| {
            let point = r.get_point(d);
            Glissement {
                depart: b.clone(),
                candidat: b.clone(),
                valide: true,
                hauteur: point.y,
                decalage: Vec2::new(b.x - point.x, b.z - point.z),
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
        let plan = Vec3::Y * g.hauteur;
        if g.commence
            && let Some(point) = r.plane_intersection_point(plan, InfinitePlane3d::new(Vec3::Y))
            && point.xz().length() < 60.0
        {
            let mut b = Bibliotheque {
                x: point.x + g.decalage.x,
                z: point.z + g.decalage.y,
                ..g.depart.clone()
            };
            if etat.aimant {
                b = etat.projet.aligner(b);
            }
            g.valide = etat.projet.placement_valide(&b).is_ok();
            g.candidat = b;
        }
    } else if let Some(g) = etat.glissement.take()
        && g.commence
        && let Err(refus) = etat.projet.remplacer(g.candidat)
    {
        etat.dire(refus.message());
    }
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
    let (b, valide) = match (&etat.glissement, etat.selection) {
        (Some(g), _) if g.commence => (&g.candidat, g.valide),
        (_, Some(id)) => match etat.projet.bibliotheque(id) {
            Some(b) => (b, true),
            None => return,
        },
        _ => return,
    };
    let couleur = if valide {
        Color::srgb(0.95, 0.72, 0.25)
    } else {
        Color::srgb(1.0, 0.15, 0.1)
    };
    traits.cube(
        Transform::from_xyz(b.x, b.hauteur / 2.0, b.z)
            .with_rotation(Quat::from_rotation_y(b.angle.to_radians()))
            .with_scale(Vec3::new(b.largeur, b.hauteur, b.profondeur) + 0.015),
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
        assert!((toucher(&b, &r(1.0, 5.0)).unwrap() - 4.4).abs() < 1e-4);
        assert!(toucher(&b, &r(1.5, 5.0)).is_none());
        assert!(
            toucher(&b, &r(1.0, -5.0)).is_none(),
            "le meuble est derrière"
        );
    }
}
