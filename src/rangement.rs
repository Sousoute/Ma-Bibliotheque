//! La place des livres sur les étagères.

use std::{collections::HashMap, sync::Arc};

use serde::{Deserialize, Serialize};

use crate::{
    livres::{Critere, Livre},
    meubles::{Emplacement, emplacements},
    modele::Projet,
};

/// Une étagère et ses livres, de gauche à droite.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rayon {
    pub meuble: u32,
    /// 0 pour l'étagère du bas.
    pub etagere: u32,
    pub livres: Vec<u32>,
}

const JEU: f32 = 0.0008;

fn convient(l: &Livre, e: &Emplacement) -> bool {
    let (_, h, p) = l.dimensions();
    h < e.hauteur - 0.004 && p < e.profondeur + 0.015
}

/// Position du bord gauche de chaque livre ; `None` s'il ne tient pas.
pub fn disposer<'a>(
    e: &Emplacement,
    livres: impl IntoIterator<Item = &'a Livre>,
) -> Vec<Option<f32>> {
    let (mut segment, mut x) = (0, e.segments.first().map_or(0.0, |s| s.0));
    livres
        .into_iter()
        .map(|l| {
            if !convient(l, e) {
                return None;
            }
            let (epaisseur, ..) = l.dimensions();
            let (mut s, mut g) = (segment, x);
            while s < e.segments.len() {
                if g + epaisseur <= e.segments[s].1 {
                    (segment, x) = (s, g + epaisseur + JEU);
                    return Some(g);
                }
                s += 1;
                g = e.segments.get(s).map_or(0.0, |s| s.0);
            }
            None
        })
        .collect()
}

/// Volume d'un livre posé, dans le repère du meuble : coins mini et maxi.
pub fn volume(e: &Emplacement, l: &Livre, x: f32) -> ([f32; 3], [f32; 3]) {
    let (epaisseur, h, p) = l.dimensions();
    // Les dos sont presque alignés près du bord, jamais au cordeau.
    let retrait = 0.018 + (l.id.wrapping_mul(2_654_435_761) >> 29) as f32 * 0.0008;
    let avant = e.arriere + p.max(e.profondeur - retrait);
    ([x, e.y, avant - p], [x + epaisseur, e.y + h, avant])
}

impl Projet {
    pub fn livre(&self, id: u32) -> Option<&Arc<Livre>> {
        self.livres.iter().find(|l| l.id == id)
    }

    pub fn livre_mut(&mut self, id: u32) -> Option<&mut Livre> {
        self.livres
            .iter_mut()
            .find(|l| l.id == id)
            .map(Arc::make_mut)
    }

    pub fn ajouter_livre(&mut self, mut livre: Livre) -> u32 {
        let id = self.livres.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        livre.id = id;
        self.livres.push(Arc::new(livre));
        id
    }

    pub fn supprimer_livre(&mut self, id: u32) {
        self.retirer(id);
        self.livres.retain(|l| l.id != id);
    }

    /// Sort un livre de son étagère ; il revient dans « À ranger ».
    pub fn retirer(&mut self, id: u32) {
        for r in &mut self.rayons {
            r.livres.retain(|l| *l != id);
        }
        self.rayons.retain(|r| !r.livres.is_empty());
    }

    /// (meuble, étagère, rang) d'un livre rangé.
    pub fn place_de(&self, id: u32) -> Option<(u32, u32, usize)> {
        self.rayons.iter().find_map(|r| {
            let rang = r.livres.iter().position(|l| *l == id)?;
            Some((r.meuble, r.etagere, rang))
        })
    }

    pub fn a_ranger(&self) -> Vec<&Arc<Livre>> {
        let ranges: std::collections::HashSet<u32> = self
            .rayons
            .iter()
            .flat_map(|r| r.livres.iter().copied())
            .collect();
        self.livres
            .iter()
            .filter(|l| !ranges.contains(&l.id))
            .collect()
    }

    pub fn rayon(&self, meuble: u32, etagere: u32) -> Option<&Rayon> {
        self.rayons
            .iter()
            .find(|r| (r.meuble, r.etagere) == (meuble, etagere))
    }

    pub fn emplacement(&self, meuble: u32, etagere: u32) -> Option<Emplacement> {
        emplacements(self.bibliotheque(meuble)?)
            .into_iter()
            .nth(etagere as usize)
    }

    /// Les livres d'une étagère avec leur bord gauche.
    pub fn disposition(&self, rayon: &Rayon) -> Vec<(&Arc<Livre>, f32)> {
        let Some(e) = self.emplacement(rayon.meuble, rayon.etagere) else {
            return Vec::new();
        };
        let livres: Vec<&Arc<Livre>> = rayon
            .livres
            .iter()
            .filter_map(|id| self.livre(*id))
            .collect();
        let places = disposer(&e, livres.iter().map(|l| &***l));
        livres
            .into_iter()
            .zip(places)
            .filter_map(|(l, x)| Some((l, x?)))
            .collect()
    }

    /// Place un livre sur une étagère, à l'abscisse `x` du meuble. Rien ne
    /// change s'il n'y tient pas.
    pub fn placer(&mut self, id: u32, meuble: u32, etagere: u32, x: f32) -> Result<(), String> {
        let Some(e) = self.emplacement(meuble, etagere) else {
            return Ok(());
        };
        let Some(livre) = self.livre(id) else {
            return Ok(());
        };
        if !convient(livre, &e) {
            return Err("Ce livre est trop grand pour cette étagère.".into());
        }
        let mut essai = self.clone();
        essai.retirer(id);
        let rang = match essai.rayon(meuble, etagere) {
            None => 0,
            Some(r) => essai
                .disposition(r)
                .iter()
                .filter(|(l, g)| g + l.dimensions().0 / 2.0 < x)
                .count(),
        };
        match essai
            .rayons
            .iter_mut()
            .find(|r| (r.meuble, r.etagere) == (meuble, etagere))
        {
            Some(r) => r.livres.insert(rang, id),
            None => essai.rayons.push(Rayon {
                meuble,
                etagere,
                livres: vec![id],
            }),
        }
        let r = essai.rayon(meuble, etagere).expect("rayon créé");
        if essai.disposition(r).len() < r.livres.len() {
            return Err("Il n'y a plus assez de place sur cette étagère.".into());
        }
        *self = essai;
        Ok(())
    }

    /// Range des livres, dans l'ordre donné, à la suite de ceux déjà en
    /// place. Renvoie le nombre de livres qui n'ont pas trouvé de place.
    fn remplir(&mut self, livres: Vec<Arc<Livre>>) -> usize {
        // Meuble par meuble, du haut vers le bas, comme on lit.
        let mut libres: Vec<(u32, u32, Emplacement, Vec<Arc<Livre>>)> = Vec::new();
        for b in &self.bibliotheques {
            for (i, e) in emplacements(b).into_iter().enumerate().rev() {
                let presents = self.rayon(b.id, i as u32).map_or(Vec::new(), |r| {
                    r.livres
                        .iter()
                        .filter_map(|id| self.livre(*id).cloned())
                        .collect()
                });
                libres.push((b.id, i as u32, e, presents));
            }
        }
        let mut refuses = 0;
        let mut debut = 0;
        for livre in livres {
            let trouve = (debut..libres.len()).chain(0..debut).find(|&i| {
                let (_, _, e, presents) = &libres[i];
                convient(&livre, e)
                    && disposer(e, presents.iter().chain([&livre]).map(|l| &**l))
                        .last()
                        .is_some_and(|p| p.is_some())
            });
            let ferme = libres.get(debut).is_some_and(|l| convient(&livre, &l.2));
            match trouve {
                Some(i) => {
                    libres[i].3.push(livre);
                    // L'étagère en cours est pleine : on passe à la suite. Un
                    // livre trop grand pour elle ne la ferme pas.
                    if i > debut && ferme {
                        debut = i;
                    }
                }
                None => refuses += 1,
            }
        }
        self.rayons = libres
            .into_iter()
            .filter(|(.., presents)| !presents.is_empty())
            .map(|(meuble, etagere, _, presents)| Rayon {
                meuble,
                etagere,
                livres: presents.iter().map(|l| l.id).collect(),
            })
            .collect();
        refuses
    }

    pub fn ranger_nouveaux(&mut self, critere: Critere) -> usize {
        let mut livres: Vec<Arc<Livre>> = self.a_ranger().into_iter().cloned().collect();
        livres.sort_by_cached_key(|l| critere.cle(l));
        self.remplir(livres)
    }

    pub fn tout_ranger(&mut self, critere: Critere) -> usize {
        self.rayons.clear();
        self.ranger_nouveaux(critere)
    }

    /// Renvoie dans « À ranger » les livres dont la place n'existe plus,
    /// après un changement de meuble. Renvoie leur nombre.
    pub fn renvoyer_les_exces(&mut self) -> usize {
        let gardes: HashMap<(u32, u32), Vec<u32>> = self
            .rayons
            .iter()
            .map(|r| {
                let tiennent = self.disposition(r).iter().map(|(l, _)| l.id).collect();
                ((r.meuble, r.etagere), tiennent)
            })
            .collect();
        let mut exces = 0;
        for r in &mut self.rayons {
            let tiennent = &gardes[&(r.meuble, r.etagere)];
            exces += r.livres.len() - tiennent.len();
            if r.livres.len() != tiennent.len() {
                r.livres = tiennent.clone();
            }
        }
        if exces > 0 {
            self.rayons.retain(|r| !r.livres.is_empty());
        }
        exces
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avec_livres(n: u32) -> Projet {
        let mut p = Projet::default();
        for i in 0..n {
            p.ajouter_livre(Livre {
                titre: format!("Titre {i:04}"),
                pages: Some(200),
                hauteur: Some(180),
                ..Livre::new(None)
            });
        }
        p
    }

    /// Aucun livre perdu ni rangé deux fois.
    fn coherent(p: &Projet) {
        let mut ids: Vec<u32> = p.rayons.iter().flat_map(|r| r.livres.clone()).collect();
        ids.extend(p.a_ranger().iter().map(|l| l.id));
        ids.sort();
        let mut attendus: Vec<u32> = p.livres.iter().map(|l| l.id).collect();
        attendus.sort();
        assert_eq!(ids, attendus);
        for r in &p.rayons {
            let d = p.disposition(r);
            assert_eq!(d.len(), r.livres.len());
            assert!(
                d.windows(2)
                    .all(|w| w[0].1 + w[0].0.dimensions().0 <= w[1].1)
            );
        }
    }

    #[test]
    fn range_dans_l_ordre_du_haut_vers_le_bas() {
        let mut p = avec_livres(100);
        assert_eq!(p.tout_ranger(Critere::Titre), 0);
        coherent(&p);
        let ids: Vec<u32> = p.rayons.iter().flat_map(|r| r.livres.clone()).collect();
        assert_eq!(ids, (1..=100).collect::<Vec<_>>());
        assert_eq!(p.rayons[0].etagere, 5, "on commence en haut");
    }

    #[test]
    fn ce_qui_ne_tient_pas_reste_a_ranger() {
        let mut p = avec_livres(1000);
        let reste = p.tout_ranger(Critere::Titre);
        assert!(reste > 0);
        assert_eq!(p.a_ranger().len(), reste);
        coherent(&p);
    }

    #[test]
    fn placer_insere_au_bon_endroit_et_refuse_sans_rien_changer() {
        let mut p = avec_livres(4);
        let m = p.bibliotheques[0].id;
        for id in 1..=3 {
            p.placer(id, m, 0, 9.0).unwrap();
        }
        p.placer(4, m, 0, -9.0).unwrap();
        assert_eq!(p.rayon(m, 0).unwrap().livres, [4, 1, 2, 3]);
        p.placer(4, m, 1, 0.0).unwrap();
        assert_eq!(p.place_de(4), Some((m, 1, 0)));
        coherent(&p);
        p.livre_mut(4).unwrap().hauteur = Some(400);
        let avant = p.clone();
        assert!(p.placer(4, m, 0, 0.0).is_err());
        assert_eq!(p, avant);
    }

    #[test]
    fn une_etagere_pleine_refuse_un_livre() {
        let mut p = avec_livres(200);
        let m = p.bibliotheques[0].id;
        let places = (1..=200)
            .filter(|id| p.placer(*id, m, 0, 9.0).is_ok())
            .count();
        assert!((60..120).contains(&places), "{places}");
        coherent(&p);
    }

    #[test]
    fn supprimer_ou_reduire_un_meuble_ne_perd_aucun_livre() {
        let mut p = avec_livres(300);
        p.tout_ranger(Critere::Titre);
        let mut b = p.bibliotheques[0].clone();
        b.largeur = 0.6;
        b.etageres = 3;
        p.ajuster(b).unwrap();
        assert!(p.renvoyer_les_exces() > 0);
        coherent(&p);
        p.supprimer(p.bibliotheques[0].id);
        p.renvoyer_les_exces();
        assert_eq!((p.a_ranger().len(), p.rayons.len()), (300, 0));
        coherent(&p);
    }

    #[test]
    fn supprimer_un_livre_le_sort_de_son_rayon() {
        let mut p = avec_livres(3);
        p.tout_ranger(Critere::Titre);
        p.supprimer_livre(2);
        assert_eq!(p.rayons[0].livres, [1, 3]);
        coherent(&p);
    }
}
