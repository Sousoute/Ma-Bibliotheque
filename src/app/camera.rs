use bevy::{
    camera::{CameraOutputMode, ClearColorConfig, ScalingMode, Viewport, visibility::RenderLayers},
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
    render::{render_resource::BlendState, view::DebandDither},
    window::PrimaryWindow,
};
use bevy_egui::{PrimaryEguiContext, input::EguiWantsInput};
use bibliotheque_3d::modele::Piece;

use super::{
    etat::{Etat, Mode},
    visite::{OEIL, Visite},
};

/// Caméra qui montre la pièce (l'autre ne dessine que l'interface).
#[derive(Component)]
pub struct CameraPiece;

#[derive(Resource)]
pub struct Vue {
    pub dessus: bool,
    cible: Vec3,
    lacet: f32,
    tangage: f32,
    distance: f32,
    /// Mètres visibles de haut en bas, vu de dessus.
    etendue: f32,
    /// Zone laissée libre par les panneaux, en points logiques.
    pub zone: Rect,
}

impl Vue {
    pub fn cadrer(p: &Piece) -> Self {
        let taille = Vec3::new(p.largeur, p.hauteur, p.profondeur).length();
        Self {
            dessus: false,
            cible: Vec3::new(0.0, p.hauteur * 0.42, 0.0),
            lacet: 0.45,
            tangage: 0.42,
            distance: taille * 1.15 + 0.8,
            etendue: (p.profondeur * 1.2).max(p.largeur * 0.95) + 0.3,
            zone: Rect::default(),
        }
    }

    /// Se place face à un point, du côté donné par `lacet`.
    pub fn regarder(&mut self, point: Vec3, lacet: f32) {
        self.dessus = false;
        self.cible = point;
        self.lacet = lacet;
        self.tangage = 0.08;
        self.distance = 1.6;
    }

    pub fn recadrer(&mut self, p: &Piece) {
        *self = Self {
            dessus: self.dessus,
            zone: self.zone,
            ..Self::cadrer(p)
        };
    }
}

pub fn installer(mut commandes: Commands) {
    commandes.spawn((
        CameraPiece,
        Camera3d::default(),
        Msaa::Sample4,
        DebandDither::Enabled,
    ));
    commandes.spawn((
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 1,
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
    ));
}

/// Rayon partant de l'œil et passant sous la souris, si elle est sur la pièce.
pub fn rayon(fenetre: &Window, camera: &Camera, place: &GlobalTransform) -> Option<(Vec2, Ray3d)> {
    let curseur = fenetre.cursor_position()?;
    // Bevy tient déjà compte de la zone de dessin : ne pas la retrancher ici.
    let rayon = camera.viewport_to_world(place, curseur).ok()?;
    Some((curseur, rayon))
}

pub fn piloter(
    mut vue: ResMut<Vue>,
    etat: Res<Etat>,
    fenetre: Single<&Window, With<PrimaryWindow>>,
    boutons: Res<ButtonInput<MouseButton>>,
    touches: Res<ButtonInput<KeyCode>>,
    mouvement: Res<AccumulatedMouseMotion>,
    molette: Res<AccumulatedMouseScroll>,
    egui: Res<EguiWantsInput>,
    mut prise: Local<bool>,
) {
    let dedans = fenetre
        .cursor_position()
        .is_some_and(|c| vue.zone.contains(c))
        && !etat.dialogue()
        && !egui.is_popup_open();
    let actifs = [MouseButton::Right, MouseButton::Middle];
    if boutons.any_just_pressed(actifs) {
        *prise = dedans;
    }
    if *prise && boutons.any_pressed(actifs) {
        let d = mouvement.delta;
        let majuscule = touches.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        let pixel = if vue.dessus {
            vue.etendue / vue.zone.height().max(1.0)
        } else {
            vue.distance * 0.0012
        };
        if vue.dessus {
            vue.cible += Vec3::new(-d.x, 0.0, -d.y) * pixel;
        } else if boutons.pressed(MouseButton::Middle) || majuscule {
            let rotation = Quat::from_euler(EulerRot::YXZ, vue.lacet, -vue.tangage, 0.0);
            vue.cible += rotation * Vec3::new(-d.x, d.y, 0.0) * pixel;
        } else {
            vue.lacet -= d.x * 0.006;
            vue.tangage = (vue.tangage + d.y * 0.006).clamp(-0.2, 1.5);
        }
        let p = &etat.projet.piece;
        let limite = Vec3::new(p.largeur, p.hauteur, p.profondeur);
        vue.cible = vue
            .cible
            .clamp(Vec3::new(-limite.x, 0.0, -limite.z), limite);
    }
    if dedans && molette.delta.y != 0.0 {
        let crans = match molette.unit {
            MouseScrollUnit::Line => molette.delta.y,
            MouseScrollUnit::Pixel => molette.delta.y / 60.0,
        };
        let facteur = 0.9_f32.powf(crans);
        vue.distance = (vue.distance * facteur).clamp(0.8, 60.0);
        vue.etendue = (vue.etendue * facteur).clamp(1.0, 60.0);
    }
}

pub fn placer(
    vue: Res<Vue>,
    visite: Res<Visite>,
    mode: Res<State<Mode>>,
    fenetre: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&mut Camera, &mut Transform, &mut Projection), With<CameraPiece>>,
) {
    let (mut camera, mut place, mut projection) = camera.into_inner();
    let visiter = *mode.get() == Mode::Visiter;
    if visiter {
        *place = Transform::from_xyz(visite.position.0, OEIL, visite.position.1).with_rotation(
            Quat::from_euler(EulerRot::YXZ, visite.lacet, visite.tangage, 0.0),
        );
    } else if vue.dessus {
        *place = Transform::from_translation(vue.cible.with_y(30.0))
            .looking_to(Vec3::NEG_Y, Vec3::NEG_Z);
    } else {
        let rotation = Quat::from_euler(EulerRot::YXZ, vue.lacet, -vue.tangage, 0.0);
        *place = Transform::from_translation(vue.cible + rotation * Vec3::Z * vue.distance)
            .with_rotation(rotation);
    }

    *projection = if !visiter && vue.dessus {
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: vue.etendue,
            },
            ..OrthographicProjection::default_3d()
        })
    } else {
        Projection::Perspective(PerspectiveProjection {
            fov: if visiter { 65_f32 } else { 42.0 }.to_radians(),
            near: 0.05,
            ..default()
        })
    };

    // Zone de dessin : tout l'écran en visite, l'espace libre sinon.
    let ecran = fenetre.physical_size();
    let (min, max) = if visiter {
        (UVec2::ZERO, ecran)
    } else {
        let k = fenetre.scale_factor();
        (
            (vue.zone.min * k).as_uvec2().min(ecran),
            (vue.zone.max * k).as_uvec2().min(ecran),
        )
    };
    let taille = max.saturating_sub(min);
    camera.is_active = taille.x > 0 && taille.y > 0;
    camera.viewport = camera.is_active.then(|| Viewport {
        physical_position: min,
        physical_size: taille,
        ..default()
    });
}
