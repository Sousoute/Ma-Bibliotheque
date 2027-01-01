//! Le décor dans la scène : objets, modèles importés, lumière et qualité.

use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use bibliotheque_3d::{
    decors::{Decor, Maillage, Objet, Role, construire},
    modele::Ambiance,
    modeles3d::{self, Modele},
};
use chrono::{Local as Ici, Timelike};

use super::{
    camera::{CameraPiece, Vue},
    etat::{Element, Etat, Mode},
    habillage::{Habillage, Motif, Pixels, en_image},
};

#[derive(Component)]
pub struct DecorVu {
    vu: Decor,
    refuse: bool,
    /// Le modèle importé reste à afficher.
    en_attente: bool,
}

#[derive(Component, Clone, Copy)]
pub enum Aiguille {
    Heures,
    Minutes,
}

/// Une source de lumière et sa force de référence, en lumens.
#[derive(Component)]
pub struct Source {
    pub force: f32,
    pub sorte: Sorte,
}

#[derive(PartialEq)]
pub enum Sorte {
    /// Suspension, et son rang : les premières projettent des ombres.
    Plafond(usize),
    Lampadaire,
    Fenetre,
}

/// Ampoule ou abat-jour, et son éclat quand la lampe est à pleine force.
#[derive(Component)]
pub struct Lumineux(pub LinearRgba);

type Morceaux = Vec<(Handle<Mesh>, Handle<StandardMaterial>)>;

enum Charge {
    EnCours(Task<Result<Modele, String>>),
    Pret(Morceaux),
    Illisible,
}

#[derive(Resource, Default)]
pub struct Modeles(HashMap<String, Charge>);

fn maillage(m: Maillage) -> Mesh {
    let couleurs: Vec<[f32; 4]> = m
        .couleurs
        .iter()
        .map(|[r, v, b]| Color::srgb_u8(*r, *v, *b).to_linear().to_f32_array())
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normales)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, m.uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, couleurs)
    .with_inserted_indices(Indices::U32(m.indices))
}

fn place(d: &Decor) -> Transform {
    Transform::from_xyz(d.x, d.y, d.z).with_rotation(Quat::from_rotation_y(d.angle.to_radians()))
}

fn habiller(d: &Decor, role: Role, ambiance: Ambiance, refuse: bool) -> Habillage {
    let jour = ambiance == Ambiance::Jour;
    let motif = match role {
        Role::Image => Some(match &d.image {
            Some(nom) => Motif::Image(nom.clone()),
            None => Motif::Paysage(true),
        }),
        Role::Ciel => Some(Motif::Paysage(jour)),
        Role::Terre => Some(Motif::Planisphere),
        _ => None,
    };
    Habillage {
        motif,
        couleur: [255; 3],
        taille: 1.0,
        // Le tapis est à plat : sa longueur tient lieu de hauteur.
        cadre: (role == Role::Image).then(|| {
            let h = if d.objet == Objet::Tapis {
                d.taille[2]
            } else {
                d.taille[1]
            };
            h / d.taille[0]
        }),
        rugosite: match role {
            Role::Mat => 0.9,
            Role::Laiton => 0.3,
            _ => 0.5,
        },
        refuse,
    }
}

/// Partie d'un décor, qui change d'aspect sans changer de forme.
#[derive(Component)]
pub struct Morceau(Role);

pub fn decors(
    mut commandes: Commands,
    etat: Res<Etat>,
    mut modeles: ResMut<Modeles>,
    mut formes: ResMut<Assets<Mesh>>,
    mut matieres: ResMut<Assets<StandardMaterial>>,
    mut vus: Query<(Entity, &mut DecorVu, &mut Transform, Option<&Children>)>,
    mut morceaux: Query<(&Morceau, &mut Habillage)>,
) {
    let ambiance = etat.projet.piece.ambiance;
    let mut voulus: HashMap<u32, (&Decor, bool)> = etat
        .projet
        .decors
        .iter()
        .map(|d| (d.id, (d, false)))
        .collect();
    if let Some(g) = etat.glissement.as_ref().filter(|g| g.commence)
        && let Element::Decor(d) = &g.candidat
    {
        voulus.insert(d.id, (d, !g.valide));
    }
    for (e, mut decor, mut transform, enfants) in &mut vus {
        match voulus.get(&decor.vu.id) {
            Some((d, refuse)) if d.meme_forme(&decor.vu) => {
                for enfant in enfants.into_iter().flatten() {
                    if let Ok((m, mut h)) = morceaux.get_mut(*enfant) {
                        h.set_if_neq(habiller(d, m.0, ambiance, *refuse));
                    }
                }
                if **d != decor.vu || *refuse != decor.refuse {
                    *transform = place(d);
                    (decor.vu, decor.refuse) = ((*d).clone(), *refuse);
                }
                voulus.remove(&decor.vu.id);
            }
            _ => commandes.entity(e).despawn(),
        }
    }
    for (d, refuse) in voulus.into_values() {
        let mut entite = commandes.spawn((
            DecorVu {
                vu: d.clone(),
                refuse,
                en_attente: d.objet == Objet::Modele,
            },
            place(d),
            Visibility::default(),
        ));
        if let Some(chemin) = d.modele.as_ref().filter(|c| modeles3d::chemin_sur(c)) {
            modeles.0.entry(chemin.clone()).or_insert_with(|| {
                let fichier = etat
                    .stockage
                    .lock()
                    .map(|s| s.dossier_modeles().join(chemin))
                    .unwrap_or_default();
                Charge::EnCours(
                    AsyncComputeTaskPool::get().spawn(async move { modeles3d::charger(&fichier) }),
                )
            });
        }
        entite.with_children(|parent| {
            for (role, m) in construire(d) {
                let matiere = StandardMaterial {
                    base_color: Color::srgba(0.85, 0.93, 0.95, 0.08),
                    metallic: if role == Role::Laiton { 0.4 } else { 0.0 },
                    unlit: role == Role::Ciel,
                    alpha_mode: if role == Role::Verre {
                        AlphaMode::Blend
                    } else {
                        AlphaMode::Opaque
                    },
                    ..default()
                };
                let mut morceau = parent.spawn((
                    Morceau(role),
                    Mesh3d(formes.add(maillage(m))),
                    MeshMaterial3d(matieres.add(matiere)),
                ));
                // La vitre garde sa transparence.
                if role != Role::Verre {
                    morceau.insert(habiller(d, role, ambiance, refuse));
                }
                match role {
                    Role::Lumiere => {
                        let eclat = LinearRgba::rgb(340.0, 255.0, 160.0);
                        morceau.insert((Lumineux(eclat), NotShadowCaster, NotShadowReceiver));
                    }
                    Role::Ciel | Role::Verre => {
                        morceau.insert((NotShadowCaster, NotShadowReceiver));
                    }
                    _ => {}
                }
            }
            let [l, h, p] = d.taille;
            match d.objet {
                Objet::Lampe => {
                    parent.spawn((
                        Source {
                            force: 42_000.0,
                            sorte: Sorte::Lampadaire,
                        },
                        PointLight {
                            color: Color::srgb(1.0, 0.82, 0.6),
                            range: 9.0,
                            radius: 0.1,
                            ..default()
                        },
                        Transform::from_xyz(0.0, h * 0.9, 0.0),
                    ));
                }
                Objet::Fenetre => {
                    parent.spawn((
                        Source {
                            force: 70_000.0 * (l * h).min(6.0),
                            sorte: Sorte::Fenetre,
                        },
                        PointLight {
                            color: Color::srgb(0.86, 0.93, 1.0),
                            range: 14.0,
                            radius: 0.3,
                            ..default()
                        },
                        Transform::from_xyz(0.0, h * 0.6, p + 0.9),
                    ));
                }
                Objet::Horloge => {
                    let noir = matieres.add(StandardMaterial {
                        base_color: Color::srgb(0.06, 0.05, 0.05),
                        ..default()
                    });
                    for (aiguille, long, large, avant) in [
                        (Aiguille::Heures, 0.24, 0.032, 0.70),
                        (Aiguille::Minutes, 0.36, 0.02, 0.80),
                    ] {
                        let forme = Cuboid::new(l * large, h * long, p * 0.06);
                        // La forme pivote par sa base, au centre du cadran.
                        let forme =
                            Mesh::from(forme).translated_by(Vec3::Y * h * (long / 2.0 - 0.04));
                        parent.spawn((
                            aiguille,
                            Mesh3d(formes.add(forme)),
                            MeshMaterial3d(noir.clone()),
                            Transform::from_xyz(0.0, h / 2.0, p * (avant - 0.5)),
                        ));
                    }
                }
                _ => {}
            }
        });
    }
}

fn en_morceaux(
    m: Modele,
    formes: &mut Assets<Mesh>,
    matieres: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> Morceaux {
    let textures: Vec<Handle<Image>> = m
        .textures
        .into_iter()
        .map(|(octets, largeur, hauteur)| {
            images.add(en_image(Pixels {
                octets,
                largeur,
                hauteur,
            }))
        })
        .collect();
    m.parties
        .into_iter()
        .map(|p| {
            let [r, v, b, a] = p.couleur;
            let matiere = StandardMaterial {
                base_color: Color::linear_rgba(r, v, b, a),
                base_color_texture: p.texture.and_then(|t| textures.get(t).cloned()),
                // Sans reflets d'environnement, un métal pur serait noir.
                metallic: p.metal.min(0.4),
                perceptual_roughness: p.rugosite.max(0.05),
                emissive: LinearRgba::from_f32_array_no_alpha(p.lumiere) * 300.0,
                alpha_mode: if p.transparent {
                    AlphaMode::Blend
                } else {
                    AlphaMode::Mask(0.5)
                },
                double_sided: p.deux_faces,
                cull_mode: (!p.deux_faces).then_some(bevy::render::render_resource::Face::Back),
                ..default()
            };
            let forme = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p.points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, p.normales)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, p.uv)
            .with_inserted_indices(Indices::U32(p.indices));
            (formes.add(forme), matieres.add(matiere))
        })
        .collect()
}

/// Affiche les modèles importés dès qu'ils sont lus. Les copies partagent la
/// même forme en mémoire.
pub fn modeles(
    mut commandes: Commands,
    mut etat: ResMut<Etat>,
    mut modeles: ResMut<Modeles>,
    mut formes: ResMut<Assets<Mesh>>,
    mut matieres: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut vus: Query<(Entity, &mut DecorVu)>,
) {
    for charge in modeles.0.values_mut() {
        if let Charge::EnCours(tache) = charge
            && let Some(r) = block_on(poll_once(tache))
        {
            *charge = match r {
                Ok(m) => Charge::Pret(en_morceaux(m, &mut formes, &mut matieres, &mut images)),
                Err(_) => {
                    etat.bypass_change_detection().dire_longtemps(
                        "Un modèle 3D est absent ou abîmé : un cube gris le remplace.",
                    );
                    Charge::Illisible
                }
            };
        }
    }
    for (e, mut d) in &mut vus {
        if !d.en_attente {
            continue;
        }
        let charge = d.vu.modele.as_ref().and_then(|c| modeles.0.get(c));
        let morceaux = match charge {
            Some(Charge::EnCours(_)) => continue,
            Some(Charge::Pret(m)) => m.clone(),
            Some(Charge::Illisible) | None => vec![(
                formes.add(Mesh::from(Cuboid::from_length(1.0)).translated_by(Vec3::Y * 0.5)),
                matieres.add(StandardMaterial::from(Color::srgb(0.5, 0.5, 0.5))),
            )],
        };
        d.en_attente = false;
        let echelle = Transform::from_scale(d.vu.taille.into());
        commandes.entity(e).with_children(|parent| {
            for (forme, matiere) in morceaux {
                parent.spawn((Mesh3d(forme), MeshMaterial3d(matiere), echelle));
            }
        });
    }
}

/// Une fenêtre vue de dehors cacherait la pièce, comme le ferait son mur.
pub fn de_dos(d: &Decor, oeil: Vec3) -> bool {
    let avant = Quat::from_rotation_y(d.angle.to_radians()) * Vec3::Z;
    d.objet.accroche() && (oeil - Vec3::new(d.x, d.y, d.z)).dot(avant) < 0.0
}

pub fn masquer(
    vue: Res<Vue>,
    mode: Res<State<Mode>>,
    camera: Single<&Transform, (With<CameraPiece>, Without<DecorVu>)>,
    mut vus: Query<(&DecorVu, &mut Visibility)>,
) {
    let libre = *mode.get() == Mode::Construire && !vue.dessus;
    for (d, mut visible) in &mut vus {
        visible.set_if_neq(if libre && de_dos(&d.vu, camera.translation) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

pub fn horloges(mut aiguilles: Query<(&Aiguille, &mut Transform)>) {
    let maintenant = Ici::now();
    let minutes = maintenant.minute() as f32 + maintenant.second() as f32 / 60.0;
    for (aiguille, mut t) in &mut aiguilles {
        let tour = match aiguille {
            Aiguille::Heures => (maintenant.hour() % 12) as f32 / 12.0 + minutes / 720.0,
            Aiguille::Minutes => minutes / 60.0,
        };
        let rotation = Quat::from_rotation_z(-tour * std::f32::consts::TAU);
        if t.rotation.angle_between(rotation) > 1e-3 {
            t.rotation = rotation;
        }
    }
}

pub fn eclairer(
    etat: Res<Etat>,
    mut ambiante: ResMut<GlobalAmbientLight>,
    mut sources: Query<(&Source, &mut PointLight)>,
    lumineux: Query<(&Lumineux, &MeshMaterial3d<StandardMaterial>)>,
    mut matieres: ResMut<Assets<StandardMaterial>>,
    mut camera: Single<&mut Msaa, With<CameraPiece>>,
) {
    let p = &etat.projet.piece;
    let jour = p.ambiance == Ambiance::Jour;
    let (couleur, clarte) = if jour {
        (Color::srgb(0.93, 0.96, 1.0), 950.0)
    } else {
        (Color::srgb(1.0, 0.96, 0.9), 420.0)
    };
    if ambiante.brightness != clarte {
        (ambiante.color, ambiante.brightness) = (couleur, clarte);
    }
    for (source, mut lumiere) in &mut sources {
        let force = match source.sorte {
            Sorte::Fenetre if jour => source.force,
            Sorte::Fenetre => 0.0,
            // En plein jour, une lampe se remarque moins.
            _ => source.force * p.eclairage * if jour { 0.6 } else { 1.0 },
        };
        let ombres = !etat.legere && matches!(source.sorte, Sorte::Plafond(i) if i < 2);
        if lumiere.intensity != force || lumiere.shadow_maps_enabled != ombres {
            lumiere.intensity = force;
            lumiere.shadow_maps_enabled = ombres;
        }
    }
    for (Lumineux(eclat), matiere) in &lumineux {
        let eclat = *eclat * p.eclairage.min(1.0);
        if matieres
            .get(&matiere.0)
            .is_some_and(|m| m.emissive != eclat)
            && let Some(mut m) = matieres.get_mut(&matiere.0)
        {
            m.emissive = eclat;
        }
    }
    let lissage = if etat.legere {
        Msaa::Off
    } else {
        Msaa::Sample4
    };
    if **camera != lissage {
        **camera = lissage;
    }
}
