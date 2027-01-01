//! Modèles glTF et GLB apportés par l'utilisateur : contrôle, copie, lecture.

use std::{
    fs,
    io::Write,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use gltf::{buffer, image as images, mesh::Mode};

use crate::fichiers::nom_sur;

const TAILLE_MAX: u64 = 50 << 20;
const TRIANGLES_MAX: usize = 1_500_000;
const COTE_TEXTURE: u32 = 2048;

#[derive(Clone, Debug, Default)]
pub struct Partie {
    pub points: Vec<[f32; 3]>,
    pub normales: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Couleur linéaire, opacité comprise.
    pub couleur: [f32; 4],
    pub texture: Option<usize>,
    pub metal: f32,
    pub rugosite: f32,
    pub lumiere: [f32; 3],
    pub transparent: bool,
    pub deux_faces: bool,
}

/// Ramené à une boîte de 1 × 1 × 1, posée sur le sol et centrée.
#[derive(Clone, Debug)]
pub struct Modele {
    pub parties: Vec<Partie>,
    /// RGBA, largeur, hauteur.
    pub textures: Vec<(Vec<u8>, u32, u32)>,
    /// Mesures d'origine, dans l'unité du fichier.
    pub mesures: [f32; 3],
}

pub fn chemin_sur(chemin: &str) -> bool {
    let morceaux: Vec<&str> = chemin.split('/').collect();
    morceaux.len() == 2
        && morceaux.iter().all(|m| nom_sur(m))
        && (chemin.ends_with(".glb") || chemin.ends_with(".gltf"))
}

/// Un `.gltf` renvoie souvent à des fichiers voisins : on les y inclut.
fn reunir(json: &[u8], dossier: &Path) -> Result<Vec<u8>, String> {
    let mut v: serde_json::Value =
        serde_json::from_slice(json).map_err(|_| "ce fichier glTF est abîmé".to_string())?;
    let mut total = json.len() as u64;
    for (liste, genre) in [("buffers", "application/octet-stream"), ("images", "")] {
        for e in v
            .get_mut(liste)
            .and_then(|l| l.as_array_mut())
            .into_iter()
            .flatten()
        {
            let Some(uri) = e
                .get("uri")
                .and_then(|u| u.as_str())
                .filter(|u| !u.starts_with("data:"))
            else {
                continue;
            };
            let nom = crate::fichiers::sans_pourcents(uri);
            let chemin = Path::new(&nom);
            let simple = chemin.components().all(|c| {
                matches!(
                    c,
                    std::path::Component::Normal(_) | std::path::Component::CurDir
                )
            });
            if !simple {
                return Err("il renvoie à un fichier situé ailleurs".into());
            }
            let chemin = dossier.join(chemin);
            total += fs::metadata(&chemin).map(|m| m.len()).unwrap_or(0);
            if total > TAILLE_MAX {
                return Err("il dépasse 50 Mo avec ses images".into());
            }
            let octets =
                fs::read(&chemin).map_err(|_| format!("il manque le fichier voisin « {nom} »"))?;
            let genre = match (genre, octets.first()) {
                ("", Some(0x89)) => "image/png",
                ("", _) => "image/jpeg",
                (g, _) => g,
            };
            e["uri"] = format!("data:{genre};base64,{}", STANDARD.encode(octets)).into();
        }
    }
    serde_json::to_vec(&v).map_err(|e| e.to_string())
}

fn lire(octets: &[u8]) -> Result<Modele, String> {
    let (doc, tampons, pixels) = gltf::import_slice(octets).map_err(|e| {
        let t = e.to_string();
        if t.contains("extension") || t.contains("Unsupported") {
            "il utilise une compression non prise en charge (réexportez-le sans Draco ni KTX)"
                .to_string()
        } else {
            format!("ce modèle est abîmé ou incomplet ({t})")
        }
    })?;
    let mut m = Modele {
        parties: Vec::new(),
        textures: pixels.into_iter().map(texture).collect::<Result<_, _>>()?,
        mesures: [0.0; 3],
    };
    let scene = doc
        .default_scene()
        .or_else(|| doc.scenes().next())
        .ok_or("il est vide")?;
    let mut triangles = 0;
    for noeud in scene.nodes() {
        parcourir(
            &noeud,
            IDENTITE,
            &tampons,
            &mut m.parties,
            &mut triangles,
            0,
        )?;
    }
    normaliser(&mut m)?;
    Ok(m)
}

type Matrice = [[f32; 4]; 4];
const IDENTITE: Matrice = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Matrices rangées par colonnes, comme dans glTF.
fn produit(a: &Matrice, b: &Matrice) -> Matrice {
    std::array::from_fn(|c| std::array::from_fn(|l| (0..4).map(|k| a[k][l] * b[c][k]).sum()))
}

fn appliquer(m: &Matrice, p: [f32; 3], w: f32) -> [f32; 3] {
    std::array::from_fn(|l| m[0][l] * p[0] + m[1][l] * p[1] + m[2][l] * p[2] + m[3][l] * w)
}

fn croix(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unitaire(v: [f32; 3]) -> [f32; 3] {
    let n = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    if n > 1e-12 && n.is_finite() {
        v.map(|c| c / n)
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn parcourir(
    noeud: &gltf::Node,
    parent: Matrice,
    tampons: &[buffer::Data],
    parties: &mut Vec<Partie>,
    triangles: &mut usize,
    niveau: usize,
) -> Result<(), String> {
    if niveau > 200 {
        return Err("sa structure est trop profonde".into());
    }
    let m = produit(&parent, &noeud.transform().matrix());
    // Les normales suivent la matrice des cofacteurs, même si l'objet est
    // étiré ou retourné en miroir.
    let axe = |c: usize| [m[c][0], m[c][1], m[c][2]];
    let cofacteurs = [
        croix(axe(1), axe(2)),
        croix(axe(2), axe(0)),
        croix(axe(0), axe(1)),
    ];
    let c0 = cofacteurs[0];
    let miroir = axe(0).iter().zip(c0).map(|(a, b)| a * b).sum::<f32>() < 0.0;
    for p in noeud.mesh().iter().flat_map(|m| m.primitives()) {
        if p.mode() != Mode::Triangles {
            continue;
        }
        let lecteur = p.reader(|b| tampons.get(b.index()).map(|d| &d.0[..]));
        let Some(points) = lecteur.read_positions() else {
            continue;
        };
        let points: Vec<[f32; 3]> = points.map(|q| appliquer(&m, q, 1.0)).collect();
        let n = points.len() as u32;
        let mut indices: Vec<u32> = match lecteur.read_indices() {
            Some(i) => i.into_u32().collect(),
            None => (0..n).collect(),
        };
        indices.truncate(indices.len() / 3 * 3);
        if indices.iter().any(|i| *i >= n) || points.iter().flatten().any(|c| !c.is_finite()) {
            return Err("ce modèle est abîmé".into());
        }
        *triangles += indices.len() / 3;
        if *triangles > TRIANGLES_MAX {
            return Err("il est trop détaillé (plus de 1,5 million de triangles)".into());
        }
        if miroir {
            indices
                .as_chunks_mut::<3>()
                .0
                .iter_mut()
                .for_each(|t| t.swap(1, 2));
        }
        let normales = match lecteur.read_normals() {
            Some(l) if l.len() == points.len() => l
                .map(|v| {
                    let v: [f32; 3] = std::array::from_fn(|i| {
                        (0..3).map(|k| cofacteurs[k][i] * v[k]).sum::<f32>()
                    });
                    unitaire(if miroir { v.map(|c| -c) } else { v })
                })
                .collect(),
            _ => {
                let mut normales = vec![[0.0_f32; 3]; points.len()];
                for t in indices.as_chunks::<3>().0 {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|i| points[i as usize]);
                    let cote = |p: [f32; 3]| [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
                    let f = croix(cote(b), cote(c));
                    for i in t {
                        normales[*i as usize]
                            .iter_mut()
                            .zip(f)
                            .for_each(|(s, c)| *s += c);
                    }
                }
                normales.into_iter().map(unitaire).collect()
            }
        };
        let matiere = p.material();
        let pbr = matiere.pbr_metallic_roughness();
        let carte = pbr.base_color_texture();
        let uv = carte
            .as_ref()
            .and_then(|t| lecteur.read_tex_coords(t.tex_coord()))
            .map(|u| u.into_f32().collect::<Vec<_>>())
            .filter(|u| u.len() == points.len())
            .unwrap_or_else(|| vec![[0.0; 2]; points.len()]);
        parties.push(Partie {
            points,
            normales,
            uv,
            indices,
            couleur: pbr.base_color_factor(),
            texture: carte.map(|t| t.texture().source().index()),
            metal: pbr.metallic_factor(),
            rugosite: pbr.roughness_factor(),
            lumiere: matiere.emissive_factor(),
            transparent: matiere.alpha_mode() == gltf::material::AlphaMode::Blend,
            deux_faces: matiere.double_sided(),
        });
    }
    for enfant in noeud.children() {
        parcourir(&enfant, m, tampons, parties, triangles, niveau + 1)?;
    }
    Ok(())
}

fn texture(d: images::Data) -> Result<(Vec<u8>, u32, u32), String> {
    use images::Format::*;
    let (l, h) = (d.width, d.height);
    let p = d.pixels;
    let rgba: Vec<u8> = match d.format {
        R8 => p.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        R8G8 => p
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        R8G8B8 => p
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        R8G8B8A8 => p,
        R16 => p
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[1], c[1], c[1], 255])
            .collect(),
        R16G16 => p
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|c| [c[1], c[1], c[1], c[3]])
            .collect(),
        R16G16B16 => p
            .as_chunks::<6>()
            .0
            .iter()
            .flat_map(|c| [c[1], c[3], c[5], 255])
            .collect(),
        R16G16B16A16 => p
            .as_chunks::<8>()
            .0
            .iter()
            .flat_map(|c| [c[1], c[3], c[5], c[7]])
            .collect(),
        _ => return Err("ses images ont un format non pris en charge".into()),
    };
    let image = image::RgbaImage::from_raw(l, h, rgba).ok_or("une de ses images est abîmée")?;
    if l.max(h) <= COTE_TEXTURE {
        return Ok((image.into_raw(), l, h));
    }
    let image = image::DynamicImage::from(image)
        .thumbnail(COTE_TEXTURE, COTE_TEXTURE)
        .into_rgba8();
    let (l, h) = image.dimensions();
    Ok((image.into_raw(), l, h))
}

fn normaliser(m: &mut Modele) -> Result<(), String> {
    let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in m.parties.iter().flat_map(|p| &p.points) {
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    let t: [f32; 3] = std::array::from_fn(|i| max[i] - min[i]);
    let grand = t.iter().copied().fold(0.0, f32::max);
    if m.parties.is_empty() || !(grand > 1e-9 && grand.is_finite()) {
        return Err("il ne contient aucune surface à afficher".into());
    }
    // Un objet plat garde une épaisseur, pour ne jamais diviser par zéro.
    let t = t.map(|c| c.max(grand * 0.01));
    for p in &mut m.parties {
        for q in &mut p.points {
            q[0] = (q[0] - (min[0] + max[0]) / 2.0) / t[0];
            q[1] = (q[1] - min[1]) / t[1];
            q[2] = (q[2] - (min[2] + max[2]) / 2.0) / t[2];
        }
        for n in &mut p.normales {
            *n = unitaire(std::array::from_fn(|i| n[i] * t[i]));
        }
    }
    m.mesures = t;
    Ok(())
}

fn lire_protege(octets: &[u8]) -> Result<Modele, String> {
    catch_unwind(AssertUnwindSafe(|| lire(octets)))
        .unwrap_or_else(|_| Err("ce modèle est abîmé".into()))
}

pub fn charger(chemin: &Path) -> Result<Modele, String> {
    lire_protege(&fs::read(chemin).map_err(|e| e.to_string())?)
}

/// Mesures plausibles dans une pièce : certains fichiers sont en
/// millimètres, d'autres sans unité.
pub fn mesures_en_metres(t: [f32; 3]) -> [f32; 3] {
    let grand = t.iter().copied().fold(0.0, f32::max);
    let k = if (0.05..=2.5).contains(&grand) {
        1.0
    } else {
        1.0 / grand
    };
    t.map(|c| (c * k).max(0.01))
}

/// Contrôle un modèle et le copie dans `dossier`. Renvoie son chemin relatif
/// et ses mesures en mètres.
pub fn importer(source: &Path, dossier: &Path) -> Result<(String, [f32; 3]), String> {
    let illisible = |e: std::io::Error| format!("fichier illisible ({e})");
    if fs::metadata(source).map_err(illisible)?.len() > TAILLE_MAX {
        return Err("il dépasse 50 Mo".into());
    }
    let brut = fs::read(source).map_err(illisible)?;
    let (octets, extension) = if brut.starts_with(b"glTF") {
        (brut, "glb")
    } else if brut.iter().find(|o| !o.is_ascii_whitespace()) == Some(&b'{') {
        (
            reunir(&brut, source.parent().unwrap_or(Path::new(".")))?,
            "gltf",
        )
    } else {
        return Err("ce n'est pas un modèle glTF ou GLB".into());
    };
    let m = lire_protege(&octets)?;
    let empreinte = octets.iter().fold(0xCBF2_9CE4_8422_2325_u64, |h, o| {
        (h ^ *o as u64).wrapping_mul(0x0000_0100_0000_01B3)
    });
    let sous_dossier = format!("{empreinte:016x}{:x}", octets.len());
    let base: String = source
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
        .take(50)
        .collect();
    let base = if base.trim().is_empty() {
        "Modèle"
    } else {
        base.trim()
    };
    let relatif = format!("{sous_dossier}/{base}.{extension}");
    let cible = dossier.join(&relatif);
    let ecriture = |e: std::io::Error| format!("copie impossible ({e})");
    let parent = dossier.join(&sous_dossier);
    fs::create_dir_all(&parent).map_err(ecriture)?;
    if !cible.exists() {
        let mut t = tempfile::NamedTempFile::new_in(&parent).map_err(ecriture)?;
        t.write_all(&octets).map_err(ecriture)?;
        t.persist(&cible).map_err(|e| ecriture(e.error))?;
    }
    Ok((relatif, mesures_en_metres(m.mesures)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un triangle de 2 × 1 unités, avec son tampon dans un fichier voisin.
    fn ecrire(dossier: &Path, uri: &str, echelle: f32) -> std::path::PathBuf {
        let mut tampon = Vec::new();
        for v in [0.0_f32, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
            tampon.extend(v.to_le_bytes());
        }
        for i in [0_u16, 1, 2] {
            tampon.extend(i.to_le_bytes());
        }
        fs::write(dossier.join("points voisins.bin"), &tampon).unwrap();
        let f = dossier.join("tri.gltf");
        fs::write(
            &f,
            format!(
                r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
                "nodes":[{{"mesh":0,"scale":[{echelle},{echelle},-{echelle}]}}],
                "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],
                "buffers":[{{"uri":"{uri}","byteLength":42}}],
                "bufferViews":[{{"buffer":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":6}}],
                "accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[2,1,0]}},
                {{"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}}]}}"#
            ),
        )
        .unwrap();
        f
    }

    #[test]
    fn importe_un_gltf_et_ses_fichiers_voisins() {
        let d = tempfile::tempdir().unwrap();
        let f = ecrire(d.path(), "points%20voisins.bin", 1.0);
        let arrivee = d.path().join("modeles");
        let (chemin, t) = importer(&f, &arrivee).unwrap();
        assert!(chemin_sur(&chemin), "{chemin}");
        assert_eq!((t[0], t[1]), (2.0, 1.0));
        // La copie se suffit à elle-même.
        fs::remove_file(d.path().join("points voisins.bin")).unwrap();
        let m = charger(&arrivee.join(&chemin)).unwrap();
        let p = &m.parties[0];
        assert!(
            p.points
                .iter()
                .flatten()
                .all(|c| (-0.51..=1.01).contains(c))
        );
        // Retourné en miroir : la face et la normale restent d'accord.
        let [a, b, c] = [0, 1, 2].map(|i| p.points[p.indices[i] as usize]);
        let cote = |q: [f32; 3]| [q[0] - a[0], q[1] - a[1], q[2] - a[2]];
        let f = croix(cote(b), cote(c));
        assert!(f[2] * p.normales[0][2] > 0.0);
    }

    #[test]
    fn ramene_les_mesures_absurdes() {
        assert_eq!(mesures_en_metres([0.5, 1.8, 0.4]), [0.5, 1.8, 0.4]);
        assert_eq!(mesures_en_metres([500.0, 1000.0, 250.0]), [0.5, 1.0, 0.25]);
        assert_eq!(mesures_en_metres([0.001, 0.001, 0.001])[1], 1.0);
    }

    #[test]
    fn refuse_avec_une_explication() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("modeles");
        let erreur = |f: &Path| importer(f, &a).unwrap_err();
        assert!(erreur(&ecrire(d.path(), "absent.bin", 1.0)).contains("absent.bin"));
        assert!(erreur(&ecrire(d.path(), "../secret.bin", 1.0)).contains("ailleurs"));
        assert!(erreur(&ecrire(d.path(), "/etc/passwd", 1.0)).contains("ailleurs"));
        assert!(erreur(&ecrire(d.path(), "points%20voisins.bin", 0.0)).contains("aucune surface"));
        let f = d.path().join("x.glb");
        for octets in [
            b"".as_slice(),
            b"glTF",
            b"glTF\x02\0\0\0\xff\xff\xff\x7f",
            b"{}",
            b"{",
            b"PK",
        ] {
            fs::write(&f, octets).unwrap();
            assert!(importer(&f, &a).is_err(), "{octets:?}");
        }
        assert!(!a.exists(), "aucune copie d'un modèle refusé");
    }
}
