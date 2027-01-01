//! Enregistrement local : une base SQLite et un dossier d'images.

use std::{
    fmt, fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, OptionalExtension};

use crate::{
    modele::{Couleur, Projet},
    tranches::dominante,
};

/// 1 : pièce et meubles. 2 : livres ; les données de la version 1 se lisent
/// telles quelles, mais l'application 0.1 perdrait les livres en les ouvrant.
/// 3 : fichiers rattachés, et état précédant une restauration.
/// 4 : décor et éclairage.
const VERSION: i64 = 4;
const PRECEDENT: &str =
    "CREATE TABLE precedent (id INTEGER PRIMARY KEY CHECK (id = 1), contenu TEXT NOT NULL);";
const COTE_IMAGE_MAX: u32 = 2048;

#[derive(Debug)]
pub enum Erreur {
    DejaOuverte,
    VersionFuture,
    Illisible(String),
    Acces(String),
    Image(String),
}

impl fmt::Display for Erreur {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::DejaOuverte => {
                write!(f, "L'application est déjà ouverte dans une autre fenêtre.")
            }
            Self::VersionFuture => write!(
                f,
                "Ces données viennent d'une version plus récente de l'application. \
                 Utilisez cette version plus récente ; rien n'a été modifié."
            ),
            Self::Illisible(d) => {
                write!(
                    f,
                    "Les données enregistrées sont illisibles. Rien n'a été modifié. ({d})"
                )
            }
            Self::Acces(d) => write!(f, "Accès impossible aux données. ({d})"),
            Self::Image(d) => write!(f, "Cette image ne peut pas être utilisée. ({d})"),
        }
    }
}

impl From<rusqlite::Error> for Erreur {
    fn from(e: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode::*;
        match e.sqlite_error_code() {
            Some(DatabaseBusy | DatabaseLocked) => Self::DejaOuverte,
            Some(DatabaseCorrupt | NotADatabase) => Self::Illisible(e.to_string()),
            _ => Self::Acces(e.to_string()),
        }
    }
}

pub struct Stockage {
    base: Connection,
    dossier: PathBuf,
}

/// `~/.local/share/bibliotheque-3d`, ou son équivalent XDG.
pub fn dossier_par_defaut() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::home_dir().map(|h| h.join(".local/share")))
        .map(|p| p.join("bibliotheque-3d"))
}

impl Stockage {
    pub fn ouvrir(dossier: &Path) -> Result<Self, Erreur> {
        fs::create_dir_all(dossier.join("images")).map_err(|e| Erreur::Acces(e.to_string()))?;
        let base = Connection::open(dossier.join("bibliotheque.sqlite"))?;
        base.busy_timeout(std::time::Duration::from_millis(300))?;
        // Le verrou exclusif empêche deux fenêtres de s'écraser l'une l'autre.
        base.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
        base.execute_batch("BEGIN EXCLUSIVE; COMMIT;")?;
        let version: i64 = base.pragma_query_value(None, "user_version", |l| l.get(0))?;
        if version > VERSION {
            return Err(Erreur::VersionFuture);
        }
        if version == 0 {
            base.execute_batch(&format!(
                "BEGIN EXCLUSIVE;
                 CREATE TABLE projet (id INTEGER PRIMARY KEY CHECK (id = 1), contenu TEXT NOT NULL);
                 {PRECEDENT}
                 PRAGMA user_version = {VERSION};
                 COMMIT;"
            ))?;
        } else if version < VERSION {
            let precedent = if version < 3 { PRECEDENT } else { "" };
            base.execute_batch(&format!(
                "BEGIN EXCLUSIVE;
                 {precedent}
                 PRAGMA user_version = {VERSION};
                 COMMIT;"
            ))?;
        }
        fs::create_dir_all(dossier.join("couvertures"))
            .map_err(|e| Erreur::Acces(e.to_string()))?;
        Ok(Self {
            base,
            dossier: dossier.to_owned(),
        })
    }

    /// Le projet enregistré, ou `None` au premier lancement.
    pub fn charger(&self) -> Result<Option<Projet>, Erreur> {
        let texte: Option<String> = self
            .base
            .query_row("SELECT contenu FROM projet WHERE id = 1", [], |l| l.get(0))
            .optional()?;
        texte
            .map(|t| serde_json::from_str(&t).map_err(|e| Erreur::Illisible(e.to_string())))
            .transpose()
    }

    pub fn enregistrer(&self, projet: &Projet) -> Result<(), Erreur> {
        let texte = serde_json::to_string(projet).map_err(|e| Erreur::Acces(e.to_string()))?;
        self.base.execute(
            "INSERT INTO projet (id, contenu) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET contenu = excluded.contenu",
            [texte],
        )?;
        Ok(())
    }

    /// Garde l'état courant avant une restauration, même après fermeture.
    pub fn garder_precedent(&self, projet: &Projet) -> Result<(), Erreur> {
        let texte = serde_json::to_string(projet).map_err(|e| Erreur::Acces(e.to_string()))?;
        self.base.execute(
            "INSERT INTO precedent (id, contenu) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET contenu = excluded.contenu",
            [texte],
        )?;
        Ok(())
    }

    pub fn precedent(&self) -> Option<Projet> {
        let texte: String = self
            .base
            .query_row("SELECT contenu FROM precedent WHERE id = 1", [], |l| {
                l.get(0)
            })
            .ok()?;
        serde_json::from_str(&texte).ok()
    }

    pub fn dossier(&self) -> &Path {
        &self.dossier
    }

    /// Les réglages propres à cet ordinateur, hors de la bibliothèque.
    pub fn qualite_legere(&self) -> bool {
        self.dossier.join("qualite-legere").exists()
    }

    pub fn regler_qualite(&self, legere: bool) -> Result<(), Erreur> {
        let marque = self.dossier.join("qualite-legere");
        match legere {
            true => fs::write(marque, ""),
            false if marque.exists() => fs::remove_file(marque),
            false => Ok(()),
        }
        .map_err(|e| Erreur::Acces(e.to_string()))
    }

    pub fn dossier_couvertures(&self) -> PathBuf {
        self.dossier.join("couvertures")
    }

    pub fn dossier_modeles(&self) -> PathBuf {
        self.dossier.join("modeles")
    }

    pub fn dossier_images(&self) -> PathBuf {
        self.dossier.join("images")
    }
}

/// Copie une image dans les données de l'application, réduite si besoin.
/// Renvoie son nom de fichier. Peut s'exécuter hors du fil d'affichage.
pub fn importer_image(source: &Path, dossier_images: &Path) -> Result<String, Erreur> {
    let erreur = |e: &dyn fmt::Display| Erreur::Image(e.to_string());
    let mut image = image::ImageReader::open(source)
        .and_then(|l| l.with_guessed_format())
        .map_err(|e| erreur(&e))?
        .decode()
        .map_err(|e| erreur(&e))?;
    if image.width().max(image.height()) > COTE_IMAGE_MAX {
        image = image.resize(
            COTE_IMAGE_MAX,
            COTE_IMAGE_MAX,
            image::imageops::FilterType::Triangle,
        );
    }
    let instant = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let nom = format!("{}.png", instant.as_nanos());
    image
        .to_rgb8()
        .save(dossier_images.join(&nom))
        .map_err(|e| erreur(&e))?;
    Ok(nom)
}

/// Enregistre une couverture téléchargée ; renvoie son nom de fichier et sa
/// couleur dominante.
pub fn enregistrer_couverture(
    octets: &[u8],
    isbn: &str,
    dossier: &Path,
) -> Result<(String, Option<Couleur>), Erreur> {
    let erreur = |e: &dyn fmt::Display| Erreur::Image(e.to_string());
    let image = image::load_from_memory(octets).map_err(|e| erreur(&e))?;
    if image.width() < 30 || image.height() < 30 {
        return Err(Erreur::Image("image vide".into()));
    }
    let image = image.thumbnail(900, 900).to_rgb8();
    let nom = format!("{isbn}.png");
    image.save(dossier.join(&nom)).map_err(|e| erreur(&e))?;
    Ok((nom, dominante(image.pixels().map(|p| p.0))))
}

/// Couleur dominante d'une image déjà importée.
pub fn couleur_image(chemin: &Path) -> Option<Couleur> {
    let image = image::open(chemin).ok()?.thumbnail(200, 200).to_rgb8();
    dominante(image.pixels().map(|p| p.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modele::Style;

    #[test]
    fn aller_retour() {
        let d = tempfile::tempdir().unwrap();
        let mut p = Projet::default();
        {
            let s = Stockage::ouvrir(d.path()).unwrap();
            assert!(s.charger().unwrap().is_none());
            p.ajouter(Style::Vitrine).unwrap();
            s.enregistrer(&p).unwrap();
            s.enregistrer(&p).unwrap();
        }
        assert_eq!(
            Stockage::ouvrir(d.path()).unwrap().charger().unwrap(),
            Some(p)
        );
    }

    #[test]
    fn les_donnees_de_la_version_1_s_ouvrent_sans_perte() {
        let d = tempfile::tempdir().unwrap();
        let p = Projet::default();
        let mut ancien = serde_json::to_value(&p).unwrap();
        ancien.as_object_mut().unwrap().remove("livres");
        ancien.as_object_mut().unwrap().remove("rayons");
        let base = Connection::open(d.path().join("bibliotheque.sqlite")).unwrap();
        base.execute_batch(
            "CREATE TABLE projet (id INTEGER PRIMARY KEY CHECK (id = 1), contenu TEXT NOT NULL);
             PRAGMA user_version = 1;",
        )
        .unwrap();
        base.execute("INSERT INTO projet VALUES (1, ?1)", [ancien.to_string()])
            .unwrap();
        drop(base);
        let s = Stockage::ouvrir(d.path()).unwrap();
        assert_eq!(s.charger().unwrap(), Some(p));
        let v: i64 = s
            .base
            .pragma_query_value(None, "user_version", |l| l.get(0))
            .unwrap();
        assert_eq!(v, VERSION);
        assert!(s.precedent().is_none());
        s.garder_precedent(&Projet::default()).unwrap();
        s.garder_precedent(&Projet::default()).unwrap();
        assert_eq!(s.precedent(), Some(Projet::default()));
    }

    #[test]
    fn une_base_corrompue_n_est_jamais_modifiee() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("bibliotheque.sqlite");
        let contenu = b"ceci n'est pas une base de donnees, mais un texte assez long".repeat(40);
        fs::write(&f, &contenu).unwrap();
        assert!(matches!(
            Stockage::ouvrir(d.path()),
            Err(Erreur::Illisible(_))
        ));
        assert_eq!(fs::read(&f).unwrap(), contenu);
    }

    #[test]
    fn un_contenu_invalide_est_signale() {
        let d = tempfile::tempdir().unwrap();
        let s = Stockage::ouvrir(d.path()).unwrap();
        s.base
            .execute("INSERT INTO projet VALUES (1, '{}')", [])
            .unwrap();
        assert!(matches!(s.charger(), Err(Erreur::Illisible(_))));
    }

    #[test]
    fn une_version_future_est_refusee() {
        let d = tempfile::tempdir().unwrap();
        let s = Stockage::ouvrir(d.path()).unwrap();
        s.base.pragma_update(None, "user_version", 99).unwrap();
        drop(s);
        assert!(matches!(
            Stockage::ouvrir(d.path()),
            Err(Erreur::VersionFuture)
        ));
    }

    #[test]
    fn une_seconde_fenetre_est_refusee() {
        let d = tempfile::tempdir().unwrap();
        let _s = Stockage::ouvrir(d.path()).unwrap();
        assert!(matches!(
            Stockage::ouvrir(d.path()),
            Err(Erreur::DejaOuverte)
        ));
    }

    #[test]
    fn les_images_sont_verifiees_et_reduites() {
        let d = tempfile::tempdir().unwrap();
        let faux = d.path().join("faux.png");
        fs::write(&faux, b"pas une image").unwrap();
        assert!(importer_image(&faux, d.path()).is_err());
        let grande = d.path().join("grande.png");
        image::RgbImage::new(3000, 10).save(&grande).unwrap();
        let nom = importer_image(&grande, d.path()).unwrap();
        assert_eq!(image::image_dimensions(d.path().join(nom)).unwrap().0, 2048);
    }
}
