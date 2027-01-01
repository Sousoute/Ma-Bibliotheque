#![allow(clippy::type_complexity, clippy::too_many_arguments)]
mod app;

use std::process::{Command, ExitCode};

use bibliotheque_3d::stockage::{Stockage, dossier_par_defaut};

/// Affiche une erreur de démarrage, même lancé depuis le bureau sans terminal.
fn alerte(message: &str) {
    eprintln!("{message}");
    let titre = "Ma Bibliothèque";
    let essais: [(&str, Vec<&str>); 3] = [
        (
            "zenity",
            vec![
                "--error",
                "--no-markup",
                "--title",
                titre,
                "--text",
                message,
            ],
        ),
        ("kdialog", vec!["--title", titre, "--error", message]),
        ("xmessage", vec!["-center", message]),
    ];
    for (programme, arguments) in essais {
        if Command::new(programme)
            .args(arguments)
            .status()
            .is_ok_and(|s| s.success())
        {
            return;
        }
    }
}

fn vulkan_disponible() -> bool {
    // SAFETY : on charge la bibliothèque Vulkan du système pour compter les
    // cartes ; l'instance est détruite avant le déchargement.
    unsafe {
        let Ok(entree) = ash::Entry::load() else {
            return false;
        };
        let Ok(instance) = entree.create_instance(&Default::default(), None) else {
            return false;
        };
        let cartes = instance.enumerate_physical_devices().unwrap_or_default();
        instance.destroy_instance(None);
        !cartes.is_empty()
    }
}

fn demarrer() -> Result<(), String> {
    let dossier = dossier_par_defaut().ok_or("Dossier personnel introuvable.")?;
    let stockage = Stockage::ouvrir(&dossier).map_err(|e| e.to_string())?;
    let projet = stockage.charger().map_err(|e| e.to_string())?;
    if !vulkan_disponible() {
        return Err("Aucune carte graphique compatible Vulkan n'a été trouvée. \
                    Installez le pilote Vulkan de votre carte \
                    (paquet « mesa-vulkan-drivers » sur Ubuntu et Debian)."
            .into());
    }
    // « Ma_Bibliotheque.AppImage livre.pdf » importe le fichier au lancement.
    let a_importer = std::env::args_os().skip(1).map(Into::into).collect();
    app::lancer(stockage, projet.unwrap_or_default(), a_importer);
    Ok(())
}

fn main() -> ExitCode {
    match demarrer() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            alerte(&message);
            ExitCode::FAILURE
        }
    }
}
