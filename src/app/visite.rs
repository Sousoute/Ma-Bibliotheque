//! Promenade dans la bibliothèque, en plein écran.

use std::time::Instant;

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, MonitorSelection, PrimaryWindow, WindowMode},
    winit::{UpdateMode, WinitSettings},
};

use super::{
    etat::{Etat, Mode},
    livres::{contour, viser_livre},
};

pub const OEIL: f32 = 1.65;
pub const RAYON: f32 = 0.25;
const MARCHE: f32 = 1.9;
const COURSE: f32 = 3.8;

#[derive(Resource)]
pub struct Visite {
    pub position: (f32, f32),
    pub lacet: f32,
    pub tangage: f32,
    pub debut: Instant,
    /// Livre au centre de l'écran, et livre consulté.
    pub vise: Option<u32>,
    pub ouvert: Option<u32>,
}

impl Default for Visite {
    fn default() -> Self {
        Self {
            position: (0.0, 0.0),
            lacet: 0.0,
            tangage: 0.0,
            debut: Instant::now(),
            vise: None,
            ouvert: None,
        }
    }
}

fn saisir(curseur: &mut CursorOptions, saisi: bool) {
    curseur.visible = !saisi;
    curseur.grab_mode = if saisi {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
}

pub fn entrer(
    etat: Res<Etat>,
    mut visite: ResMut<Visite>,
    mut boucle: ResMut<WinitSettings>,
    fenetre: Single<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
) {
    let (mut fenetre, mut curseur) = fenetre.into_inner();
    *visite = Visite {
        // Le bouton « Visiter » a déjà vérifié qu'il existe un point libre.
        position: etat.projet.depart_visite(RAYON).unwrap_or_default(),
        ..default()
    };
    fenetre.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
    saisir(&mut curseur, true);
    *boucle = WinitSettings {
        focused_mode: UpdateMode::Continuous,
        ..*boucle
    };
}

pub fn sortir(
    mut boucle: ResMut<WinitSettings>,
    fenetre: Single<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
) {
    let (mut fenetre, mut curseur) = fenetre.into_inner();
    fenetre.mode = WindowMode::Windowed;
    saisir(&mut curseur, false);
    *boucle = super::rythme_editeur();
}

pub fn se_promener(
    etat: Res<Etat>,
    mut visite: ResMut<Visite>,
    temps: Res<Time>,
    touches: Res<ButtonInput<KeyCode>>,
    souris: Res<AccumulatedMouseMotion>,
    fenetre: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut mode: ResMut<NextState<Mode>>,
) {
    if touches.just_pressed(KeyCode::Escape) {
        // La première pression repose le livre.
        if visite.ouvert.take().is_some() {
            return;
        }
        mode.set(Mode::Construire);
        return;
    }
    let (fenetre, mut curseur) = fenetre.into_inner();
    // Rend la souris si l'on change de fenêtre, la reprend au retour.
    if fenetre.focused == curseur.visible {
        saisir(&mut curseur, fenetre.focused);
    }
    if !fenetre.focused || visite.ouvert.is_some() {
        return;
    }
    visite.lacet -= souris.delta.x * 0.0022;
    visite.tangage = (visite.tangage - souris.delta.y * 0.0022).clamp(-1.4, 1.4);

    // Touches repérées par leur position : ZQSD en AZERTY, WASD en QWERTY.
    let axe = |plus: [KeyCode; 2], moins: [KeyCode; 2]| {
        touches.any_pressed(plus) as i8 as f32 - touches.any_pressed(moins) as i8 as f32
    };
    let avance = axe(
        [KeyCode::KeyW, KeyCode::ArrowUp],
        [KeyCode::KeyS, KeyCode::ArrowDown],
    );
    let cote = axe(
        [KeyCode::KeyD, KeyCode::ArrowRight],
        [KeyCode::KeyA, KeyCode::ArrowLeft],
    );
    let direction = Vec2::new(cote, -avance).normalize_or_zero();
    if direction != Vec2::ZERO {
        let vitesse = if touches.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
            COURSE
        } else {
            MARCHE
        };
        // Après un blocage, on ne rattrape pas plus d'un dixième de seconde.
        let pas = direction * vitesse * temps.delta_secs().min(0.1);
        let pas = Quat::from_rotation_y(visite.lacet) * Vec3::new(pas.x, 0.0, pas.y);
        visite.position = etat.projet.deplacer(visite.position, (pas.x, pas.z), RAYON);
    }
}

/// Un clic prend le livre visé, un autre le repose.
pub fn viser(
    etat: Res<Etat>,
    mut visite: ResMut<Visite>,
    boutons: Res<ButtonInput<MouseButton>>,
    mut traits: Gizmos,
) {
    let clic = boutons.just_pressed(MouseButton::Left);
    if visite.ouvert.is_some() {
        if clic {
            visite.ouvert = None;
        }
        return;
    }
    let sens = Quat::from_euler(EulerRot::YXZ, visite.lacet, visite.tangage, 0.0) * Dir3::NEG_Z;
    let oeil = Vec3::new(visite.position.0, OEIL, visite.position.1);
    visite.vise = viser_livre(&etat.projet, &Ray3d::new(oeil, sens))
        .filter(|(_, d)| *d < 4.0)
        .map(|(id, _)| id);
    if let Some(id) = visite.vise {
        contour(&etat.projet, id, &mut traits);
        if clic {
            visite.ouvert = Some(id);
        }
    }
}
