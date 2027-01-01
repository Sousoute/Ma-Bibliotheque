//! Planche de contrôle : toutes les matières sur une seule image.
use bibliotheque_3d::{modele::Matiere, textures::*};
fn main() {
    let n = COTE as u32;
    let mut planche = image::RgbaImage::new(n * 5, n * 2);
    for i in 0..10u32 {
        let t = std::time::Instant::now();
        let octets = match Matiere::TOUTES.get(i as usize) {
            Some(m) => generer(*m, m.couleur_habituelle()),
            None => veinage([112, 68, 40]),
        };
        println!("{i} {:?}", t.elapsed());
        let im = image::RgbaImage::from_raw(n, n, octets).unwrap();
        image::imageops::replace(&mut planche, &im, (i % 5 * n) as i64, (i / 5 * n) as i64);
    }
    planche.save(std::env::args().nth(1).unwrap()).unwrap();
}
