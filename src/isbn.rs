//! Lecture et contrôle des ISBN.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Erreur {
    PasUnIsbn,
    PasUnLivre,
    CleFausse,
}

impl Erreur {
    pub fn message(self) -> &'static str {
        match self {
            Self::PasUnIsbn => "Ce n'est pas un ISBN : il compte 10 ou 13 chiffres.",
            Self::PasUnLivre => {
                "Ce code-barres n'est pas celui d'un livre : il devrait commencer par 978 ou 979."
            }
            Self::CleFausse => "Cet ISBN contient une erreur : vérifiez les chiffres.",
        }
    }
}

/// Une douchette réglée en QWERTY sur un ordinateur en AZERTY tape les
/// symboles de la rangée du haut au lieu des chiffres.
fn chiffres_azerty(saisie: &str) -> String {
    const RANGEE: [char; 10] = ['à', '&', 'é', '"', '\'', '(', '-', 'è', '_', 'ç'];
    // Le tiret seul est une ponctuation ; « ç » n'apparaît que dans ce cas.
    if !saisie.contains('ç') {
        return saisie.into();
    }
    saisie
        .chars()
        .map(|c| match RANGEE.iter().position(|r| *r == c) {
            Some(i) => (b'0' + i as u8) as char,
            None => c,
        })
        .collect()
}

fn cle_13(chiffres: &[u8]) -> u8 {
    let somme: u32 = chiffres[..12]
        .iter()
        .enumerate()
        .map(|(i, c)| *c as u32 * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    ((10 - somme % 10) % 10) as u8
}

/// Renvoie l'ISBN à 13 chiffres, sans tiret ni espace.
pub fn normaliser(saisie: &str) -> Result<String, Erreur> {
    let texte = chiffres_azerty(saisie.trim());
    let texte = texte
        .strip_prefix("ISBN")
        .or(texte.strip_prefix("isbn"))
        .unwrap_or(&texte);
    let signes: Vec<char> = texte
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '‐' | '–' | ':'))
        .collect();
    let valeurs: Vec<u8> = signes
        .iter()
        .enumerate()
        .map(|(i, c)| match c {
            '0'..='9' => Ok(*c as u8 - b'0'),
            'x' | 'X' if i == 9 && signes.len() == 10 => Ok(10),
            _ => Err(Erreur::PasUnIsbn),
        })
        .collect::<Result<_, _>>()?;
    let isbn: Vec<u8> = match valeurs.len() {
        13 => {
            if cle_13(&valeurs) != valeurs[12] {
                return Err(Erreur::CleFausse);
            }
            if valeurs[..2] != [9, 7] || !matches!(valeurs[2], 8 | 9) {
                return Err(Erreur::PasUnLivre);
            }
            valeurs
        }
        10 => {
            let somme: u32 = valeurs
                .iter()
                .enumerate()
                .map(|(i, c)| *c as u32 * (10 - i as u32))
                .sum();
            if !somme.is_multiple_of(11) {
                return Err(Erreur::CleFausse);
            }
            let mut v = vec![9, 7, 8];
            v.extend(&valeurs[..9]);
            v.push(0);
            v[12] = cle_13(&v);
            v
        }
        _ => return Err(Erreur::PasUnIsbn),
    };
    Ok(isbn.into_iter().map(|c| (b'0' + c) as char).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepte_les_ecritures_courantes() {
        for s in [
            "9782070360024",
            " 978-2-07-036002-4 ",
            "ISBN 978 2 07 036002 4",
            "2070360024",
            "2-07-036002-4",
        ] {
            assert_eq!(normaliser(s).as_deref(), Ok("9782070360024"), "{s}");
        }
        // Clé X des ISBN à 10 chiffres.
        assert_eq!(normaliser("080442957X").as_deref(), Ok("9780804429573"));
    }

    #[test]
    fn comprend_une_douchette_qwerty_sur_un_clavier_azerty() {
        // 9782070360024 tapé sans la touche Maj.
        assert_eq!(normaliser("çè_éàèà\"-ààé'").as_deref(), Ok("9782070360024"));
    }

    #[test]
    fn refuse_ce_qui_n_est_pas_un_livre() {
        assert_eq!(normaliser("9782070360025"), Err(Erreur::CleFausse));
        assert_eq!(normaliser("2070360025"), Err(Erreur::CleFausse));
        // Une bouteille d'eau.
        assert_eq!(normaliser("3274080005003"), Err(Erreur::PasUnLivre));
        for s in ["", "bonjour", "978207036002", "97820703600X4"] {
            assert_eq!(normaliser(s), Err(Erreur::PasUnIsbn), "{s}");
        }
    }
}
