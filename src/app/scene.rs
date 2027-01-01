//! La scène 3D, toujours déduite du modèle.

use std::collections::{BTreeMap, HashMap};

use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use bibliotheque_3d::{
    meubles::{Bloc, Partie, construire},
    modele::{Bibliotheque, Finition, Piece, Surface},
    textures::{TAILLE_VEINAGE, taille_reelle},
};

use super::{
    decor::{Lumineux, Sorte, Source},
    etat::{Cible, Element, Etat},
    habillage::{Habillage, Motif},
};

#[derive(Component)]
pub struct Panneau(Cible);

#[derive(Component)]
pub struct Lampe;

#[derive(Component)]
pub struct Meuble {
    vu: Bibliotheque,
    refuse: bool,
}

#[derive(Component)]
pub struct Corps;

const ECLAT: LinearRgba = LinearRgba::rgb(900.0, 780.0, 600.0);

/// Matériaux communs à tous les meubles.
#[derive(Resource)]
pub struct Communs {
    acier: Handle<StandardMaterial>,
    laiton: Handle<StandardMaterial>,
    verre: Handle<StandardMaterial>,
    ampoule: Handle<StandardMaterial>,
    globe: Handle<Mesh>,
}

#[derive(Default)]
pub struct Formes {
    pub points: Vec<[f32; 3]>,
    normales: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Formes {
    /// Rectangle de coin `o` et de côtés `u` et `v`, visible du côté u × v.
    /// Les coordonnées de texture sont en mètres.
    pub fn rectangle(&mut self, o: Vec3, u: Vec3, v: Vec3, tourne: bool, decalage: Vec2) {
        let base = self.points.len() as u32;
        let n = u.cross(v).normalize_or_zero();
        let (lu, lv) = (u.length(), v.length());
        for (p, a, b) in [
            (o, 0.0, lv),
            (o + u, lu, lv),
            (o + u + v, lu, 0.0),
            (o + v, 0.0, 0.0),
        ] {
            self.points.push(p.into());
            self.normales.push(n.into());
            let t = if tourne {
                Vec2::new(b, a)
            } else {
                Vec2::new(a, b)
            };
            self.uv.push((t + decalage).into());
        }
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|i: u32| base + i));
    }

    fn bloc(&mut self, b: &Bloc, decalage: Vec2) {
        let rotation = Quat::from_rotation_x(b.inclinaison);
        let centre = Vec3::from(b.centre);
        let [x, y, z] = [
            rotation * Vec3::X * b.taille[0],
            rotation * Vec3::Y * b.taille[1],
            rotation * Vec3::Z * b.taille[2],
        ];
        for (u, v, n) in [(x, y, z), (z, x, y), (y, z, x)] {
            for (u, v, n) in [(u, v, n), (v, u, -n)] {
                // Le fil du bois suit la plus grande longueur.
                let tourne = v.length() > u.length();
                self.rectangle(centre + (n - u - v) / 2.0, u, v, tourne, decalage);
            }
        }
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normales)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

pub fn installer(
    mut commandes: Commands,
    mut matieres: ResMut<Assets<StandardMaterial>>,
    mut formes: ResMut<Assets<Mesh>>,
) {
    commandes.insert_resource(Communs {
        acier: matieres.add(StandardMaterial {
            base_color: Color::srgb(0.07, 0.07, 0.075),
            metallic: 0.3,
            perceptual_roughness: 0.5,
            ..default()
        }),
        laiton: matieres.add(StandardMaterial {
            base_color: Color::srgb(0.75, 0.58, 0.28),
            metallic: 0.4,
            perceptual_roughness: 0.3,
            ..default()
        }),
        verre: matieres.add(StandardMaterial {
            base_color: Color::srgba(0.85, 0.93, 0.95, 0.10),
            perceptual_roughness: 0.05,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        ampoule: matieres.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: ECLAT,
            ..default()
        }),
        globe: formes.add(Sphere::new(0.09).mesh().uv(24, 16)),
    });
}

/// Une surface vue de l'intérieur seulement : de dehors, on voit à travers.
fn panneau(p: &Piece, cible: Cible) -> Mesh {
    let (l, h, d) = (p.largeur, p.hauteur, p.profondeur);
    let (x, z) = (l / 2.0, d / 2.0);
    let haut = Vec3::Y * h;
    let (o, u, v) = match cible {
        Cible::Sol => (Vec3::new(-x, 0.0, z), Vec3::X * l, Vec3::NEG_Z * d),
        Cible::Plafond => (Vec3::new(-x, h, -z), Vec3::X * l, Vec3::Z * d),
        Cible::Mur(0) => (Vec3::new(-x, 0.0, -z), Vec3::X * l, haut),
        Cible::Mur(1) => (Vec3::new(x, 0.0, -z), Vec3::Z * d, haut),
        Cible::Mur(2) => (Vec3::new(x, 0.0, z), Vec3::NEG_X * l, haut),
        Cible::Mur(_) => (Vec3::new(-x, 0.0, z), Vec3::NEG_Z * d, haut),
    };
    let mut formes = Formes::default();
    formes.rectangle(o, u, v, false, Vec2::ZERO);
    formes.mesh()
}

fn habiller(s: &Surface) -> Habillage {
    let (motif, taille) = match &s.image {
        Some(nom) => (Motif::Image(nom.clone()), 2.0),
        None => (
            Motif::Surface(s.matiere, s.couleur),
            taille_reelle(s.matiere),
        ),
    };
    Habillage {
        motif: Some(motif),
        couleur: s.couleur,
        taille: taille * s.echelle,
        rugosite: 0.85,
        cadre: None,
        refuse: false,
    }
}

pub fn piece(
    mut commandes: Commands,
    etat: Res<Etat>,
    communs: Res<Communs>,
    mut dimensions: Local<Option<(f32, f32, f32)>>,
    mut formes: ResMut<Assets<Mesh>>,
    mut matieres: ResMut<Assets<StandardMaterial>>,
    mut panneaux: Query<(&Panneau, &mut Habillage)>,
    anciens: Query<Entity, Or<(With<Panneau>, With<Lampe>)>>,
) {
    let p = &etat.projet.piece;
    let mesures = (p.largeur, p.profondeur, p.hauteur);
    if *dimensions == Some(mesures) {
        for (panneau, mut habillage) in &mut panneaux {
            habillage.set_if_neq(habiller(panneau.0.surface(&etat.projet)));
        }
        return;
    }
    *dimensions = Some(mesures);
    for e in &anciens {
        commandes.entity(e).despawn();
    }
    for cible in Cible::TOUTES {
        commandes.spawn((
            Panneau(cible),
            habiller(cible.surface(&etat.projet)),
            Mesh3d(formes.add(panneau(p, cible))),
            MeshMaterial3d(matieres.add(StandardMaterial::default())),
            NotShadowCaster,
        ));
    }
    // Une suspension par portion de pièce d'environ 5 m ; seules les deux
    // premières projettent des ombres, pour ménager la carte graphique.
    let (nx, nz) = (
        (p.largeur / 5.5).ceil() as i32,
        (p.profondeur / 5.5).ceil() as i32,
    );
    let surface = p.largeur * p.profondeur / (nx * nz) as f32;
    for i in 0..nx * nz {
        let x = ((i % nx) as f32 + 0.5) / nx as f32 - 0.5;
        let z = ((i / nx) as f32 + 0.5) / nz as f32 - 0.5;
        commandes.spawn((
            Lampe,
            Source {
                force: 60_000.0 + 11_000.0 * surface,
                sorte: Sorte::Plafond(i as usize),
            },
            PointLight {
                color: Color::srgb(1.0, 0.9, 0.76),
                range: 25.0,
                radius: 0.09,
                ..default()
            },
            // Plus bas sous un haut plafond, sans gêner sous un plafond bas.
            Transform::from_xyz(
                x * p.largeur,
                p.hauteur - if p.hauteur > 2.5 { 0.45 } else { 0.25 },
                z * p.profondeur,
            ),
            Visibility::default(),
            // Le globe est un objet à part : sur le même objet, la lumière
            // s'éteindrait dès que le globe sort du champ de vision.
            children![(
                Mesh3d(communs.globe.clone()),
                MeshMaterial3d(communs.ampoule.clone()),
                Lumineux(ECLAT),
                NotShadowCaster,
                NotShadowReceiver,
            )],
        ));
    }
}

pub fn place(b: &Bibliotheque) -> Transform {
    Transform::from_xyz(b.x, 0.0, b.z).with_rotation(Quat::from_rotation_y(b.angle.to_radians()))
}

fn finition(b: &Bibliotheque, refuse: bool) -> Habillage {
    Habillage {
        motif: (b.finition == Finition::Bois).then_some(Motif::Bois(b.couleur)),
        couleur: b.couleur,
        taille: TAILLE_VEINAGE,
        rugosite: match b.finition {
            Finition::Bois => 0.6,
            Finition::Laque => 0.3,
            Finition::Metal => 0.42,
        },
        cadre: None,
        refuse,
    }
}

/// Les mêmes blocs, donc la même forme ?
pub fn meme_forme(a: &Bibliotheque, b: &Bibliotheque) -> bool {
    (a.style, a.largeur, a.hauteur, a.profondeur, a.etageres)
        == (b.style, b.largeur, b.hauteur, b.profondeur, b.etageres)
}

pub fn meubles(
    mut commandes: Commands,
    etat: Res<Etat>,
    communs: Res<Communs>,
    mut formes: ResMut<Assets<Mesh>>,
    mut matieres: ResMut<Assets<StandardMaterial>>,
    mut vus: Query<(Entity, &mut Meuble, &mut Transform, &Children)>,
    mut corps: Query<&mut Habillage, With<Corps>>,
) {
    let mut voulus: HashMap<u32, (&Bibliotheque, bool)> = etat
        .projet
        .bibliotheques
        .iter()
        .map(|b| (b.id, (b, false)))
        .collect();
    if let Some(g) = etat.glissement.as_ref().filter(|g| g.commence)
        && let Element::Meuble(b) = &g.candidat
    {
        voulus.insert(b.id, (b, !g.valide));
    }
    for (e, mut meuble, mut transform, enfants) in &mut vus {
        match voulus.get(&meuble.vu.id) {
            Some((b, refuse)) if meme_forme(b, &meuble.vu) => {
                if **b != meuble.vu || *refuse != meuble.refuse {
                    *transform = place(b);
                    for &enfant in enfants {
                        if let Ok(mut h) = corps.get_mut(enfant) {
                            h.set_if_neq(finition(b, *refuse));
                        }
                    }
                    (meuble.vu, meuble.refuse) = ((*b).clone(), *refuse);
                }
                voulus.remove(&meuble.vu.id);
            }
            _ => commandes.entity(e).despawn(),
        }
    }
    for (b, refuse) in voulus.into_values() {
        let mut groupes: BTreeMap<u8, Formes> = BTreeMap::new();
        for (i, bloc) in construire(b).iter().enumerate() {
            let groupe = match bloc.partie {
                Partie::Corps | Partie::Etagere => 0,
                Partie::Acier => 1,
                Partie::Laiton => 2,
                Partie::Verre => 3,
            };
            // Chaque planche montre une autre partie du veinage.
            let decalage = Vec2::new(i as f32 * 0.37, i as f32 * 0.23);
            groupes.entry(groupe).or_default().bloc(bloc, decalage);
        }
        commandes
            .spawn((
                Meuble {
                    vu: b.clone(),
                    refuse,
                },
                place(b),
                Visibility::default(),
            ))
            .with_children(|parent| {
                for (groupe, forme) in groupes {
                    let mesh = Mesh3d(formes.add(forme.mesh()));
                    match groupe {
                        0 => parent.spawn((
                            Corps,
                            mesh,
                            MeshMaterial3d(matieres.add(StandardMaterial::default())),
                            finition(b, refuse),
                        )),
                        1 => parent.spawn((mesh, MeshMaterial3d(communs.acier.clone()))),
                        2 => parent.spawn((mesh, MeshMaterial3d(communs.laiton.clone()))),
                        _ => parent.spawn((
                            mesh,
                            MeshMaterial3d(communs.verre.clone()),
                            NotShadowCaster,
                        )),
                    };
                }
            });
    }
}
