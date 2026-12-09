//! Cascade stricte d'extraction de la vraie date de prise de vue.
//!
//! 1. Métadonnées embarquées (EXIF / conteneur vidéo) via `nom-exif`
//! 2. Sidecars : JSON Google Takeout puis XMP
//! 3. Motif de date dans le nom du fichier puis du dossier parent
//!
//! La date système (mtime / ctime) n'est JAMAIS utilisée.

use super::takeout::SidecarIndex;
use super::types::{DateSource, FoundDate, MediaType, Precision};
use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use nom_exif::{EntryValue, Exif, ExifTag, MediaKind, MediaParser, MediaSource, TrackInfoTag};
use once_cell::sync::Lazy;
use regex::Regex;
use std::path::Path;

const MAX_SIDECAR_BYTES: u64 = 4 * 1024 * 1024;

/// Année plausible : 1970 ≤ année ≤ année courante + 1.
pub fn plausible(dt: &NaiveDateTime) -> bool {
    let max = Local::now().year() + 1;
    (1970..=max).contains(&dt.year())
}

fn utc_to_local(dt: DateTime<Utc>) -> NaiveDateTime {
    Local.from_utc_datetime(&dt.naive_utc()).naive_local()
}

fn entry_dt(v: &EntryValue, utc_naive: bool) -> Option<NaiveDateTime> {
    let dt = match v.as_datetime() {
        // Heure UTC du conteneur (mvhd) → heure locale ; un fuseau explicite
        // (com.apple.quicktime.creationdate) garde l'heure murale de la prise de vue.
        Some(nom_exif::ExifDateTime::Aware(a)) if utc_naive && a.offset().local_minus_utc() == 0 => {
            utc_to_local(a.with_timezone(&Utc))
        }
        Some(d) => d.into_naive(),
        None => parse_loose(v.as_str()?)?.0,
    };
    plausible(&dt).then_some(dt)
}

/// Lit la date embarquée (EXIF pour les images, `CreationTime` pour les vidéos).
pub fn embedded(path: &Path) -> Option<FoundDate> {
    // nom-exif est robuste (fuzzé) mais on protège quand même le tri d'un éventuel panic.
    std::panic::catch_unwind(|| embedded_inner(path)).ok().flatten()
}

fn embedded_inner(path: &Path) -> Option<FoundDate> {
    let ms = MediaSource::open(path).ok()?;
    let mut parser = MediaParser::new();
    match ms.kind() {
        MediaKind::Image => {
            let exif: Exif = parser.parse_exif(ms).ok()?.into();
            [ExifTag::DateTimeOriginal, ExifTag::CreateDate]
                .iter()
                .find_map(|t| exif.get(*t).and_then(|v| entry_dt(v, false)))
                .map(|dt| FoundDate { dt, precision: Precision::Second, source: DateSource::Exif })
        }
        MediaKind::Track => {
            let info = parser.parse_track(ms).ok()?;
            // Les conteneurs MP4/MOV stockent l'heure en UTC → conversion en heure locale.
            info.get(TrackInfoTag::CreateDate)
                .and_then(|v| entry_dt(v, true))
                .map(|dt| FoundDate { dt, precision: Precision::Second, source: DateSource::VideoMetadata })
        }
    }
}

fn read_small(path: &Path) -> Option<String> {
    let md = std::fs::metadata(path).ok()?;
    if md.len() > MAX_SIDECAR_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn json_timestamp(v: &serde_json::Value, key: &str) -> Option<i64> {
    let ts = v.get(key)?.get("timestamp")?;
    match ts {
        serde_json::Value::String(s) => s.trim().parse().ok(),
        serde_json::Value::Number(n) => n.as_i64(),
        _ => None,
    }
}

/// Date d'un JSON Takeout : `photoTakenTime` puis `creationTime` (timestamps UTC).
pub fn takeout_json_date(json: &Path) -> Option<FoundDate> {
    let text = read_small(json)?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    ["photoTakenTime", "creationTime"].iter().find_map(|k| {
        let ts = json_timestamp(&v, k).filter(|t| *t > 0)?;
        let dt = utc_to_local(DateTime::<Utc>::from_timestamp(ts, 0)?);
        plausible(&dt).then_some(FoundDate { dt, precision: Precision::Second, source: DateSource::TakeoutJson })
    })
}

static XMP_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)(?:exif:DateTimeOriginal|photoshop:DateCreated|xmp:CreateDate|exif:DateTimeDigitized)\s*(?:=\s*["']|>)\s*([0-9][0-9:\-T .+Z]*)"#).unwrap()
});

pub fn xmp_date(xmp: &Path) -> Option<FoundDate> {
    let text = read_small(xmp)?;
    XMP_RE.captures_iter(&text).find_map(|c| {
        let (dt, precision) = parse_loose(c.get(1)?.as_str())?;
        plausible(&dt).then_some(FoundDate { dt, precision, source: DateSource::Xmp })
    })
}

/// Analyse souple : `2019:05:03 14:22:10`, `2019-05-03T14:22:10.123+02:00`, `2019-05-03`.
pub fn parse_loose(s: &str) -> Option<(NaiveDateTime, Precision)> {
    let s = s.trim();
    let digits: String = s.chars().take(19).collect();
    let norm: String = digits
        .chars()
        .enumerate()
        .map(|(i, c)| match (i, c) {
            (4 | 7, ':' | '/' | '.') => '-',
            (10, 'T' | 't') => ' ',
            _ => c,
        })
        .collect();
    if let Ok(dt) = NaiveDateTime::parse_from_str(&norm, "%Y-%m-%d %H:%M:%S") {
        return Some((dt, Precision::Second));
    }
    let d: String = norm.chars().take(10).collect();
    NaiveDate::parse_from_str(&d, "%Y-%m-%d")
        .ok()
        .map(|d| (d.and_time(NaiveTime::MIN), Precision::Day))
}

static NAME_DT_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?:^|\D)((?:19|20)\d{2})[-_.]?(\d{2})[-_.]?(\d{2})[-_ T.]{0,3}(\d{2})[-_.:h]?(\d{2})[-_.:m]?(\d{2})").unwrap()
});
static NAME_D_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?:^|\D)((?:19|20)\d{2})[-_.]?(\d{2})[-_.]?(\d{2})(?:\D|$)").unwrap());
static FOLDER_YM_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?:^|\D)((?:19|20)\d{2})[-_. ](\d{2})(?:\D|$)").unwrap());
static FOLDER_Y_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:photos from |photos de |photos du |fotos de |fotos aus |fotos van |photos )?((?:19|20)\d{2})$").unwrap()
});
static MONTH_ONLY_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(0[1-9]|1[0-2])(?:\D.*)?$").unwrap());

fn ymd(y: &str, m: &str, d: &str) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)
}

/// Date extraite d'un nom (`IMG_20220814_162205`, `PXL_20220814_162205123`,
/// `VID-20220814-WA0003`, `2022-08-14 16.22.05`, `Screenshot_2022-08-14-16-22-05`…).
pub fn from_name(name: &str) -> Option<(NaiveDateTime, Precision)> {
    for c in NAME_DT_RE.captures_iter(name) {
        if let Some(date) = ymd(&c[1], &c[2], &c[3]) {
            if let Some(t) = NaiveTime::from_hms_opt(c[4].parse().ok()?, c[5].parse().ok()?, c[6].parse().ok()?) {
                let dt = date.and_time(t);
                if plausible(&dt) {
                    return Some((dt, Precision::Second));
                }
            }
        }
    }
    for c in NAME_D_RE.captures_iter(name) {
        if let Some(date) = ymd(&c[1], &c[2], &c[3]) {
            let dt = date.and_time(NaiveTime::MIN);
            if plausible(&dt) {
                return Some((dt, Precision::Day));
            }
        }
    }
    None
}

/// Date tirée des dossiers parents (`2019-07-14 Vacances`, `2019/07`, `Photos from 2019`).
pub fn from_folders(path: &Path) -> Option<(NaiveDateTime, Precision)> {
    let parent = path.parent()?;
    let pname = parent.file_name()?.to_string_lossy();
    if let Some(r) = from_name(&pname) {
        return Some(r);
    }
    let mk = |y: &str, m: u32| -> Option<(NaiveDateTime, Precision)> {
        let dt = NaiveDate::from_ymd_opt(y.parse().ok()?, m, 1)?.and_time(NaiveTime::MIN);
        plausible(&dt).then_some((dt, Precision::Month))
    };
    if let Some(c) = FOLDER_YM_RE.captures(&pname) {
        let m: u32 = c[2].parse().ok()?;
        if (1..=12).contains(&m) {
            if let Some(r) = mk(&c[1], m) {
                return Some(r);
            }
        }
    }
    if let Some(c) = FOLDER_Y_RE.captures(pname.trim()) {
        let dt = NaiveDate::from_ymd_opt(c[1].parse().ok()?, 1, 1)?.and_time(NaiveTime::MIN);
        return plausible(&dt).then_some((dt, Precision::Year));
    }
    // Arborescence `2019/07/IMG.jpg`
    if let Some(c) = MONTH_ONLY_RE.captures(&pname) {
        let gp = parent.parent()?.file_name()?.to_string_lossy();
        if let Some(y) = FOLDER_Y_RE.captures(gp.trim()) {
            return mk(&y[1], c[1].parse().ok()?);
        }
    }
    None
}

/// Applique la cascade complète.
pub fn resolve(
    path: &Path,
    _media: MediaType,
    sidecars: Option<&SidecarIndex>,
    use_names: bool,
) -> Option<FoundDate> {
    if let Some(d) = embedded(path) {
        return Some(d);
    }
    if let Some(idx) = sidecars {
        if let Some(d) = idx.takeout_json(path).and_then(takeout_json_date) {
            return Some(d);
        }
        if let Some(d) = idx.xmp(path).and_then(xmp_date) {
            return Some(d);
        }
    }
    if use_names {
        let name = path.file_stem()?.to_string_lossy();
        if let Some((dt, precision)) = from_name(&name) {
            return Some(FoundDate { dt, precision, source: DateSource::FileName });
        }
        if let Some((dt, precision)) = from_folders(path) {
            return Some(FoundDate { dt, precision, source: DateSource::FolderName });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::fixtures;
    use chrono::Timelike;

    fn dt(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    #[test]
    fn filename_patterns() {
        let cases = [
            ("IMG_20220814_162205", "2022-08-14 16:22:05", Precision::Second),
            ("PXL_20220814_162205123", "2022-08-14 16:22:05", Precision::Second),
            ("VID_20220814_162205", "2022-08-14 16:22:05", Precision::Second),
            ("Screenshot_2022-08-14-16-22-05", "2022-08-14 16:22:05", Precision::Second),
            ("2022-08-14 16.22.05", "2022-08-14 16:22:05", Precision::Second),
            ("VID-20220814-WA0003", "2022-08-14 00:00:00", Precision::Day),
            ("IMG-20220814-WA0003", "2022-08-14 00:00:00", Precision::Day),
            ("Vacances 2022-08-14", "2022-08-14 00:00:00", Precision::Day),
        ];
        for (name, exp, p) in cases {
            assert_eq!(from_name(name), Some((dt(exp), p)), "{name}");
        }
        assert_eq!(from_name("DSC_0001"), None);
        assert_eq!(from_name("IMG_1234"), None);
        assert_eq!(from_name("photo_20221399"), None, "mois/jour invalides");
        assert_eq!(from_name("scan_18990101"), None, "année hors plage");
        assert_eq!(from_name("futur_29990101"), None);
    }

    #[test]
    fn folder_patterns() {
        let p = Path::new("/x/2019-07-14 Vacances à Nîmes/DSC_0001.JPG");
        assert_eq!(from_folders(p), Some((dt("2019-07-14 00:00:00"), Precision::Day)));
        let p = Path::new("/x/2018/03/DSC_0001.JPG");
        assert_eq!(from_folders(p), Some((dt("2018-03-01 00:00:00"), Precision::Month)));
        let p = Path::new("/Takeout/Google Photos/Photos from 2017/IMG_1.jpg");
        assert_eq!(from_folders(p), Some((dt("2017-01-01 00:00:00"), Precision::Year)));
        let p = Path::new("/x/Divers/IMG_1.jpg");
        assert_eq!(from_folders(p), None);
    }

    #[test]
    fn loose_parse() {
        assert_eq!(parse_loose("2019:05:03 14:22:10"), Some((dt("2019-05-03 14:22:10"), Precision::Second)));
        assert_eq!(parse_loose("2019-05-03T14:22:10.55+02:00"), Some((dt("2019-05-03 14:22:10"), Precision::Second)));
        assert_eq!(parse_loose("2019-05-03"), Some((dt("2019-05-03 00:00:00"), Precision::Day)));
        assert_eq!(parse_loose("0000:00:00 00:00:00"), None);
    }

    #[test]
    fn exif_and_video_dates() {
        let dir = tempfile::tempdir().unwrap();
        let jpg = dir.path().join("a.jpg");
        std::fs::write(&jpg, fixtures::jpeg_with_exif(Some("2021:06:15 10:20:30"), 20_000, 1)).unwrap();
        let d = embedded(&jpg).expect("exif");
        assert_eq!(d.source, DateSource::Exif);
        assert_eq!(d.dt, dt("2021-06-15 10:20:30"));

        let zero = dir.path().join("z.jpg");
        std::fs::write(&zero, fixtures::jpeg_with_exif(Some("0000:00:00 00:00:00"), 20_000, 2)).unwrap();
        assert!(embedded(&zero).is_none());

        let mp4 = dir.path().join("v.mp4");
        let secs_1904 = fixtures::unix_to_mp4(1_600_000_000);
        std::fs::write(&mp4, fixtures::mp4(Some(secs_1904), 30_000, 3)).unwrap();
        let d = embedded(&mp4).expect("video date");
        assert_eq!(d.source, DateSource::VideoMetadata);
        assert_eq!(d.dt, utc_to_local(DateTime::<Utc>::from_timestamp(1_600_000_000, 0).unwrap()));

        // Horodatage 0 dans un MP4 (= 1904) → rejeté.
        let mp4z = dir.path().join("z.mp4");
        std::fs::write(&mp4z, fixtures::mp4(Some(0), 30_000, 4)).unwrap();
        assert!(embedded(&mp4z).is_none());

        let junk = dir.path().join("junk.jpg");
        std::fs::write(&junk, b"\xFF\xD8\xFFgarbage").unwrap();
        assert!(embedded(&junk).is_none());
    }

    #[test]
    fn takeout_json_variants() {
        let dir = tempfile::tempdir().unwrap();
        let j = dir.path().join("x.json");
        std::fs::write(&j, r#"{"title":"x","photoTakenTime":{"timestamp":"1500000000"},"creationTime":{"timestamp":"1600000000"}}"#).unwrap();
        let d = takeout_json_date(&j).unwrap();
        assert_eq!(d.dt, utc_to_local(DateTime::<Utc>::from_timestamp(1_500_000_000, 0).unwrap()));
        std::fs::write(&j, r#"{"photoTakenTime":{"timestamp":"0"},"creationTime":{"timestamp":1600000000}}"#).unwrap();
        assert_eq!(takeout_json_date(&j).unwrap().dt.year(), 2020);
        std::fs::write(&j, r#"{"photoTakenTime":{"timest"#).unwrap();
        assert!(takeout_json_date(&j).is_none(), "JSON tronqué/invalide");
    }

    #[test]
    fn xmp_dates() {
        let dir = tempfile::tempdir().unwrap();
        let x = dir.path().join("a.xmp");
        std::fs::write(&x, r#"<rdf:Description exif:DateTimeOriginal="2016-02-29T08:09:10.00+01:00"/>"#).unwrap();
        let d = xmp_date(&x).unwrap();
        assert_eq!((d.dt.hour(), d.dt.day()), (8, 29));
        std::fs::write(&x, "<photoshop:DateCreated>2015-04-01</photoshop:DateCreated>").unwrap();
        assert_eq!(xmp_date(&x).unwrap().precision, Precision::Day);
    }

    #[test]
    fn never_uses_filesystem_dates() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("DSC_0042.jpg");
        std::fs::write(&p, fixtures::jpeg_with_exif(None, 20_000, 9)).unwrap();
        assert!(resolve(&p, MediaType::Image, None, true).is_none());
    }
}
