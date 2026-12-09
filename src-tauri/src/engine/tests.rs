//! Tests d'intégration du moteur complet sur une arborescence synthétique.

use super::fixtures::*;
use super::options::*;
use super::*;
use std::fs;

fn write(root: &Path, rel: &str, data: &[u8]) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}

fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("source");
    let dst = t.path().join("tri");
    fs::create_dir_all(&src).unwrap();
    let exif = jpeg_with_exif(Some("2022:08:14 16:22:05"), 40_000, 1);
    write(&src, "DSC001.JPG", &exif);
    write(&src, "Copie de DSC001.JPG", &exif); // doublon exact
    write(&src, "rafale/burst_a.jpg", &jpeg_with_exif(Some("2022:08:14 16:22:05"), 41_000, 2));
    write(&src, "rafale/burst_b.jpg", &jpeg_with_exif(Some("2022:08:14 16:22:05"), 42_000, 3));
    write(&src, "video.mp4", &mp4(Some(unix_to_mp4(1_577_880_000)), 50_000, 4));
    write(&src, "IMG_20190101_101010.jpg", &jpeg_with_exif(None, 30_000, 5));
    write(&src, "Takeout/photo.png", &png(30_000, 6));
    write(&src, "Takeout/photo.png.supplemental-metadat.json", br#"{"photoTakenTime":{"timestamp":"1262347200"}}"#);
    write(&src, "Takeout/photo(1).png", &png(31_000, 7));
    write(&src, "Takeout/photo.png(1).json", br#"{"photoTakenTime":{"timestamp":"1293883200"}}"#);
    write(&src, "sans_date.jpg", &jpeg_with_exif(None, 30_000, 8));
    write(&src, "sansextension", &jpeg_with_exif(Some("2015:03:03 03:03:03"), 30_000, 9));
    write(&src, "icone.png", &png(2_000, 10));
    write(&src, "corrompu.jpg", b"pas du tout un jpeg");
    write(&src, "été à Nîmes ünïcödé.jpg", &jpeg_with_exif(Some("2018:07:14 12:00:00"), 30_000, 11));
    write(&src, ".DS_Store", b"x");
    write(&src, "._DSC001.JPG", b"x");
    write(&src, "notes.txt", b"x");
    (t, src, dst)
}

fn opts(src: &Path, dst: &Path) -> SortOptions {
    SortOptions {
        source: src.display().to_string(),
        destination: dst.display().to_string(),
        ..Default::default()
    }
}

fn rel(s: &Summary, name: &str) -> Option<String> {
    s.entries
        .iter()
        .find(|e| Path::new(&e.source).file_name().unwrap().to_string_lossy() == name)
        .and_then(|e| e.relative.clone())
}

fn entry<'a>(s: &'a Summary, name: &str) -> &'a LogEntry {
    s.entries
        .iter()
        .find(|e| Path::new(&e.source).file_name().unwrap().to_string_lossy() == name)
        .unwrap_or_else(|| panic!("{name} absent"))
}

#[test]
fn full_copy_run() {
    let (_t, src, dst) = setup();
    let cancel = AtomicBool::new(false);
    let s = run(&opts(&src, &dst), &cancel, &|_| {}).unwrap();

    assert!(!s.cancelled);
    assert_eq!(s.counters.detected, 13, "{:#?}", s.counters);
    assert_eq!(s.counters.duplicates, 1);
    assert_eq!(s.counters.thumbnails, 1);
    assert_eq!(s.counters.errors, 1);
    assert_eq!(s.counters.undated, 1);
    assert_eq!(s.counters.dated, 9);

    // Doublon : un seul exemplaire classé, l'autre dans _Doublons
    let a = entry(&s, "DSC001.JPG");
    let b = entry(&s, "Copie de DSC001.JPG");
    let (kept, dup) = if a.status == Status::Dated { (a, b) } else { (b, a) };
    assert_eq!(kept.relative.as_deref(), Some("2022/08 - Août/2022-08-14_16-22-05.jpg"));
    assert_eq!(dup.status, Status::Duplicate);
    assert!(dup.relative.as_deref().unwrap().starts_with("_Doublons/"));
    assert_eq!(kept.hash, dup.hash);

    // Rafale même seconde : suffixes _1, _2
    let mut burst: Vec<String> = ["burst_a.jpg", "burst_b.jpg"].iter().map(|n| rel(&s, n).unwrap()).collect();
    burst.sort();
    assert_eq!(burst, vec!["2022/08 - Août/2022-08-14_16-22-05_1.jpg", "2022/08 - Août/2022-08-14_16-22-05_2.jpg"]);

    assert_eq!(entry(&s, "video.mp4").date_source, DateSource::VideoMetadata);
    assert!(rel(&s, "video.mp4").unwrap().ends_with(".mp4"));
    assert_eq!(entry(&s, "IMG_20190101_101010.jpg").date_source, DateSource::FileName);
    assert_eq!(rel(&s, "IMG_20190101_101010.jpg").as_deref(), Some("2019/01 - Janvier/2019-01-01_10-10-10.jpg"));
    assert_eq!(entry(&s, "photo.png").date_source, DateSource::TakeoutJson);
    assert!(rel(&s, "photo.png").unwrap().starts_with("2010/01 - Janvier/2010-01-01_"));
    assert!(rel(&s, "photo(1).png").unwrap().starts_with("2011/01 - Janvier/2011-01-01_"));
    assert_eq!(rel(&s, "sans_date.jpg").as_deref(), Some("_Sans_Date/Images/sans_date.jpg"));
    assert_eq!(rel(&s, "sansextension").as_deref(), Some("2015/03 - Mars/2015-03-03_03-03-03.jpg"));
    assert_eq!(rel(&s, "icone.png").as_deref(), Some("_Miniatures_Ignorees/icone.png"));
    assert_eq!(rel(&s, "corrompu.jpg").as_deref(), Some("_Erreurs/corrompu.jpg"));
    assert_eq!(rel(&s, "été à Nîmes ünïcödé.jpg").as_deref(), Some("2018/07 - Juillet/2018-07-14_12-00-00.jpg"));

    // Fichiers réellement copiés, source intacte, rapport présent
    for e in &s.entries {
        if let Some(d) = &e.destination {
            assert!(Path::new(d).is_file(), "{d}");
            assert!(Path::new(&e.source).is_file(), "source préservée");
        }
    }
    let report = fs::read_to_string(dst.join(REPORT_NAME)).unwrap();
    assert_eq!(report.lines().count(), s.entries.len() + 1);
    assert!(report.contains("takeout_json"));
}

#[test]
fn dry_run_writes_nothing() {
    let (_t, src, dst) = setup();
    let cancel = AtomicBool::new(false);
    let s = run(&SortOptions { dry_run: true, ..opts(&src, &dst) }, &cancel, &|_| {}).unwrap();
    assert!(s.dry_run);
    assert!(!dst.exists(), "aucune écriture en simulation");
    assert!(s.report_path.is_none());
    assert!(rel(&s, "video.mp4").is_some(), "plan visible en simulation");
}

#[test]
fn move_mode_and_ignore_options() {
    let (_t, src, dst) = setup();
    let cancel = AtomicBool::new(false);
    let o = SortOptions {
        transfer: TransferMode::Move,
        duplicates: SetAside::Ignore,
        thumbnails: SetAside::Ignore,
        rename: false,
        layout: FolderLayout::YearMonth,
        ..opts(&src, &dst)
    };
    let s = run(&o, &cancel, &|_| {}).unwrap();
    // Les fichiers ignorés et en erreur restent dans la source
    assert!(src.join("icone.png").exists());
    assert!(src.join("corrompu.jpg").exists());
    let dup = s.entries.iter().find(|e| e.status == Status::Duplicate).unwrap();
    assert!(dup.destination.is_none() && Path::new(&dup.source).exists());
    // Les fichiers classés ont été déplacés, nom d'origine conservé
    assert!(!src.join("video.mp4").exists());
    assert_eq!(rel(&s, "IMG_20190101_101010.jpg").as_deref(), Some("2019/01/IMG_20190101_101010.jpg"));
    assert!(dst.join("2019/01/IMG_20190101_101010.jpg").is_file());
}

#[test]
fn rerun_is_idempotent_and_never_overwrites() {
    let (_t, src, dst) = setup();
    let cancel = AtomicBool::new(false);
    let first = run(&opts(&src, &dst), &cancel, &|_| {}).unwrap();
    let second = run(&opts(&src, &dst), &cancel, &|_| {}).unwrap();
    assert_eq!(second.counters.dated, 0, "tout est déjà présent");
    assert!(second.entries.iter().filter(|e| e.status == Status::Duplicate).count() >= first.counters.dated as usize);
    // Le premier rapport n'est pas écrasé
    assert!(dst.join("rapport_tri.csv").is_file());
    assert!(dst.join("rapport_tri_1.csv").is_file());
}

#[test]
fn destination_inside_source_is_skipped() {
    let (_t, src, _) = setup();
    let dst = src.join("Trié");
    let cancel = AtomicBool::new(false);
    let s1 = run(&opts(&src, &dst), &cancel, &|_| {}).unwrap();
    let s2 = run(&SortOptions { dry_run: true, ..opts(&src, &dst) }, &cancel, &|_| {}).unwrap();
    assert_eq!(s1.counters.detected, s2.counters.detected, "la destination n'est pas re-scannée");
}

#[test]
fn cancel_stops_cleanly() {
    let (_t, src, dst) = setup();
    let cancel = AtomicBool::new(true);
    let s = run(&opts(&src, &dst), &cancel, &|_| {}).unwrap();
    assert!(s.cancelled);
}

#[test]
fn invalid_inputs() {
    let cancel = AtomicBool::new(false);
    let t = tempfile::tempdir().unwrap();
    let p = t.path().display().to_string();
    let o = SortOptions { source: p.clone(), destination: p, ..Default::default() };
    assert!(run(&o, &cancel, &|_| {}).is_err());
    let o = SortOptions { source: "/nexiste/pas".into(), destination: "/tmp/x".into(), ..Default::default() };
    assert!(run(&o, &cancel, &|_| {}).is_err());
    assert!(run(&SortOptions::default(), &cancel, &|_| {}).is_err());
}

#[test]
fn empty_source_no_division_by_zero() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("vide");
    fs::create_dir(&src).unwrap();
    let cancel = AtomicBool::new(false);
    let s = run(&opts(&src, &t.path().join("out")), &cancel, &|_| {}).unwrap();
    assert_eq!(s.counters, Counters::default());
}

#[cfg(unix)]
#[test]
fn unreadable_file_is_reported_not_fatal() {
    use std::os::unix::fs::PermissionsExt;
    let (_t, src, dst) = setup();
    let p = src.join("secret.jpg");
    fs::write(&p, jpeg_with_exif(Some("2020:01:01 00:00:00"), 30_000, 99)).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::File::open(&p).is_ok() {
        return; // exécuté en root : test non pertinent
    }
    let cancel = AtomicBool::new(false);
    let s = run(&opts(&src, &dst), &cancel, &|_| {}).unwrap();
    let e = entry(&s, "secret.jpg");
    assert_eq!(e.status, Status::Error);
    assert_eq!(s.counters.dated, 9, "le reste du tri continue");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o644)).unwrap();
}
