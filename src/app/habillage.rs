//! Matières et couleurs posées sur les objets. Les textures sont calculées en
//! arrière-plan : l'image ne se fige pas quand on change de couleur.

use std::{collections::HashMap, path::Path};

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    math::Affine2,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use bibliotheque_3d::{
    decors,
    modele::{Couleur, Matiere},
    textures,
};

use super::etat::Etat;

const TACHES_MAX: usize = 3;
const CACHE_MAX: usize = 48;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Motif {
    Surface(Matiere, Couleur),
    Bois(Couleur),
    Image(String),
    Planisphere,
    /// Vu par une fenêtre, de jour ou de nuit.
    Paysage(bool),
}

#[derive(Component, Clone, Debug, PartialEq)]
pub struct Habillage {
    pub motif: Option<Motif>,
    pub couleur: Couleur,
    /// Mètres couverts par une répétition du motif.
    pub taille: f32,
    /// Hauteur sur largeur du cadre à remplir, une seule fois, par l'image.
    pub cadre: Option<f32>,
    pub rugosite: f32,
    pub refuse: bool,
}

pub struct Pixels {
    pub octets: Vec<u8>,
    pub largeur: u32,
    pub hauteur: u32,
}

enum Texture {
    Prete(Handle<Image>, f32),
    Illisible,
}

#[derive(Resource, Default)]
pub struct Textures {
    pretes: HashMap<Motif, Texture>,
    taches: HashMap<Motif, Task<Option<Pixels>>>,
}

fn calculer(motif: &Motif, images: &Path) -> Option<Pixels> {
    let cote = textures::COTE as u32;
    let (octets, largeur, hauteur) = match motif {
        Motif::Surface(m, c) => (textures::generer(*m, *c), cote, cote),
        Motif::Bois(c) => (textures::veinage(*c), cote, cote),
        Motif::Planisphere => {
            let (l, h) = decors::COTE_TERRE;
            (decors::planisphere(), l as u32, h as u32)
        }
        Motif::Paysage(jour) => {
            let cote = decors::COTE_PAYSAGE as u32;
            (decors::paysage(*jour), cote, cote)
        }
        Motif::Image(nom) => {
            let image = image::open(images.join(nom)).ok()?.to_rgba8();
            let (l, h) = image.dimensions();
            (image.into_raw(), l, h)
        }
    };
    Some(Pixels {
        octets,
        largeur,
        hauteur,
    })
}

pub fn en_image(p: Pixels) -> Image {
    let (octets, niveaux) =
        textures::avec_reductions(p.octets, p.largeur as usize, p.hauteur as usize);
    let mut image = Image::new_uninit(
        Extent3d {
            width: p.largeur,
            height: p.hauteur,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = niveaux;
    image.data = Some(octets);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

pub fn appliquer(
    mut textures: ResMut<Textures>,
    etat: Res<Etat>,
    mut images: ResMut<Assets<Image>>,
    mut matieres: ResMut<Assets<StandardMaterial>>,
    mut objets: Query<(&Habillage, &MeshMaterial3d<StandardMaterial>, Local2<'_>)>,
    mut commandes: Commands,
) {
    let textures = &mut *textures;
    textures.taches.retain(|motif, tache| {
        let Some(resultat) = block_on(poll_once(tache)) else {
            return true;
        };
        let texture = match resultat {
            Some(p) => {
                let proportion = p.hauteur as f32 / p.largeur as f32;
                Texture::Prete(images.add(en_image(p)), proportion)
            }
            None => Texture::Illisible,
        };
        textures.pretes.insert(motif.clone(), texture);
        false
    });

    for (habillage, materiau, (objet, pose)) in &mut objets {
        if pose.is_some_and(|p| p.0 == *habillage) {
            continue;
        }
        let texture = match &habillage.motif {
            None => None,
            Some(motif) => match textures.pretes.get(motif) {
                Some(Texture::Prete(image, proportion)) => Some((image.clone(), *proportion)),
                Some(Texture::Illisible) => None,
                None => {
                    if textures.taches.len() < TACHES_MAX && !textures.taches.contains_key(motif) {
                        let dossier = etat
                            .stockage
                            .lock()
                            .map(|s| s.dossier_images())
                            .unwrap_or_default();
                        let copie = motif.clone();
                        let tache = AsyncComputeTaskPool::get()
                            .spawn(async move { calculer(&copie, &dossier) });
                        textures.taches.insert(motif.clone(), tache);
                    }
                    // Le refus en rouge n'attend pas la texture suivante.
                    continue;
                }
            },
        };
        if let Some(mut m) = matieres.get_mut(&materiau.0) {
            let [r, v, b] = habillage.couleur;
            m.base_color = match (&texture, habillage.refuse) {
                (_, true) => Color::srgb(1.0, 0.25, 0.2),
                (Some(_), false) => Color::WHITE,
                (None, false) => Color::srgb_u8(r, v, b),
            };
            m.uv_transform = match (&texture, &habillage.motif) {
                (_, Some(Motif::Planisphere | Motif::Paysage(_))) => Affine2::IDENTITY,
                (Some((_, proportion)), _) => match habillage.cadre {
                    // L'image remplit le cadre ; ce qui dépasse est coupé.
                    Some(cadre) => {
                        let k =
                            Vec2::new((proportion / cadre).min(1.0), (cadre / proportion).min(1.0));
                        Affine2::from_scale_angle_translation(k, 0.0, (1.0 - k) / 2.0)
                    }
                    None => Affine2::from_scale(Vec2::new(
                        1.0 / habillage.taille,
                        1.0 / (habillage.taille * proportion),
                    )),
                },
                _ => m.uv_transform,
            };
            m.perceptual_roughness = habillage.rugosite;
            m.base_color_texture = texture.map(|t| t.0);
        }
        commandes.entity(objet).insert(Pose(habillage.clone()));
    }

    if textures.pretes.len() > CACHE_MAX {
        let utiles: Vec<_> = objets
            .iter()
            .filter_map(|(h, ..)| h.motif.clone())
            .collect();
        textures.pretes.retain(|motif, _| utiles.contains(motif));
    }
}

/// Dernier habillage réellement posé sur l'objet.
#[derive(Component)]
pub struct Pose(Habillage);

type Local2<'a> = (Entity, Option<&'a Pose>);
