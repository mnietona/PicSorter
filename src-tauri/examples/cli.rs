//! Outil en ligne de commande pour valider le moteur sans interface :
//!   cargo run --release --example cli -- <source> <destination> [--dry-run] [--move] [--json sortie.json]
//!   cargo run --release --example cli -- --fixtures <dossier>   (génère des médias synthétiques)

use picsorter_lib::engine::{self, options::*};
use std::sync::atomic::AtomicBool;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--fixtures") {
        let dir = std::path::PathBuf::from(args.get(1).expect("dossier requis"));
        make_fixtures(&dir);
        return;
    }
    let mut opts = SortOptions {
        source: args.first().cloned().unwrap_or_default(),
        destination: args.get(1).cloned().unwrap_or_default(),
        ..Default::default()
    };
    opts.dry_run = args.iter().any(|a| a == "--dry-run");
    if args.iter().any(|a| a == "--move") {
        opts.transfer = TransferMode::Move;
    }
    let json_out = args.iter().position(|a| a == "--json").and_then(|i| args.get(i + 1)).cloned();
    let cancel = AtomicBool::new(false);
    match engine::run(&opts, &cancel, &|_| {}) {
        Ok(s) => {
            for e in &s.entries {
                println!(
                    "{:<10} {:<15} {:<20} {} -> {}",
                    e.status.label(),
                    e.date_source.label(),
                    e.date.clone().unwrap_or_default(),
                    e.source,
                    e.relative.clone().unwrap_or_else(|| "(laissé en place)".into())
                );
            }
            println!("{:?}", s.counters);
            if let Some(p) = json_out {
                std::fs::write(p, serde_json::to_string_pretty(&s).unwrap()).unwrap();
            }
        }
        Err(e) => {
            eprintln!("Erreur : {e}");
            std::process::exit(1);
        }
    }
}

fn make_fixtures(dir: &std::path::Path) {
    use engine::fixtures::*;
    let w = |rel: &str, data: Vec<u8>| {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, data).unwrap();
    };
    let exif = jpeg_with_exif(Some("2022:08:14 16:22:05"), 180_000, 1);
    w("DCIM/DSC001.JPG", exif.clone());
    w("DCIM/Copie de DSC001.JPG", exif);
    w("DCIM/DSC002.JPG", jpeg_with_exif(Some("2022:08:14 16:22:05"), 175_000, 2));
    w("DCIM/DSC003.JPG", jpeg_with_exif(Some("2022:08:14 16:22:05"), 176_000, 3));
    w("DCIM/DSC004.jpeg", jpeg_with_exif(Some("2023:12:24 19:45:00"), 210_000, 4));
    w("DCIM/MVI_0042.MP4", mp4(Some(unix_to_mp4(1_688_300_000)), 900_000, 5));
    w("Videos/clip_vacances.mov", mp4(Some(unix_to_mp4(1_627_000_000)), 1_200_000, 6));
    w("WhatsApp/IMG-20210704-WA0003.jpg", jpeg_with_exif(None, 90_000, 7));
    w("WhatsApp/VID-20210705-WA0001.mp4", mp4(None, 400_000, 8));
    w("Pixel/PXL_20240215_093012345.jpg", jpeg_with_exif(None, 160_000, 9));
    w("Takeout/Google Photos/Photos from 2019/IMG_1234.png", png(120_000, 10));
    w(
        "Takeout/Google Photos/Photos from 2019/IMG_1234.png.supplemental-metadat.json",
        br#"{"title":"IMG_1234.png","photoTakenTime":{"timestamp":"1563100000"}}"#.to_vec(),
    );
    w("Takeout/Google Photos/Photos from 2019/IMG_1234(1).png", png(121_000, 11));
    w(
        "Takeout/Google Photos/Photos from 2019/IMG_1234.png(1).json",
        br#"{"title":"IMG_1234.png","photoTakenTime":{"timestamp":"1563200000"}}"#.to_vec(),
    );
    w("Takeout/Google Photos/Photos from 2019/IMG_1234-modifié.png", png(122_000, 12));
    w(
        "Takeout/Google Photos/Photos from 2019/Screenshot_Capture_ecran_application_tres_longue.png",
        png(110_000, 17),
    );
    w(
        "Takeout/Google Photos/Photos from 2019/Screenshot_Capture_ecran_application_tres_lo.json",
        br#"{"photoTakenTime":{"timestamp":"1546300800"},"creationTime":{"timestamp":"1700000000"}}"#.to_vec(),
    );
    w("Divers/scan_famille.jpg", jpeg_with_exif(None, 95_000, 13));
    w("Divers/fichier_sans_extension", jpeg_with_exif(Some("2016:05:21 11:11:11"), 85_000, 14));
    w("Divers/Été à Nîmes ✨.jpg", jpeg_with_exif(Some("2018:07:14 21:30:00"), 99_000, 15));
    w("Cache/icon_cache.png", png(3_000, 16));
    w("Divers/photo_corrompue.jpg", b"\x00\x01\x02 secteur defectueux".to_vec());
    w(".DS_Store", b"\0".to_vec());
    w("DCIM/._DSC001.JPG", b"\0".to_vec());
    w("Divers/notes.txt", b"liste de courses".to_vec());
}
