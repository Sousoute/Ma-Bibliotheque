//! Recherche des fiches : BnF et Open Library. Seul l'ISBN est envoyé.

use std::{thread, time::Duration};

use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig},
};

use crate::livres::Livre;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notice {
    pub titre: String,
    pub auteur: String,
    pub editeur: String,
    pub annee: String,
    pub pages: Option<u32>,
    /// En millimètres.
    pub hauteur: Option<u32>,
    pub themes: String,
}

#[derive(Debug, Default)]
pub struct Reponse {
    pub notice: Option<Notice>,
    pub couverture: Option<Vec<u8>>,
    /// Au moins une source n'a pas pu répondre : il faudra réessayer.
    pub incomplete: bool,
}

fn nombre_avant(texte: &str, unite: &str) -> Option<u32> {
    let avant = texte[..texte.find(unite)?].trim_end();
    let debut = avant.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| {
        i + avant[i..].chars().next().map_or(1, char::len_utf8)
    });
    avant[debut..].parse().ok()
}

fn annee(texte: &str) -> String {
    texte
        .split(|c: char| !c.is_ascii_digit())
        .find(|m| m.len() == 4)
        .unwrap_or_default()
        .into()
}

/// « Saint-Exupéry, Antoine de (1900-1944). Auteur du texte » devient
/// « Antoine de Saint-Exupéry ».
fn nom_bnf(brut: &str) -> String {
    let nom = match (brut.find(" ("), brut.rfind(". ")) {
        (Some(i), _) => &brut[..i],
        // Un rôle est un mot entier ; « J. R. R. » n'en est pas un.
        (None, Some(i))
            if brut[i + 2..]
                .chars()
                .take_while(|c| c.is_alphabetic())
                .count()
                > 3 =>
        {
            &brut[..i]
        }
        _ => brut,
    };
    match nom.split_once(", ") {
        Some((famille, prenom)) => format!("{} {}", prenom.trim(), famille.trim()),
        None => nom.trim().into(),
    }
}

/// `Ok(None)` : la BnF a répondu, mais ne connaît pas ce livre.
pub fn lire_bnf(xml: &str) -> Result<Option<Notice>, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
    if !doc
        .descendants()
        .any(|n| n.tag_name().name() == "numberOfRecords")
    {
        return Err("réponse inattendue".into());
    }
    let Some(fiche) = doc.descendants().find(|n| {
        n.tag_name().name() == "dc" && n.children().any(|c| c.tag_name().name() == "title")
    }) else {
        return Ok(None);
    };
    let champs = |nom: &'static str| {
        fiche
            .children()
            .filter(move |n| n.tag_name().name() == nom)
            .filter_map(|n| n.text())
            .map(str::trim)
            .filter(|t| !t.is_empty())
    };
    let titre = champs("title").next().unwrap_or_default();
    let format = champs("format").next().unwrap_or_default();
    let mut auteurs: Vec<String> = Vec::new();
    for nom in champs("creator").map(nom_bnf) {
        if !auteurs.contains(&nom) && auteurs.len() < 3 {
            auteurs.push(nom);
        }
    }
    let mut initiale = titre.split(" / ").next().unwrap_or(titre).chars();
    Ok(Some(Notice {
        titre: initiale
            .next()
            .map(|c| c.to_uppercase().chain(initiale).collect())
            .unwrap_or_default(),
        auteur: auteurs.join(", "),
        editeur: champs("publisher")
            .next()
            .map(|e| e.split(" (").next().unwrap_or(e).into())
            .unwrap_or_default(),
        annee: champs("date").next().map(annee).unwrap_or_default(),
        pages: nombre_avant(format, "p.").or_else(|| nombre_avant(format, "p)")),
        hauteur: nombre_avant(format, "cm").map(|cm| cm * 10),
        themes: champs("subject").take(4).collect::<Vec<_>>().join(", "),
    }))
}

pub fn lire_open_library(json: &str) -> Result<Option<Notice>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let Some(fiche) = v.as_object().ok_or("réponse inattendue")?.values().next() else {
        return Ok(None);
    };
    let texte = |c: &str| fiche[c].as_str().unwrap_or_default().trim().to_owned();
    let noms = |c: &str, max: usize| {
        fiche[c]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x["name"].as_str())
            .take(max)
            .collect::<Vec<_>>()
            .join(", ")
    };
    Ok(Some(Notice {
        titre: texte("title"),
        auteur: noms("authors", 3),
        editeur: noms("publishers", 1),
        annee: annee(&texte("publish_date")),
        pages: fiche["number_of_pages"]
            .as_u64()
            .and_then(|n| n.try_into().ok()),
        hauteur: None,
        // Ses thèmes sont en anglais : on ne les reprend pas.
        themes: String::new(),
    }))
}

fn completer(champ: &mut String, source: &str) {
    if champ.trim().is_empty() {
        *champ = source.into();
    }
}

impl Notice {
    fn completer(mut self, autre: Notice) -> Self {
        completer(&mut self.titre, &autre.titre);
        completer(&mut self.auteur, &autre.auteur);
        completer(&mut self.editeur, &autre.editeur);
        completer(&mut self.annee, &autre.annee);
        self.pages = self.pages.or(autre.pages);
        self
    }

    /// Ne remplit que les champs vides : une saisie n'est jamais remplacée.
    pub fn remplir(&self, l: &mut Livre) {
        completer(&mut l.titre, &self.titre);
        completer(&mut l.auteur, &self.auteur);
        completer(&mut l.editeur, &self.editeur);
        completer(&mut l.annee, &self.annee);
        completer(&mut l.themes, &self.themes);
        l.pages = l.pages.or(self.pages);
        l.hauteur = l.hauteur.or(self.hauteur);
    }
}

fn agent() -> Agent {
    Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .user_agent("MaBibliotheque")
        .http_status_as_error(false)
        // Les certificats du système : certains réseaux d'établissement
        // ajoutent le leur.
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

fn telecharger(agent: &Agent, url: &str) -> Result<Option<Vec<u8>>, String> {
    let mut dernier = String::new();
    for essai in 0..2 {
        if essai > 0 {
            thread::sleep(Duration::from_secs(2));
        }
        match agent.get(url).call() {
            Ok(mut r) => match r.status().as_u16() {
                200 => match r.body_mut().with_config().limit(8 << 20).read_to_vec() {
                    Ok(octets) => return Ok(Some(octets)),
                    Err(e) => dernier = e.to_string(),
                },
                404 => return Ok(None),
                code => dernier = format!("code {code}"),
            },
            Err(e) => dernier = e.to_string(),
        }
    }
    Err(dernier)
}

/// `isbn` doit être normalisé : 13 chiffres.
pub fn chercher(isbn: &str) -> Reponse {
    let agent = agent();
    let texte = |url: String, lire: fn(&str) -> Result<Option<Notice>, String>| {
        let Some(octets) = telecharger(&agent, &url)? else {
            return Ok(None);
        };
        lire(&String::from_utf8_lossy(&octets))
    };
    let (bnf, open_library, couverture) = thread::scope(|s| {
        let bnf = s.spawn(|| {
            texte(
                format!(
                    "https://catalogue.bnf.fr/api/SRU?version=1.2&operation=searchRetrieve\
                     &recordSchema=dublincore&maximumRecords=1&query=bib.isbn%20all%20%22{isbn}%22"
                ),
                lire_bnf,
            )
        });
        let ol = s.spawn(|| {
            texte(
                format!(
                    "https://openlibrary.org/api/books?bibkeys=ISBN:{isbn}&format=json&jscmd=data"
                ),
                lire_open_library,
            )
        });
        let image = s.spawn(|| {
            telecharger(
                &agent,
                &format!("https://covers.openlibrary.org/b/isbn/{isbn}-L.jpg?default=false"),
            )
        });
        let perdu = || Err("recherche interrompue".to_string());
        (
            bnf.join().unwrap_or_else(|_| perdu()),
            ol.join().unwrap_or_else(|_| perdu()),
            image
                .join()
                .unwrap_or_else(|_| Err("recherche interrompue".into())),
        )
    });
    let incomplete = bnf.is_err() || open_library.is_err() || couverture.is_err();
    let notice = match (bnf.ok().flatten(), open_library.ok().flatten()) {
        (Some(a), Some(b)) => Some(a.completer(b)),
        (a, b) => a.or(b),
    };
    Reponse {
        notice: notice.filter(|n| !n.titre.is_empty()),
        couverture: couverture.ok().flatten(),
        incomplete,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_de_vraies_notices_de_la_bnf() {
        let n = lire_bnf(include_str!("../tests/donnees/bnf-petit-prince.xml"))
            .unwrap()
            .unwrap();
        assert_eq!(n.titre, "Le petit prince");
        assert_eq!(n.auteur, "Antoine de Saint-Exupéry");
        assert_eq!(
            (n.editeur.as_str(), n.annee.as_str()),
            ("Gallimard", "2007")
        );
        assert_eq!((n.pages, n.hauteur), (Some(113), Some(180)));
        let n = lire_bnf(include_str!("../tests/donnees/bnf-fable-de-venise.xml"))
            .unwrap()
            .unwrap();
        assert_eq!(
            (n.titre.as_str(), n.auteur.as_str()),
            ("Fable de Venise", "Hugo Pratt")
        );
        assert_eq!((n.pages, n.hauteur), (Some(127), Some(210)));
    }

    #[test]
    fn distingue_livre_inconnu_et_panne() {
        let vide = "<r><numberOfRecords>0</numberOfRecords></r>";
        assert_eq!(lire_bnf(vide), Ok(None));
        assert!(lire_bnf("<html>Trop de requêtes</html>").is_err());
        assert!(lire_bnf("pas du xml").is_err());
        assert_eq!(lire_open_library("{}"), Ok(None));
        assert!(lire_open_library("[]").is_err());
    }

    #[test]
    fn lit_open_library() {
        let n = lire_open_library(include_str!("../tests/donnees/openlibrary-republique.json"))
            .unwrap()
            .unwrap();
        assert_eq!(
            (n.titre.as_str(), n.annee.as_str(), n.pages),
            ("La République", "2016", Some(818))
        );
    }

    #[test]
    fn remet_les_noms_dans_l_ordre() {
        assert_eq!(
            nom_bnf("Tolkien, J. R. R.. Auteur du texte"),
            "J. R. R. Tolkien"
        );
        assert_eq!(nom_bnf("Tolkien, J. R. R."), "J. R. R. Tolkien");
        assert_eq!(nom_bnf("Molière (1622-1673). Auteur du texte"), "Molière");
        assert_eq!(nom_bnf("Homère"), "Homère");
    }

    #[test]
    fn une_saisie_n_est_jamais_remplacee() {
        let mut l = Livre {
            titre: "Mon titre".into(),
            pages: Some(5),
            ..Livre::new(None)
        };
        Notice {
            titre: "Autre".into(),
            auteur: "A".into(),
            pages: Some(9),
            ..Default::default()
        }
        .remplir(&mut l);
        assert_eq!(
            (l.titre.as_str(), l.auteur.as_str(), l.pages),
            ("Mon titre", "A", Some(5))
        );
    }

    /// À lancer à la main : `cargo test --lib -- --ignored`.
    #[test]
    #[ignore = "interroge les vrais services"]
    fn cherche_en_ligne() {
        let r = chercher("9782070612758");
        println!("{:?} incomplet={}", r.notice, r.incomplete);
        assert_eq!(r.notice.unwrap().auteur, "Antoine de Saint-Exupéry");
        assert!(r.couverture.unwrap().len() > 1000);
    }
}
