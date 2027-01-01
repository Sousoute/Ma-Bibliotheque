//! Sauvegarde et restauration de toute la bibliothèque dans un seul fichier ZIP.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    fichiers::{Fichier, nom_sur},
    modele::Projet,
};

const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Manifeste {
    application: String,
    format: u32,
    /// Fichiers déjà absents lors de la sauvegarde.
    absents: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub struct Bilan {
    pub livres: usize,
    pub absents: usize,
    pub taille: u64,
}

/// Une sauvegarde vérifiée, prête à remplacer l'état courant.
#[derive(Debug)]
pub struct Restauration {
    pub projet: Projet,
    pub absents: usize,
}

fn panne(e: impl std::fmt::Display) -> String {
    format!("Sauvegarde illisible ou incomplète. Rien n'a été modifié. ({e})")
}

fn ecriture(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::StorageFull => "Il n'y a plus de place sur le disque.".into(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            "Écriture refusée à cet endroit. Choisissez un autre dossier.".into()
        }
        _ => format!("Écriture impossible. ({e})"),
    }
}

/// Tous les fichiers utiles au projet, relatifs au dossier de données.
fn references(p: &Projet) -> BTreeSet<String> {
    let mut r = BTreeSet::new();
    let s = &p.piece;
    for surface in [&s.sol, &s.plafond].into_iter().chain(&s.murs) {
        r.extend(surface.image.iter().map(|n| format!("images/{n}")));
    }
    for d in &p.decors {
        r.extend(d.image.iter().map(|n| format!("images/{n}")));
        r.extend(d.modele.iter().map(|m| format!("modeles/{m}")));
    }
    for l in &p.livres {
        r.extend(l.couverture.iter().map(|n| format!("couvertures/{n}")));
        r.extend(l.fichiers.iter().map(|f| format!("fichiers/{}", f.chemin)));
    }
    r
}

fn reference_sure(chemin: &str) -> bool {
    match chemin.split_once('/') {
        Some(("images" | "couvertures", nom)) => nom_sur(nom),
        Some(("modeles", reste)) => crate::modeles3d::chemin_sur(reste),
        Some(("fichiers", reste)) => Fichier {
            chemin: reste.into(),
        }
        .sur(),
        _ => false,
    }
}

/// Écrit la sauvegarde à côté de `cible`, la relit, puis la met en place. En
/// cas d'échec, une sauvegarde précédente au même endroit reste intacte.
pub fn sauvegarder(projet: &Projet, donnees: &Path, cible: &Path) -> Result<Bilan, String> {
    let parent = cible.parent().ok_or("Destination invalide.")?;
    let mut temporaire = tempfile::NamedTempFile::new_in(parent).map_err(ecriture)?;
    let references = references(projet);
    let (presents, absents): (Vec<_>, Vec<_>) = references
        .iter()
        .cloned()
        .partition(|r| donnees.join(r).is_file());
    {
        let mut z = ZipWriter::new(io::BufWriter::new(temporaire.as_file_mut()));
        let zip = |e: zip::result::ZipError| match e {
            zip::result::ZipError::Io(e) => ecriture(e),
            e => format!("Écriture impossible. ({e})"),
        };
        let texte = SimpleFileOptions::default();
        // Images, PDF et EPUB sont déjà compressés.
        let brut = texte
            .compression_method(CompressionMethod::Stored)
            .large_file(true);
        let manifeste = Manifeste {
            application: "bibliotheque-3d".into(),
            format: FORMAT,
            absents: absents.clone(),
        };
        for (nom, json) in [
            ("manifeste.json", serde_json::to_vec(&manifeste)),
            ("projet.json", serde_json::to_vec(projet)),
        ] {
            z.start_file(nom, texte).map_err(zip)?;
            z.write_all(&json.map_err(|e| e.to_string())?)
                .map_err(ecriture)?;
        }
        for r in &presents {
            z.start_file(r.as_str(), brut).map_err(zip)?;
            let mut f = fs::File::open(donnees.join(r)).map_err(ecriture)?;
            io::copy(&mut f, &mut z).map_err(ecriture)?;
        }
        z.finish().map_err(zip)?.flush().map_err(ecriture)?;
    }
    temporaire.as_file().sync_all().map_err(ecriture)?;
    let (relu, _) = verifier(temporaire.path())?;
    if relu != *projet {
        return Err("La sauvegarde relue diffère de l'original. Elle n'a pas été gardée.".into());
    }
    let taille = temporaire.as_file().metadata().map_err(ecriture)?.len();
    // Le fichier temporaire n'est lisible que par son auteur ; la sauvegarde
    // suit les droits habituels, pour pouvoir être copiée ailleurs.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = temporaire
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o644));
    }
    temporaire.persist(cible).map_err(|e| ecriture(e.error))?;
    Ok(Bilan {
        livres: projet.livres.len(),
        absents: absents.len(),
        taille,
    })
}

/// Lit toute l'archive, dont les sommes de contrôle, sans rien écrire.
fn verifier(chemin: &Path) -> Result<(Projet, Vec<String>), String> {
    let f = fs::File::open(chemin).map_err(panne)?;
    let mut z = ZipArchive::new(io::BufReader::new(f))
        .map_err(|_| "Ce fichier n'est pas une sauvegarde de Ma Bibliothèque.".to_string())?;
    let mut json = |nom: &str| -> Result<Vec<u8>, String> {
        let entree = z
            .by_name(nom)
            .map_err(|_| "Ce fichier n'est pas une sauvegarde de Ma Bibliothèque.".to_string())?;
        let mut o = Vec::new();
        entree.take(200 << 20).read_to_end(&mut o).map_err(panne)?;
        Ok(o)
    };
    let manifeste: Manifeste = serde_json::from_slice(&json("manifeste.json")?).map_err(panne)?;
    if manifeste.application != "bibliotheque-3d" {
        return Err("Ce fichier n'est pas une sauvegarde de Ma Bibliothèque.".into());
    }
    if manifeste.format > FORMAT {
        return Err("Cette sauvegarde vient d'une version plus récente de l'application.".into());
    }
    let projet: Projet = serde_json::from_slice(&json("projet.json")?).map_err(panne)?;
    projet.verifier().map_err(panne)?;
    for r in references(&projet) {
        if !reference_sure(&r) {
            return Err(panne("nom de fichier interdit"));
        }
        if manifeste.absents.contains(&r) {
            continue;
        }
        let mut entree = z.by_name(&r).map_err(|_| panne(format!("il manque {r}")))?;
        io::copy(&mut entree, &mut io::sink()).map_err(panne)?;
    }
    Ok((projet, manifeste.absents))
}

/// Vérifie la sauvegarde, puis copie ses fichiers dans les données, sans en
/// remplacer aucun : l'état courant reste donc entièrement utilisable.
pub fn lire(archive: &Path, donnees: &Path) -> Result<Restauration, String> {
    let (mut projet, absents) = verifier(archive)?;
    let f = fs::File::open(archive).map_err(panne)?;
    let mut z = ZipArchive::new(io::BufReader::new(f)).map_err(panne)?;
    let mut renommes: BTreeMap<String, String> = BTreeMap::new();
    for r in references(&projet) {
        if absents.contains(&r) {
            continue;
        }
        let mut cible = donnees.join(&r);
        let parent = cible.parent().expect("référence vérifiée").to_owned();
        fs::create_dir_all(&parent).map_err(ecriture)?;
        let mut copie = tempfile::NamedTempFile::new_in(&parent).map_err(ecriture)?;
        io::copy(&mut z.by_name(&r).map_err(panne)?, &mut copie).map_err(ecriture)?;
        if cible.exists() {
            if fs::read(&cible).map_err(ecriture)? == fs::read(copie.path()).map_err(ecriture)? {
                continue;
            }
            // Même nom, autre contenu : on garde les deux.
            let (dossier, nom) = r.rsplit_once('/').expect("référence vérifiée");
            let libre = (2..)
                .map(|i| format!("{i}-{nom}"))
                .find(|n| !parent.join(n).exists())
                .expect("suite infinie");
            cible = parent.join(&libre);
            renommes.insert(r.clone(), format!("{dossier}/{libre}"));
        }
        copie.persist(&cible).map_err(|e| ecriture(e.error))?;
    }
    if !renommes.is_empty() {
        let remplacer = |dossier: &str, nom: &mut String| {
            if let Some(n) = renommes.get(&format!("{dossier}/{nom}")) {
                *nom = n[dossier.len() + 1..].into();
            }
        };
        let s = &mut projet.piece;
        for surface in [&mut s.sol, &mut s.plafond].into_iter().chain(&mut s.murs) {
            if let Some(n) = &mut surface.image {
                remplacer("images", n);
            }
        }
        for d in &mut projet.decors {
            if let Some(n) = &mut d.image {
                remplacer("images", n);
            }
            if let Some(m) = &mut d.modele {
                remplacer("modeles", m);
            }
        }
        for l in &mut projet.livres {
            let l = std::sync::Arc::make_mut(l);
            if let Some(n) = &mut l.couverture {
                remplacer("couvertures", n);
            }
            for f in &mut l.fichiers {
                remplacer("fichiers", &mut f.chemin);
            }
        }
    }
    Ok(Restauration {
        projet,
        absents: absents.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        decors::{Decor, Objet},
        livres::{Critere, Livre},
    };

    fn donnees(dossier: &Path, contenu: &[u8]) -> Projet {
        for r in [
            "images/mur.png",
            "couvertures/1.png",
            "fichiers/abc/Livre.pdf",
            "modeles/def/Vase.glb",
        ] {
            let c = dossier.join(r);
            fs::create_dir_all(c.parent().unwrap()).unwrap();
            fs::write(c, contenu).unwrap();
        }
        let mut p = Projet::default();
        p.piece.murs[0].image = Some("mur.png".into());
        p.ajouter_livre(Livre {
            titre: "Un".into(),
            couverture: Some("1.png".into()),
            fichiers: vec![Fichier {
                chemin: "abc/Livre.pdf".into(),
            }],
            ..Livre::new(None)
        });
        p.tout_ranger(Critere::Titre);
        let mut d = Decor::new(Objet::Modele);
        d.modele = Some("def/Vase.glb".into());
        p.ajouter_decor(d).unwrap();
        p
    }

    #[test]
    fn aller_retour_vers_un_ordinateur_vide() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let p = donnees(a.path(), b"contenu");
        let zip = a.path().join("s.zip");
        let bilan = sauvegarder(&p, a.path(), &zip).unwrap();
        assert_eq!((bilan.livres, bilan.absents), (1, 0));
        let r = lire(&zip, b.path()).unwrap();
        assert_eq!((&r.projet, r.absents), (&p, 0));
        assert_eq!(
            fs::read(b.path().join("fichiers/abc/Livre.pdf")).unwrap(),
            b"contenu"
        );
    }

    #[test]
    fn restaurer_ne_remplace_aucun_fichier() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let p = donnees(a.path(), b"ancien");
        let zip = a.path().join("s.zip");
        sauvegarder(&p, a.path(), &zip).unwrap();
        donnees(b.path(), b"courant");
        let r = lire(&zip, b.path()).unwrap();
        assert_eq!(
            fs::read(b.path().join("couvertures/1.png")).unwrap(),
            b"courant"
        );
        let l = &r.projet.livres[0];
        let nom = l.couverture.as_ref().unwrap();
        assert_eq!(
            fs::read(b.path().join("couvertures").join(nom)).unwrap(),
            b"ancien"
        );
        let f = &l.fichiers[0];
        assert!(f.sur());
        assert_eq!(
            fs::read(b.path().join("fichiers").join(&f.chemin)).unwrap(),
            b"ancien"
        );
    }

    #[test]
    fn un_fichier_deja_perdu_n_empeche_ni_sauvegarde_ni_restauration() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let p = donnees(a.path(), b"x");
        fs::remove_file(a.path().join("couvertures/1.png")).unwrap();
        let zip = a.path().join("s.zip");
        assert_eq!(sauvegarder(&p, a.path(), &zip).unwrap().absents, 1);
        assert_eq!(lire(&zip, b.path()).unwrap().absents, 1);
    }

    #[test]
    fn toute_archive_tronquee_ou_alteree_est_refusee_sans_rien_ecrire() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let p = donnees(a.path(), b"contenu reconnaissable");
        let zip = a.path().join("s.zip");
        sauvegarder(&p, a.path(), &zip).unwrap();
        let bon = fs::read(&zip).unwrap();
        let essai = a.path().join("e.zip");
        for n in [0, 10, bon.len() / 2, bon.len() - 1] {
            fs::write(&essai, &bon[..n]).unwrap();
            assert!(lire(&essai, b.path()).is_err(), "{n}");
        }
        let mut altere = bon.clone();
        let i = bon.windows(8).position(|w| w == b"reconnai").unwrap();
        altere[i] ^= 1;
        fs::write(&essai, &altere).unwrap();
        assert!(lire(&essai, b.path()).is_err());
        assert_eq!(fs::read_dir(b.path()).unwrap().count(), 0);
    }

    #[test]
    fn une_sauvegarde_piegee_est_refusee() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        for mauvais in ["../../x.png", "/etc/passwd", ".cache"] {
            let mut p = Projet::default();
            p.piece.sol.image = Some(mauvais.into());
            let zip = a.path().join("s.zip");
            let _ = fs::remove_file(&zip);
            // La relecture refuse déjà de la produire.
            assert!(sauvegarder(&p, a.path(), &zip).is_err());
            assert!(!zip.exists());
        }
        let mut z = ZipWriter::new(fs::File::create(a.path().join("autre.zip")).unwrap());
        z.start_file("a.txt", SimpleFileOptions::default()).unwrap();
        z.finish().unwrap();
        let e = lire(&a.path().join("autre.zip"), b.path()).unwrap_err();
        assert!(e.contains("n'est pas une sauvegarde"));
    }

    #[test]
    fn un_echec_laisse_la_sauvegarde_precedente() {
        let a = tempfile::tempdir().unwrap();
        let p = donnees(a.path(), b"x");
        let zip = a.path().join("s.zip");
        sauvegarder(&p, a.path(), &zip).unwrap();
        let avant = fs::read(&zip).unwrap();
        let mut casse = p.clone();
        casse.piece.sol.image = Some("../x".into());
        assert!(sauvegarder(&casse, a.path(), &zip).is_err());
        assert_eq!(fs::read(&zip).unwrap(), avant);
        assert!(sauvegarder(&p, a.path(), Path::new("/absent/s.zip")).is_err());
    }
}
