//! Import des PDF et des EPUB : lecture des informations, copie, et
//! recherche du livre auquel les rattacher.

use std::{
    fs,
    io::{Read, Write},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    isbn,
    livres::{Livre, simplifier},
    modele::Projet,
};

/// Un fichier copié dans les données de l'application.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Fichier {
    /// `<empreinte>/<nom>`, dans le dossier `fichiers`.
    pub chemin: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Pdf,
    Epub,
}

impl Format {
    pub fn nom(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Epub => "EPUB",
        }
    }
}

impl Fichier {
    pub fn nom(&self) -> &str {
        self.chemin.rsplit('/').next().unwrap_or(&self.chemin)
    }

    pub fn format(&self) -> Option<Format> {
        match self.chemin.rsplit('.').next()? {
            "pdf" => Some(Format::Pdf),
            "epub" => Some(Format::Epub),
            _ => None,
        }
    }

    /// Le chemin vient peut-être d'une sauvegarde modifiée : il ne doit ni
    /// sortir du dossier, ni désigner autre chose qu'un PDF ou un EPUB.
    pub fn sur(&self) -> bool {
        let morceaux: Vec<&str> = self.chemin.split('/').collect();
        morceaux.len() == 2 && morceaux.iter().all(|m| nom_sur(m)) && self.format().is_some()
    }
}

/// Un nom de fichier simple, sans chemin.
pub fn nom_sur(nom: &str) -> bool {
    !nom.is_empty()
        && !nom.starts_with('.')
        && nom.len() < 250
        && !nom
            .chars()
            .any(|c| matches!(c, '/' | '\\') || c.is_control())
}

/// Ce que le fichier dit de lui-même.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Infos {
    pub titre: String,
    pub auteur: String,
    pub editeur: String,
    pub annee: String,
    pub isbn: Option<String>,
    pub pages: Option<u32>,
    pub couverture: Option<Vec<u8>>,
}

fn format_de(chemin: &Path) -> Result<Format, String> {
    let illisible = |e: std::io::Error| format!("fichier illisible ({e})");
    let mut debut = Vec::new();
    fs::File::open(chemin)
        .map_err(illisible)?
        .take(1024)
        .read_to_end(&mut debut)
        .map_err(illisible)?;
    if debut.is_empty() {
        return Err("fichier vide".into());
    }
    if debut.windows(5).any(|m| m == b"%PDF-") {
        return Ok(Format::Pdf);
    }
    if debut.starts_with(b"PK")
        && fs::File::open(chemin)
            .ok()
            .and_then(|f| zip::ZipArchive::new(f).ok())
            .is_some_and(|z| z.index_for_name("META-INF/container.xml").is_some())
    {
        return Ok(Format::Epub);
    }
    Err("ce n'est ni un PDF ni un EPUB".into())
}

/// Le premier ISBN annoncé comme tel dans un texte.
pub fn trouver_isbn(texte: &str) -> Option<String> {
    let majuscules = texte.to_uppercase();
    majuscules.match_indices("ISBN").find_map(|(i, _)| {
        let suite: String = majuscules[i + 4..]
            .chars()
            .take(40)
            .skip_while(|c| !c.is_ascii_digit() && !c.is_whitespace() && *c != ':')
            .collect();
        // « ISBN-13 : 978… » : le 13 n'appartient pas au numéro.
        let suite = suite.trim_start_matches(|c: char| !c.is_ascii_digit());
        [
            suite,
            suite.strip_prefix("13").unwrap_or(suite),
            suite.strip_prefix("10").unwrap_or(suite),
        ]
        .into_iter()
        .find_map(|s| {
            let signes: String = s
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '‐' | '‑' | '–'))
                .take_while(|c| c.is_ascii_digit() || *c == 'X')
                .collect();
            [13, 10]
                .into_iter()
                .find_map(|n| isbn::normaliser(signes.get(..n)?).ok())
        })
    })
}

fn annee(date: &str) -> String {
    let chiffres: String = date
        .trim_start_matches("D:")
        .chars()
        .take_while(char::is_ascii_digit)
        .take(4)
        .collect();
    if chiffres.len() == 4 {
        chiffres
    } else {
        String::new()
    }
}

/// Les logiciels remplissent souvent le titre d'un PDF avec n'importe quoi.
fn titre_utile(titre: &str) -> bool {
    let t = simplifier(titre.trim());
    let extension = [
        ".doc", ".docx", ".odt", ".indd", ".qxd", ".pdf", ".tex", ".rtf",
    ]
    .iter()
    .any(|e| t.ends_with(e));
    !(t.len() < 2
        || extension
        || t.starts_with("microsoft word")
        || ["untitled", "sans titre", "sans nom", "document", "titre"].contains(&&*t))
}

fn lire_pdf(chemin: &Path) -> Infos {
    let mut infos = Infos::default();
    if let Ok(m) = lopdf::Document::load_metadata(chemin) {
        infos.titre = m.title.filter(|t| titre_utile(t)).unwrap_or_default();
        infos.auteur = m.author.unwrap_or_default();
    }
    // Un très gros fichier est souvent un livre numérisé, sans texte.
    if fs::metadata(chemin).is_ok_and(|m| m.len() > 300 << 20) {
        return infos;
    }
    let Ok(doc) = lopdf::Document::load(chemin) else {
        return infos;
    };
    let pages = doc.get_pages();
    infos.pages = (!pages.is_empty()).then_some(pages.len() as u32);
    // L'ISBN est au début, ou sur la quatrième de couverture.
    let numeros: Vec<u32> = pages.keys().copied().collect();
    let fin = numeros.len().saturating_sub(3).max(8.min(numeros.len()));
    infos.isbn = numeros[..8.min(numeros.len())]
        .iter()
        .chain(&numeros[fin..])
        .find_map(|n| trouver_isbn(&doc.extract_text(&[*n]).ok()?));
    // Livre numérisé : la première page est une photo de la couverture.
    infos.couverture = pages
        .values()
        .next()
        .and_then(|p| doc.get_page_images(*p).ok())
        .and_then(|images| {
            let i = images
                .into_iter()
                .find(|i| i.width >= 400 && i.height >= 500)?;
            (i.filters.as_deref() == Some(&["DCTDecode".to_string()])).then(|| i.content.to_vec())
        });
    infos
}

/// Lit une entrée d'archive sans jamais dépasser `max` octets.
fn entree(archive: &mut zip::ZipArchive<fs::File>, nom: &str, max: u64) -> Option<Vec<u8>> {
    let f = archive.by_name(nom).ok()?;
    let mut octets = Vec::new();
    f.take(max + 1).read_to_end(&mut octets).ok()?;
    (octets.len() as u64 <= max).then_some(octets)
}

pub fn sans_pourcents(chemin: &str) -> String {
    let o = chemin.as_bytes();
    let (mut sortie, mut i) = (Vec::new(), 0);
    while i < o.len() {
        let code = (o[i] == b'%')
            .then(|| chemin.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        sortie.push(code.unwrap_or(o[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&sortie).into_owned()
}

fn lire_epub(chemin: &Path) -> Option<Infos> {
    let mut archive = zip::ZipArchive::new(fs::File::open(chemin).ok()?).ok()?;
    let xml = |o: Vec<u8>| {
        String::from_utf8_lossy(&o)
            .trim_start_matches('\u{feff}')
            .to_owned()
    };
    let options = || roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let conteneur = xml(entree(&mut archive, "META-INF/container.xml", 1 << 20)?);
    let opf = roxmltree::Document::parse_with_options(&conteneur, options())
        .ok()?
        .descendants()
        .find_map(|n| n.attribute("full-path").map(str::to_owned))?;
    let contenu = xml(entree(&mut archive, &opf, 8 << 20)?);
    let doc = roxmltree::Document::parse_with_options(&contenu, options()).ok()?;
    let textes = |nom: &'static str| {
        doc.descendants()
            .filter(move |n| n.tag_name().name() == nom)
            .filter_map(|n| n.text())
            .map(str::trim)
            .filter(|t| !t.is_empty())
    };
    let elements = || doc.descendants().filter(|n| n.tag_name().name() == "item");
    // EPUB 3, puis EPUB 2.
    let image = elements()
        .find(|n| {
            n.attribute("properties")
                .is_some_and(|p| p.split_whitespace().any(|m| m == "cover-image"))
        })
        .or_else(|| {
            let id = doc
                .descendants()
                .find(|n| n.tag_name().name() == "meta" && n.attribute("name") == Some("cover"))?
                .attribute("content")?;
            elements().find(|n| n.attribute("id") == Some(id))
        })
        .and_then(|n| n.attribute("href"))
        .map(|href| {
            let mut dossier: Vec<&str> = opf.split('/').collect();
            dossier.pop();
            let href = sans_pourcents(href);
            for m in href.split('/') {
                match m {
                    "." => {}
                    ".." => {
                        dossier.pop();
                    }
                    _ => dossier.push(m),
                }
            }
            dossier.join("/")
        });
    let auteurs: Vec<&str> = textes("creator").take(3).collect();
    Some(Infos {
        titre: textes("title").next().unwrap_or_default().into(),
        auteur: auteurs.join(", "),
        editeur: textes("publisher").next().unwrap_or_default().into(),
        annee: textes("date").next().map(annee).unwrap_or_default(),
        isbn: textes("identifier").find_map(|t| {
            let t = t.to_lowercase();
            isbn::normaliser(t.trim_start_matches("urn:").trim_start_matches("isbn:")).ok()
        }),
        pages: None,
        couverture: image.and_then(|i| entree(&mut archive, &i, 30 << 20)),
    })
}

/// « Hugo, Victor » devient « Victor Hugo » ; une liste reste une liste.
fn nom_naturel(auteur: &str) -> String {
    match auteur.split_once(", ") {
        Some((nom, prenom)) if !prenom.contains(',') && !nom.trim().contains(' ') => {
            format!("{} {}", prenom.trim(), nom.trim())
        }
        _ => auteur.trim().into(),
    }
}

/// Lit ce que le fichier sait de lui-même. Un fichier protégé ou abîmé est
/// accepté : seules ses informations manquent.
pub fn analyser(chemin: &Path) -> Result<(Format, Infos), String> {
    let format = format_de(chemin)?;
    // Un PDF mal formé ne doit jamais arrêter l'application.
    let mut infos = catch_unwind(AssertUnwindSafe(|| match format {
        Format::Pdf => lire_pdf(chemin),
        Format::Epub => lire_epub(chemin).unwrap_or_default(),
    }))
    .unwrap_or_default();
    infos.auteur = nom_naturel(&infos.auteur);
    if infos.titre.trim().is_empty() {
        infos.titre = chemin
            .file_stem()
            .map(|n| n.to_string_lossy().replace('_', " ").trim().to_owned())
            .unwrap_or_default();
    }
    Ok((format, infos))
}

/// Copie le fichier dans les données. Un même contenu n'est copié qu'une fois.
pub fn importer(source: &Path, format: Format, dossier: &Path) -> Result<Fichier, String> {
    let erreur = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::StorageFull => "il n'y a plus de place sur le disque".to_string(),
        _ => format!("copie impossible ({e})"),
    };
    fs::create_dir_all(dossier).map_err(erreur)?;
    let mut lecture = fs::File::open(source).map_err(erreur)?;
    let mut copie = tempfile::NamedTempFile::new_in(dossier).map_err(erreur)?;
    let (mut empreinte, mut taille) = (0xCBF2_9CE4_8422_2325_u64, 0_u64);
    let mut bloc = vec![0; 1 << 20];
    loop {
        let n = lecture.read(&mut bloc).map_err(erreur)?;
        if n == 0 {
            break;
        }
        for o in &bloc[..n] {
            empreinte = (empreinte ^ *o as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
        taille += n as u64;
        copie.write_all(&bloc[..n]).map_err(erreur)?;
    }
    copie.as_file().sync_all().map_err(erreur)?;

    let sous_dossier = format!("{empreinte:016x}{taille:x}");
    let arrivee = dossier.join(&sous_dossier);
    // Déjà importé : on reprend la copie existante, quel que soit son nom.
    let existant = fs::read_dir(&arrivee)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .find(|e| e.metadata().is_ok_and(|m| m.len() == taille));
    let nom = match existant {
        Some(e) => e.file_name().to_string_lossy().into_owned(),
        None => {
            let base: String = source
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
                .chars()
                .map(|c| {
                    if matches!(c, '/' | '\\') || c.is_control() {
                        ' '
                    } else {
                        c
                    }
                })
                .take(60)
                .collect();
            let base = base.trim().trim_start_matches('.');
            let base = if base.is_empty() { "livre" } else { base };
            let nom = match format {
                Format::Pdf => format!("{base}.pdf"),
                Format::Epub => format!("{base}.epub"),
            };
            fs::create_dir_all(&arrivee).map_err(erreur)?;
            copie
                .persist(arrivee.join(&nom))
                .map_err(|e| erreur(e.error))?;
            nom
        }
    };
    Ok(Fichier {
        chemin: format!("{sous_dossier}/{nom}"),
    })
}

/// Le livre auquel ce fichier semble appartenir.
pub fn proposer(projet: &Projet, infos: &Infos) -> Option<u32> {
    let meme_isbn = |l: &&std::sync::Arc<Livre>| l.isbn.is_some() && l.isbn == infos.isbn;
    if let Some(l) = projet.livres.iter().find(meme_isbn) {
        return Some(l.id);
    }
    let mots = |t: &str| -> Vec<String> {
        simplifier(t)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let (titre, auteur) = (mots(&infos.titre), mots(&infos.auteur));
    if titre.is_empty() {
        return None;
    }
    projet
        .livres
        .iter()
        .find(|l| {
            let a = mots(&l.auteur);
            mots(&l.titre) == titre
                && (a.is_empty()
                    || auteur.is_empty()
                    || a.iter().any(|m| m.len() > 2 && auteur.contains(m)))
        })
        .map(|l| l.id)
}

/// Chemin complet d'un fichier importé.
pub fn chemin_complet(dossier: &Path, f: &Fichier) -> Option<PathBuf> {
    f.sur().then(|| dossier.join(&f.chemin))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use lopdf::{Document, Object, Stream, dictionary};
    use zip::write::SimpleFileOptions;

    pub fn pdf(chemin: &Path, titre: &str, auteur: &str, texte: &str) {
        let mut doc = Document::with_version("1.5");
        let pages = doc.new_object_id();
        let police = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier",
        });
        let contenu = format!("BT /F1 12 Tf 50 700 Td ({texte}) Tj ET");
        let contenu = doc.add_object(Stream::new(dictionary! {}, contenu.into_bytes()));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages, "Contents" => contenu,
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => police } },
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        doc.objects.insert(
            pages,
            Object::Dictionary(dictionary! {
                "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1,
            }),
        );
        let racine = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        // Les accents passent par de l'UTF-16, comme dans les vrais PDF.
        let utf16 = |t: &str| {
            let mut o = vec![0xFE, 0xFF];
            o.extend(t.encode_utf16().flat_map(u16::to_be_bytes));
            Object::string_literal(o)
        };
        let infos = doc.add_object(dictionary! {
            "Title" => utf16(titre), "Author" => utf16(auteur),
        });
        doc.trailer.set("Root", racine);
        doc.trailer.set("Info", infos);
        doc.save(chemin).unwrap();
    }

    pub fn epub(chemin: &Path, opf: &str, image: &[u8]) {
        let mut z = zip::ZipWriter::new(fs::File::create(chemin).unwrap());
        for (nom, octets) in [
            ("mimetype", b"application/epub+zip".as_slice()),
            (
                "META-INF/container.xml",
                br#"<container><rootfiles><rootfile full-path="OEBPS/livre.opf"/></rootfiles></container>"#,
            ),
            ("OEBPS/livre.opf", opf.as_bytes()),
            ("OEBPS/images/ma couv.png", image),
        ] {
            z.start_file(nom, SimpleFileOptions::default()).unwrap();
            z.write_all(octets).unwrap();
        }
        z.finish().unwrap();
    }

    pub const OPF: &str = r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" xmlns:dc="http://purl.org/dc/elements/1.1/">
<metadata><dc:title>Les Misérables</dc:title><dc:creator>Hugo, Victor</dc:creator>
<dc:identifier>urn:uuid:1234</dc:identifier><dc:identifier>urn:isbn:9782070360024</dc:identifier>
<dc:date>1862-04-03</dc:date><meta name="cover" content="c1"/></metadata>
<manifest><item id="c1" href="images/ma%20couv.png"/></manifest></package>"#;

    #[test]
    fn lit_un_epub() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("x.epub");
        epub(&f, OPF, b"image");
        let (format, i) = analyser(&f).unwrap();
        assert_eq!(format, Format::Epub);
        assert_eq!(
            (i.titre.as_str(), i.auteur.as_str()),
            ("Les Misérables", "Victor Hugo")
        );
        assert_eq!(
            (i.annee.as_str(), i.isbn.as_deref()),
            ("1862", Some("9782070360024"))
        );
        assert_eq!(i.couverture.as_deref(), Some(b"image".as_slice()));
    }

    #[test]
    fn lit_un_pdf() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("x.pdf");
        pdf(&f, "L'Étranger", "Albert Camus", "ISBN : 978-2-07-036002-4");
        let (format, i) = analyser(&f).unwrap();
        assert_eq!(format, Format::Pdf);
        assert_eq!(
            (i.titre.as_str(), i.auteur.as_str()),
            ("L'Étranger", "Albert Camus")
        );
        assert_eq!(
            (i.pages, i.isbn.as_deref()),
            (Some(1), Some("9782070360024"))
        );
    }

    #[test]
    fn un_titre_de_logiciel_laisse_place_au_nom_du_fichier() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("Mon_cours.pdf");
        pdf(&f, "Microsoft Word - v3 finale.docx", "", "rien");
        assert_eq!(analyser(&f).unwrap().1.titre, "Mon cours");
    }

    #[test]
    fn les_fichiers_abimes_sont_acceptes_et_les_autres_refuses() {
        let d = tempfile::tempdir().unwrap();
        let ecrire = |nom: &str, o: &[u8]| {
            let f = d.path().join(nom);
            fs::write(&f, o).unwrap();
            f
        };
        let f = ecrire(
            "abime.pdf",
            b"%PDF-1.7\ncharabia \xff\xfe trailer << /Root 1 0 R",
        );
        assert_eq!(analyser(&f).unwrap().1.titre, "abime");
        assert!(analyser(&ecrire("photo.pdf", b"\x89PNG....")).is_err());
        assert!(analyser(&ecrire("vide.epub", b"")).is_err());
        assert!(analyser(&d.path().join("absent.pdf")).is_err());
        let f = d.path().join("casse.epub");
        epub(&f, "<pas du xml", b"");
        assert_eq!(analyser(&f).unwrap().1.titre, "casse");
        // Chemin de couverture sortant de l'archive.
        epub(&f, &OPF.replace("images/", "../../../../etc/"), b"");
        assert_eq!(analyser(&f).unwrap().1.couverture, None);
    }

    #[test]
    fn trouve_l_isbn_dans_un_texte() {
        for t in [
            "ISBN 978-2-07-036002-4",
            "isbn-13 : 9782070360024 Imprimé",
            "ISBN 2-07-036002-4.",
            "ISBN 0000 faux, puis ISBN (broché) 978 2 07 036002 4",
        ] {
            assert_eq!(trouver_isbn(t).as_deref(), Some("9782070360024"), "{t}");
        }
        assert_eq!(trouver_isbn("9782070360024 ISBN é"), None);
        assert_eq!(trouver_isbn(""), None);
    }

    #[test]
    fn un_meme_contenu_n_est_copie_qu_une_fois() {
        let d = tempfile::tempdir().unwrap();
        let dossier = d.path().join("fichiers");
        let (a, b) = (d.path().join("a.pdf"), d.path().join(".étrange\n.pdf"));
        fs::write(&a, b"%PDF-1").unwrap();
        fs::write(&b, b"%PDF-1").unwrap();
        let fa = importer(&a, Format::Pdf, &dossier).unwrap();
        assert!(fa.sur() && fa.nom() == "a.pdf");
        assert_eq!(importer(&b, Format::Pdf, &dossier).unwrap(), fa);
        fs::write(&b, b"%PDF-2").unwrap();
        let fb = importer(&b, Format::Pdf, &dossier).unwrap();
        assert!(fb.sur(), "{fb:?}");
        assert_eq!(
            fs::read(chemin_complet(&dossier, &fb).unwrap()).unwrap(),
            b"%PDF-2"
        );
        // Aucun fichier temporaire oublié.
        assert_eq!(fs::read_dir(&dossier).unwrap().count(), 2);
    }

    #[test]
    fn refuse_les_chemins_dangereux() {
        for c in [
            "../x.pdf",
            "a/../b.pdf",
            "/etc/x.pdf",
            "a/b.desktop",
            "a/.b.pdf",
            "x.pdf",
            "a/b/c.pdf",
        ] {
            assert!(!Fichier { chemin: c.into() }.sur(), "{c}");
        }
    }

    #[test]
    fn propose_le_bon_livre() {
        let mut p = Projet::default();
        let a = p.ajouter_livre(Livre {
            titre: "L’Étranger".into(),
            auteur: "Albert Camus".into(),
            ..Livre::new(Some("9782070360024".into()))
        });
        let infos = |titre: &str, auteur: &str, isbn: Option<&str>| Infos {
            titre: titre.into(),
            auteur: auteur.into(),
            isbn: isbn.map(Into::into),
            ..Default::default()
        };
        assert_eq!(
            proposer(&p, &infos("x", "", Some("9782070360024"))),
            Some(a)
        );
        assert_eq!(
            proposer(&p, &infos("L'etranger", "A. CAMUS", None)),
            Some(a)
        );
        assert_eq!(proposer(&p, &infos("L'étranger", "Un Autre", None)), None);
        assert_eq!(proposer(&p, &infos("", "", None)), None);
    }
}
