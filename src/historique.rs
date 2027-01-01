//! Annuler et rétablir, par copies successives de l'état.

const CAPACITE: usize = 200;

pub struct Historique<T> {
    passe: Vec<T>,
    futur: Vec<T>,
}

impl<T> Default for Historique<T> {
    fn default() -> Self {
        Self {
            passe: Vec::new(),
            futur: Vec::new(),
        }
    }
}

impl<T: PartialEq + Clone> Historique<T> {
    /// Retient `avant` ; renvoie `false` si l'action n'a rien changé.
    pub fn noter(&mut self, avant: &T, apres: &T) -> bool {
        if avant == apres {
            return false;
        }
        if self.passe.len() == CAPACITE {
            self.passe.remove(0);
        }
        self.passe.push(avant.clone());
        self.futur.clear();
        true
    }

    pub fn annuler(&mut self, courant: &T) -> Option<T> {
        let etat = self.passe.pop()?;
        self.futur.push(courant.clone());
        Some(etat)
    }

    pub fn retablir(&mut self, courant: &T) -> Option<T> {
        let etat = self.futur.pop()?;
        self.passe.push(courant.clone());
        Some(etat)
    }

    /// Modifie aussi les états passés et futurs, pour ce qui ne doit pas être
    /// annulé, comme une fiche reçue entre-temps.
    pub fn partout(&mut self, f: impl FnMut(&mut T)) {
        self.passe.iter_mut().chain(&mut self.futur).for_each(f);
    }

    pub fn peut_annuler(&self) -> bool {
        !self.passe.is_empty()
    }

    pub fn peut_retablir(&self) -> bool {
        !self.futur.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annule_et_retablit_150_actions() {
        let mut h = Historique::default();
        let mut etat = 0;
        for i in 1..=150 {
            assert!(h.noter(&etat, &i));
            etat = i;
        }
        for _ in 0..150 {
            etat = h.annuler(&etat).unwrap();
        }
        assert_eq!((etat, h.peut_annuler()), (0, false));
        assert_eq!(h.annuler(&etat), None);
        for _ in 0..150 {
            etat = h.retablir(&etat).unwrap();
        }
        assert_eq!((etat, h.peut_retablir()), (150, false));
    }

    #[test]
    fn une_action_sans_effet_ne_compte_pas() {
        let mut h = Historique::default();
        assert!(!h.noter(&1, &1));
        assert!(!h.peut_annuler());
    }

    #[test]
    fn agir_apres_une_annulation_abandonne_la_suite() {
        let mut h = Historique::default();
        h.noter(&0, &1);
        assert_eq!(h.annuler(&1), Some(0));
        h.noter(&0, &2);
        assert!(!h.peut_retablir());
        assert_eq!(h.annuler(&2), Some(0));
    }

    #[test]
    fn la_memoire_est_bornee() {
        let mut h = Historique::default();
        for i in 0..1000 {
            h.noter(&i, &(i + 1));
        }
        assert_eq!(h.passe.len(), CAPACITE);
    }
}
