//! Les livres dans la pièce : dessin, visée, rangement à la souris.

use std::{collections::HashMap, sync::Arc};

use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
    window::PrimaryWindow,
};
use bevy_egui::input::EguiWantsInput;
use bibliotheque_3d::{
    livres::Livre,
    meubles::{Emplacement, emplacements},
    modele::{Bibliotheque, Couleur, Projet},
    rangement::volume,
    tranches,
};

use super::{
    camera::{CameraPiece, Vue, rayon},
    editeur::toucher,
    etat::{Element, EnMain, Etat, Glissement, Onglet},
    habillage::{Pixels, en_image},
    scene::{Formes, meme_forme, place},
};

/// Distance d'entrée d'un rayon dans une boîte alignée sur les axes.
pub fn traverser(o: Vec3, d: Vec3, min: [f32; 3], max: [f32; 3]) -> Option<f32> {
    let (mut entree, mut sortie) = (0.0_f32, f32::MAX);
    for i in 0..3 {
        if d[i].abs() < 1e-6 {
            if o[i] < min[i] || o[i] > max[i] {
                return None;
            }
            continue;
        }
        let (a, c) = ((min[i] - o[i]) / d[i], (max[i] - o[i]) / d[i]);
        entree = entree.max(a.min(c));
        sortie = sortie.min(a.max(c));
    }
    (entree <= sortie).then_some(entree)
}

/// Le rayon dans le repère d'un meuble.
fn local(b: &Bibliotheque, r: &Ray3d) -> (Vec3, Vec3) {
    let bout = r.origin + *r.direction;
    let (ox, oz) = b.vers_local(r.origin.x, r.origin.z);
    let (bx, bz) = b.vers_local(bout.x, bout.z);
    (
        Vec3::new(ox, r.origin.y, oz),
        Vec3::new(bx - ox, r.direction.y, bz - oz),
    )
}

/// Meubles touchés de face, du plus proche au plus lointain.
fn meubles_vises<'a>(p: &'a Projet, r: &Ray3d) -> Vec<(f32, &'a Bibliotheque)> {
    let mut v: Vec<_> = p
        .bibliotheques
        .iter()
        .filter_map(|b| toucher(&(0.0, b.clone()), r).map(|d| (d, b)))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// Le livre sous le rayon et sa distance, s'il n'est caché par aucun meuble.
pub fn viser_livre(p: &Projet, r: &Ray3d) -> Option<(u32, f32)> {
    let (_, b) = meubles_vises(p, r).into_iter().next()?;
    let (o, d) = local(b, r);
    if d.z >= 0.0 {
        return None; // on regarde le dos du meuble
    }
    let places = emplacements(b);
    p.rayons
        .iter()
        .filter(|rayon| rayon.meuble == b.id)
        .filter_map(|rayon| Some((rayon, places.get(rayon.etagere as usize)?)))
        .filter(|(_, e)| {
            // Écarte d'un coup les étagères que le rayon ne croise pas.
            let (g, droite) = (e.segments[0].0, e.segments[e.segments.len() - 1].1);
            let (min, max) = ([g, e.y, -9.0], [droite, e.y + e.hauteur + 0.1, 9.0]);
            traverser(o, d, min, max).is_some()
        })
        .flat_map(|(rayon, e)| {
            p.disposition(rayon)
                .into_iter()
                .map(move |(l, x)| (l, x, e))
        })
        .filter_map(|(l, x, e)| {
            let (min, max) = volume(e, l, x);
            traverser(o, d, min, max).map(|t| (l.id, t))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Meuble, étagère et abscisse visés.
fn viser_etagere(p: &Projet, r: &Ray3d) -> Option<(u32, u32, f32)> {
    let (_, b) = meubles_vises(p, r).into_iter().next()?;
    let (o, d) = local(b, r);
    if d.z >= -1e-3 {
        return None;
    }
    let touche = |e: &Emplacement| o + d * ((e.arriere + e.profondeur - o.z) / d.z);
    emplacements(b)
        .iter()
        .enumerate()
        .find(|(_, e)| (e.y - 0.03..e.y + e.hauteur).contains(&touche(e).y))
        .map(|(i, e)| (b.id, i as u32, touche(e).x))
}

/// Dans l'onglet Livres, la souris agit sur les livres et non les meubles.
pub fn souris(
    mut etat: ResMut<Etat>,
    vue: Res<Vue>,
    fenetre: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<CameraPiece>>,
    boutons: Res<ButtonInput<MouseButton>>,
    egui: Res<EguiWantsInput>,
) {
    if etat.onglet != Onglet::Livres || etat.dialogue() {
        return;
    }
    let etat = &mut *etat;
    let visee = rayon(&fenetre, camera.0, camera.1)
        .filter(|(c, _)| vue.zone.contains(*c) && !egui.is_popup_open());
    let clic = boutons.just_pressed(MouseButton::Left);

    if clic
        && let Some((curseur, r)) = &visee
        && !etat.en_main.as_ref().is_some_and(|m| m.au_clic)
    {
        etat.livre = viser_livre(&etat.projet, r).map(|(id, _)| id);
        etat.en_main = etat.livre.map(|id| EnMain {
            id,
            curseur: *curseur,
            commence: false,
            au_clic: false,
            cible: None,
        });
        return;
    }
    let Some(m) = &mut etat.en_main else { return };
    m.cible = visee
        .as_ref()
        .and_then(|(_, r)| viser_etagere(&etat.projet, r));
    if let Some((c, _)) = &visee {
        m.commence |= m.au_clic || c.distance(m.curseur) > 6.0;
    }
    let pose = if m.au_clic {
        clic && visee.is_some()
    } else {
        !boutons.pressed(MouseButton::Left)
    };
    if !pose {
        return;
    }
    let (id, cible, commence, au_clic) = (m.id, m.cible, m.commence, m.au_clic);
    let resultat = match cible {
        Some((meuble, etagere, x)) if commence => etat.projet.placer(id, meuble, etagere, x),
        None if au_clic => Err("Cliquez sur une étagère, vue de face.".into()),
        _ => Ok(()),
    };
    match resultat {
        Ok(()) => etat.en_main = None,
        Err(refus) => {
            // En mode « au clic », on peut viser une autre étagère.
            if !au_clic {
                etat.en_main = None;
            }
            etat.dire(refus);
        }
    }
}

/// Reçoit les fiches trouvées et les codes lus par la webcam.
pub fn recevoir(mut etat: ResMut<Etat>) {
    let etat = etat.bypass_change_detection();
    while let Some(r) = etat.recherches.suivante() {
        etat.recevoir(&r);
        if r.notice.is_none() {
            etat.dire(if r.incomplete {
                "Les catalogues ne répondent pas. Le livre est gardé, sa fiche reste à compléter."
            } else {
                "Ce livre est absent des catalogues. Complétez sa fiche à la main."
            });
        }
    }
    while let Some(lecture) = etat.webcam.as_mut().and_then(|w| w.lecture()) {
        match lecture {
            Ok(isbn) => etat.ajouter_isbn(&isbn),
            Err(panne) => {
                etat.webcam = None;
                etat.dire(panne);
            }
        }
    }
}

fn boite(b: &Bibliotheque, min: [f32; 3], max: [f32; 3]) -> Transform {
    let (min, max) = (Vec3::from(min), Vec3::from(max));
    place(b) * Transform::from_translation((min + max) / 2.0).with_scale(max - min + 0.003)
}

const DORE: Color = Color::srgb(1.0, 0.78, 0.3);

pub fn contour(p: &Projet, id: u32, traits: &mut Gizmos) {
    let Some((meuble, etagere, _)) = p.place_de(id) else {
        return;
    };
    if let (Some(b), Some(e), Some(rayon)) = (
        p.bibliotheque(meuble),
        p.emplacement(meuble, etagere),
        p.rayon(meuble, etagere),
    ) && let Some((l, x)) = p.disposition(rayon).into_iter().find(|(l, _)| l.id == id)
    {
        let (min, max) = volume(&e, l, x);
        traits.cube(boite(b, min, max), DORE);
    }
}

pub fn contours(etat: Res<Etat>, mut traits: Gizmos) {
    if etat.onglet != Onglet::Livres {
        return;
    }
    let p = &etat.projet;
    if let Some(id) = etat.livre {
        contour(p, id, &mut traits);
    }
    if let Some(m) = etat.en_main.as_ref().filter(|m| m.commence)
        && let Some((meuble, etagere, x)) = m.cible
        && let (Some(b), Some(e), Some(l)) = (
            p.bibliotheque(meuble),
            p.emplacement(meuble, etagere),
            p.livre(m.id),
        )
    {
        let (min, max) = volume(&e, l, x - l.dimensions().0 / 2.0);
        traits.cube(boite(b, min, max), Color::WHITE);
    }
}

/// Point de vue face à un livre rangé.
pub fn aller_au_livre(p: &Projet, id: u32, vue: &mut Vue) {
    let Some((meuble, etagere, _)) = p.place_de(id) else {
        return;
    };
    if let (Some(b), Some(e), Some(rayon)) = (
        p.bibliotheque(meuble),
        p.emplacement(meuble, etagere),
        p.rayon(meuble, etagere),
    ) && let Some((l, x)) = p.disposition(rayon).into_iter().find(|(l, _)| l.id == id)
    {
        let (min, max) = volume(&e, l, x);
        let centre = (Vec3::from(min) + Vec3::from(max)) / 2.0;
        vue.regarder(place(b) * centre, b.angle.to_radians());
    }
}

/// Les livres d'une étagère, réunis en un seul objet.
#[derive(Component)]
pub struct Etagere {
    cle: (u32, u32),
    vu: Contenu,
}

#[derive(Clone)]
pub struct Contenu {
    meuble: Bibliotheque,
    livres: Vec<(Arc<Livre>, f32)>,
}

impl Contenu {
    fn identique(&self, autre: &Self) -> bool {
        meme_forme(&self.meuble, &autre.meuble) && self.livres == autre.livres
    }
}

pub struct Dessin {
    dos: Mesh,
    corps: Mesh,
    image: Image,
}

fn lineaire([r, v, b]: Couleur) -> [f32; 4] {
    Color::srgb_u8(r, v, b).to_linear().to_f32_array()
}

fn calculer(contenu: &Contenu, e: &Emplacement) -> Dessin {
    let livres: Vec<&Livre> = contenu.livres.iter().map(|(l, _)| &**l).collect();
    let planche = tranches::planche(&livres);
    let (mut dos, mut corps) = (Formes::default(), Formes::default());
    let mut couleurs: Vec<[f32; 4]> = Vec::new();
    for ((l, x), [u0, u1, v0]) in contenu.livres.iter().zip(&planche.places) {
        let (min, max) = volume(e, l, *x);
        let (min, max) = (Vec3::from(min), Vec3::from(max));
        let t = max - min;
        let (x, y, z) = (Vec3::X * t.x, Vec3::Y * t.y, Vec3::Z * t.z);
        let debut = dos.uv.len();
        dos.rectangle(min + z, x, y, false, Vec2::ZERO);
        dos.uv.truncate(debut);
        dos.uv
            .extend([[*u0, 1.0], [*u1, 1.0], [*u1, *v0], [*u0, *v0]]);

        let plat = lineaire(l.couleur);
        let papier = lineaire([232, 222, 200]);
        let mut face = |o: Vec3, u: Vec3, v: Vec3, c: [f32; 4]| {
            corps.rectangle(o, u, v, false, Vec2::ZERO);
            couleurs.resize(corps.points.len(), c);
        };
        face(min, z, y, plat);
        face(min + x + z, -z, y, plat);
        face(min + x, -x, y, papier);
        // En tête : les deux plats, et la tranche des pages entre eux.
        let bord = Vec3::X * (t.x * 0.12).min(0.0015);
        let haut = min + y + z;
        face(haut, bord, -z, plat);
        face(haut + bord, x - bord * 2.0, -z, papier);
        face(haut + x - bord, bord, -z, plat);
    }
    Dessin {
        dos: dos.mesh(),
        corps: corps
            .mesh()
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, couleurs),
        image: en_image(Pixels {
            octets: planche.octets,
            largeur: planche.largeur,
            hauteur: planche.hauteur,
        }),
    }
}

/// Étagères en cours de dessin, hors du fil d'affichage.
type Chantiers = HashMap<(u32, u32), (Contenu, Task<Dessin>)>;

pub fn dessiner(
    mut commandes: Commands,
    etat: Res<Etat>,
    mut vu: Local<Option<Projet>>,
    mut chantiers: Local<Chantiers>,
    mut papier: Local<Option<Handle<StandardMaterial>>>,
    mut formes: ResMut<Assets<Mesh>>,
    mut matieres: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut etageres: Query<(Entity, &Etagere, &mut Transform)>,
) {
    let p = &etat.projet;
    let glissement = etat.glissement.as_ref().filter(|g| g.commence);
    // Le meuble tiré emmène ses livres.
    for (_, etagere, mut transform) in &mut etageres {
        let b = match glissement {
            Some(Glissement {
                candidat: Element::Meuble(b),
                ..
            }) if b.id == etagere.cle.0 => Some(b),
            _ => p.bibliotheque(etagere.cle.0),
        };
        if let Some(b) = b {
            transform.set_if_neq(place(b));
        }
    }
    if chantiers.is_empty() && vu.as_ref() == Some(p) {
        return;
    }
    *vu = Some(p.clone());

    let mut voulus: HashMap<(u32, u32), Contenu> = p
        .rayons
        .iter()
        .filter_map(|r| {
            let contenu = Contenu {
                meuble: p.bibliotheque(r.meuble)?.clone(),
                livres: p
                    .disposition(r)
                    .into_iter()
                    .map(|(l, x)| (l.clone(), x))
                    .collect(),
            };
            (!contenu.livres.is_empty()).then_some(((r.meuble, r.etagere), contenu))
        })
        .collect();
    chantiers.retain(|cle, (contenu, _)| voulus.get(cle).is_some_and(|v| v.identique(contenu)));
    let mut anciens: HashMap<(u32, u32), Entity> = HashMap::new();
    for (entite, etagere, _) in &etageres {
        match voulus.get(&etagere.cle) {
            None => commandes.entity(entite).despawn(),
            Some(v) if v.identique(&etagere.vu) => {
                voulus.remove(&etagere.cle);
            }
            // L'ancien dessin reste visible jusqu'à l'arrivée du nouveau.
            Some(_) => {
                anciens.insert(etagere.cle, entite);
            }
        }
    }
    for (cle, contenu) in voulus {
        let (_, tache) = chantiers.entry(cle).or_insert_with(|| {
            let copie = contenu.clone();
            let tache = AsyncComputeTaskPool::get().spawn(async move {
                let places = emplacements(&copie.meuble);
                calculer(&copie, &places[cle.1 as usize])
            });
            (contenu.clone(), tache)
        });
        let Some(dessin) = block_on(poll_once(tache)) else {
            continue;
        };
        chantiers.remove(&cle);
        if let Some(ancien) = anciens.get(&cle) {
            commandes.entity(*ancien).despawn();
        }
        let papier = papier.get_or_insert_with(|| {
            matieres.add(StandardMaterial {
                perceptual_roughness: 0.75,
                ..default()
            })
        });
        let dos = matieres.add(StandardMaterial {
            base_color_texture: Some(images.add(dessin.image)),
            perceptual_roughness: 0.6,
            ..default()
        });
        commandes.spawn((
            place(&contenu.meuble),
            Etagere { cle, vu: contenu },
            Visibility::default(),
            children![
                (Mesh3d(formes.add(dessin.dos)), MeshMaterial3d(dos)),
                (
                    Mesh3d(formes.add(dessin.corps)),
                    MeshMaterial3d(papier.clone()),
                ),
            ],
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibliotheque_3d::livres::Critere;

    #[test]
    fn vise_un_livre_de_face_mais_pas_a_travers_le_dos() {
        let mut p = Projet::default();
        for _ in 0..60 {
            p.ajouter_livre(Livre::new(None));
        }
        p.tout_ranger(Critere::Titre);
        let r = &p.rayons[0];
        let (b, e) = (
            p.bibliotheque(r.meuble).unwrap().clone(),
            p.emplacement(r.meuble, r.etagere).unwrap(),
        );
        for (l, x) in p.disposition(r) {
            let (min, max) = volume(&e, l, x);
            let centre = place(&b) * ((Vec3::from(min) + Vec3::from(max)) / 2.0);
            let face = place(&b).rotation * Vec3::Z;
            let oeil = centre + face * 1.5;
            let vu = viser_livre(&p, &Ray3d::new(oeil, Dir3::new(-face).unwrap()));
            assert_eq!(vu.map(|v| v.0), Some(l.id));
            let etagere = viser_etagere(&p, &Ray3d::new(oeil, Dir3::new(-face).unwrap())).unwrap();
            assert_eq!((etagere.0, etagere.1), (r.meuble, r.etagere));
            assert!((etagere.2 - (min[0] + max[0]) / 2.0).abs() < 1e-3);
            let derriere = Ray3d::new(centre - face * 1.5, Dir3::new(face).unwrap());
            assert!(viser_livre(&p, &derriere).is_none());
        }
    }
}
