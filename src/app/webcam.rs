//! Lecture de la webcam dans un fil à part. Elle s'éteint dès que l'objet
//! `Webcam` est abandonné.

use std::{
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use bibliotheque_3d::codebarres::{self, Filtre, Gris};
use v4l::{
    Device, Format, FourCC, buffer::Type, capability::Flags, context, io::traits::CaptureStream,
    prelude::MmapStream, video::Capture,
};

pub struct Webcam {
    arret: Arc<AtomicBool>,
    image: Arc<Mutex<Option<Gris>>>,
    lectures: Mutex<mpsc::Receiver<Result<String, String>>>,
}

impl Drop for Webcam {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
    }
}

impl Webcam {
    pub fn allumer() -> Self {
        let (envoi, lectures) = mpsc::channel();
        let w = Self {
            arret: default(),
            image: default(),
            lectures: Mutex::new(lectures),
        };
        let (arret, image) = (w.arret.clone(), w.image.clone());
        thread::spawn(move || {
            if let Err(e) = filmer(&arret, &image, &envoi) {
                let _ = envoi.send(Err(e));
            }
        });
        w
    }

    /// Un ISBN lu, ou la panne qui a arrêté la webcam.
    pub fn lecture(&mut self) -> Option<Result<String, String>> {
        self.lectures.get_mut().ok()?.try_recv().ok()
    }

    /// La dernière image, si elle n'a pas encore été prise.
    pub fn image(&self) -> Option<Gris> {
        self.image.lock().ok()?.take()
    }
}

fn default<T: Default>() -> T {
    T::default()
}

const FORMATS: [&[u8; 4]; 3] = [b"MJPG", b"YUYV", b"GREY"];

fn ouvrir() -> Result<(Device, Format), String> {
    let mut panne = "Aucune webcam trouvée. Branchez-la, ou saisissez l'ISBN.".to_string();
    let mut noeuds = context::enum_devices();
    noeuds.sort_by_key(|n| n.index());
    for noeud in noeuds {
        let appareil = match Device::with_path(noeud.path()) {
            Ok(a) => a,
            Err(e) => {
                if e.kind() == io::ErrorKind::PermissionDenied {
                    panne = "Le système refuse l'accès à la webcam.".into();
                }
                continue;
            }
        };
        // Une webcam expose aussi des entrées sans image.
        if !appareil
            .query_caps()
            .is_ok_and(|c| c.capabilities.contains(Flags::VIDEO_CAPTURE))
        {
            continue;
        }
        for f in FORMATS {
            let (l, h) = if f == b"MJPG" {
                (1280, 720)
            } else {
                (640, 480)
            };
            match appareil.set_format(&Format::new(l, h, FourCC::new(f))) {
                Ok(obtenu) if obtenu.fourcc.repr == *f => return Ok((appareil, obtenu)),
                Err(e) if e.kind() == io::ErrorKind::ResourceBusy => {
                    panne = "La webcam est déjà utilisée par une autre application.".into();
                }
                _ => {}
            }
        }
    }
    Err(panne)
}

fn filmer(
    arret: &AtomicBool,
    image: &Mutex<Option<Gris>>,
    envoi: &mpsc::Sender<Result<String, String>>,
) -> Result<(), String> {
    let (appareil, format) = ouvrir()?;
    let panne = |e: io::Error| match e.kind() {
        io::ErrorKind::ResourceBusy => {
            "La webcam est déjà utilisée par une autre application.".to_string()
        }
        _ => format!("La webcam ne répond plus. ({e})"),
    };
    let mut flux = MmapStream::with_buffers(&appareil, Type::VideoCapture, 3).map_err(panne)?;
    flux.set_timeout(Duration::from_secs(5));
    let debut = Instant::now();
    let mut filtre = Filtre::default();
    while !arret.load(Ordering::Relaxed) {
        let (octets, infos) = flux.next().map_err(panne)?;
        let utile = &octets[..(infos.bytesused as usize).min(octets.len())];
        // Une image abîmée n'arrête pas la lecture.
        let Some(gris) = codebarres::en_gris(
            &format.fourcc.repr,
            utile,
            format.width,
            format.height,
            format.stride,
        ) else {
            continue;
        };
        let lu = codebarres::lire(&gris);
        if let Ok(mut place) = image.lock() {
            *place = Some(gris);
        }
        if let Some(isbn) = lu
            && filtre.accepter(&isbn, debut.elapsed().as_secs_f64())
            && envoi.send(Ok(isbn)).is_err()
        {
            break;
        }
    }
    Ok(())
}
