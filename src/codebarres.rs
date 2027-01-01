//! Lecture des codes-barres dans les images de la webcam.

use rxing::{BarcodeFormat, helpers::detect_in_luma};

use crate::isbn;

/// Une image en niveaux de gris.
pub struct Gris {
    pub octets: Vec<u8>,
    pub largeur: u32,
    pub hauteur: u32,
}

/// Convertit une image de webcam. `ligne` est le nombre d'octets par ligne.
pub fn en_gris(
    format: &[u8; 4],
    octets: &[u8],
    largeur: u32,
    hauteur: u32,
    ligne: u32,
) -> Option<Gris> {
    let pas = match format {
        b"MJPG" | b"JPEG" => {
            let image = image::load_from_memory_with_format(octets, image::ImageFormat::Jpeg)
                .ok()?
                .into_luma8();
            let (largeur, hauteur) = image.dimensions();
            return Some(Gris {
                octets: image.into_raw(),
                largeur,
                hauteur,
            });
        }
        // La clarté occupe un octet sur deux.
        b"YUYV" => 2,
        b"GREY" => 1,
        _ => return None,
    };
    let utile = largeur as usize * pas;
    let ligne = (ligne as usize).max(utile);
    let mut gris = Vec::with_capacity((largeur * hauteur) as usize);
    for y in 0..hauteur as usize {
        gris.extend(
            octets
                .get(y * ligne..y * ligne + utile)?
                .iter()
                .step_by(pas),
        );
    }
    Some(Gris {
        octets: gris,
        largeur,
        hauteur,
    })
}

/// L'ISBN visible dans l'image, s'il y en a un.
pub fn lire(image: &Gris) -> Option<String> {
    let lu = detect_in_luma(
        image.octets.clone(),
        image.largeur,
        image.hauteur,
        Some(BarcodeFormat::EAN_13),
    )
    .ok()?;
    isbn::normaliser(lu.getText()).ok()
}

/// Un même livre tenu devant la webcam ne doit compter qu'une fois.
#[derive(Default)]
pub struct Filtre {
    dernier: Option<(String, f64)>,
}

impl Filtre {
    /// Temps sans voir le code avant de l'accepter de nouveau.
    const REPOS: f64 = 2.5;

    pub fn accepter(&mut self, isbn: &str, maintenant: f64) -> bool {
        let connu = self
            .dernier
            .as_ref()
            .is_some_and(|(d, t)| d == isbn && maintenant - t < Self::REPOS);
        self.dernier = Some((isbn.into(), maintenant));
        !connu
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Dessine un code EAN-13 dans une image plus grande.
    pub fn dessiner(code: &str) -> Gris {
        const L: [&str; 10] = [
            "0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011",
            "0110111", "0001011",
        ];
        const PARITE: [&str; 10] = [
            "LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG",
            "LGLGGL", "LGGLGL",
        ];
        let c: Vec<usize> = code.bytes().map(|o| (o - b'0') as usize).collect();
        let inverse = |s: &str| -> String {
            s.chars()
                .map(|b| if b == '0' { '1' } else { '0' })
                .collect()
        };
        let mut barres = String::from("101");
        for (i, p) in PARITE[c[0]].chars().enumerate() {
            let l = L[c[i + 1]];
            barres += &if p == 'L' {
                l.to_string()
            } else {
                inverse(l).chars().rev().collect()
            };
        }
        barres += "01010";
        for chiffre in &c[7..] {
            barres += &inverse(L[*chiffre]);
        }
        barres += "101";
        let (largeur, hauteur) = (640, 480);
        let mut octets = vec![200; (largeur * hauteur) as usize];
        for y in 150..330 {
            for (i, b) in barres.bytes().enumerate() {
                for dx in 0..3 {
                    octets[y * largeur as usize + 170 + i * 3 + dx] =
                        if b == b'1' { 40 } else { 220 };
                }
            }
        }
        Gris {
            octets,
            largeur,
            hauteur,
        }
    }

    #[test]
    fn lit_un_isbn_et_ignore_le_reste() {
        assert_eq!(
            lire(&dessiner("9782070612758")).as_deref(),
            Some("9782070612758")
        );
        assert_eq!(lire(&dessiner("3274080005003")), None);
        let uni = Gris {
            octets: vec![128; 640 * 480],
            largeur: 640,
            hauteur: 480,
        };
        assert_eq!(lire(&uni), None);
    }

    #[test]
    fn convertit_les_formats_de_webcam() {
        let g = dessiner("9782070612758");
        // YUYV, avec huit octets de remplissage par ligne.
        let yuyv: Vec<u8> = g
            .octets
            .chunks(640)
            .flat_map(|l| {
                l.iter()
                    .flat_map(|o| [*o, 128])
                    .chain([0; 8])
                    .collect::<Vec<_>>()
            })
            .collect();
        let lu = en_gris(b"YUYV", &yuyv, 640, 480, 1288).unwrap();
        assert!(lu.octets == g.octets);
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image::GrayImage::from_raw(640, 480, g.octets)
            .unwrap()
            .write_to(&mut jpeg, image::ImageFormat::Jpeg)
            .unwrap();
        let lu = en_gris(b"MJPG", jpeg.get_ref(), 640, 480, 0).unwrap();
        assert_eq!(lire(&lu).as_deref(), Some("9782070612758"));
        assert!(
            en_gris(b"YUYV", &yuyv[..1000], 640, 480, 1288).is_none(),
            "image tronquée"
        );
        assert!(en_gris(b"H264", &yuyv, 640, 480, 0).is_none());
    }

    #[test]
    fn un_code_laisse_devant_la_webcam_ne_compte_qu_une_fois() {
        let mut f = Filtre::default();
        assert!(f.accepter("a", 0.0));
        for i in 1..100 {
            assert!(!f.accepter("a", i as f64 * 0.2));
        }
        assert!(f.accepter("b", 20.0));
        assert!(f.accepter("a", 20.5));
        assert!(f.accepter("a", 24.0));
    }
}
