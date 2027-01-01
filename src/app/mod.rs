//! L'application Bevy : elle affiche le modèle et le modifie.
mod camera;
mod editeur;
mod etat;
mod habillage;
mod livres;
mod panneau_livres;
mod panneaux;
mod recherches;
mod scene;
mod visite;
mod webcam;

use std::time::Duration;

use bevy::{
    prelude::*,
    window::WindowResolution,
    winit::{UpdateMode, WinitSettings},
};
use bevy_egui::{EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass};
use bibliotheque_3d::{modele::Projet, stockage::Stockage};

use etat::{Etat, Mode};

/// L'éditeur ne redessine qu'au besoin, pour ménager la batterie, mais assez
/// souvent pour afficher sans attendre les textures calculées à part.
pub fn rythme_editeur() -> WinitSettings {
    WinitSettings {
        focused_mode: UpdateMode::reactive(Duration::from_millis(50)),
        unfocused_mode: UpdateMode::reactive_low_power(Duration::from_millis(250)),
    }
}

pub fn lancer(stockage: Stockage, projet: Projet) {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Ma Bibliothèque".into(),
                name: Some("bibliotheque-3d".into()),
                resolution: WindowResolution::new(1280, 800),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .insert_resource(EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        .insert_resource(ClearColor(Color::srgb(0.13, 0.14, 0.16)))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(1.0, 0.96, 0.9),
            brightness: 420.0,
            ..default()
        })
        .insert_resource(rythme_editeur())
        .insert_resource(camera::Vue::cadrer(&projet.piece))
        .insert_resource(Etat::new(stockage, projet))
        .init_resource::<habillage::Textures>()
        .init_resource::<visite::Visite>()
        .init_state::<Mode>()
        .add_systems(
            Startup,
            (camera::installer, scene::installer, panneaux::installer),
        )
        .add_systems(EguiPrimaryContextPass, panneaux::afficher)
        .add_systems(
            Update,
            (
                (editeur::images_choisies, livres::recevoir).chain(),
                (
                    editeur::raccourcis,
                    editeur::souris,
                    livres::souris,
                    camera::piloter,
                )
                    .chain()
                    .run_if(in_state(Mode::Construire)),
                (visite::se_promener, visite::viser)
                    .chain()
                    .run_if(in_state(Mode::Visiter)),
                editeur::valider,
                camera::placer,
                (
                    scene::piece,
                    scene::meubles,
                    livres::dessiner,
                    habillage::appliquer,
                )
                    .chain(),
                (editeur::contours, livres::contours).run_if(in_state(Mode::Construire)),
            )
                .chain(),
        )
        .add_systems(Last, editeur::avant_de_quitter)
        .add_systems(OnEnter(Mode::Visiter), visite::entrer)
        .add_systems(OnExit(Mode::Visiter), visite::sortir)
        .run();
}
