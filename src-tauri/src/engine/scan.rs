//! Parcours du disque, exclusion des fichiers système et détection des médias.

use super::types::MediaType;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Noms (insensibles à la casse) de fichiers / dossiers système à ignorer.
const SYSTEM_NAMES: &[&str] = &[
    ".ds_store",
    "thumbs.db",
    "ehthumbs.db",
    "desktop.ini",
    "$recycle.bin",
    "recycler",
    ".trashes",
    ".trash",
    ".spotlight-v100",
    ".fseventsd",
    ".temporaryitems",
    ".documentrevisions-v100",
    "system volume information",
    ".picasa.ini",
    "picasa.ini",
];

pub const IMAGE_EXT: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "heic", "heif", "hif", "webp", "avif", "gif", "bmp",
    "dib", "tif", "tiff", "psd", "psb", "jxl", "jp2", "cr2", "cr3", "crw", "nef", "nrw", "arw",
    "srf", "sr2", "dng", "orf", "rw2", "raf", "pef", "srw", "x3f", "erf", "kdc", "mrw", "3fr",
    "iiq", "rwl",
];

pub const VIDEO_EXT: &[&str] = &[
    "mp4", "m4v", "mov", "qt", "mkv", "webm", "avi", "3gp", "3g2", "wmv", "asf", "flv", "f4v",
    "mts", "m2ts", "m2t", "mpg", "mpeg", "mpe", "vob", "ogv", "divx", "dv", "insv",
];

/// Formats à signature binaire simple : si l'extension l'annonce mais que les
/// magic bytes ne correspondent à rien, le fichier est considéré comme corrompu.
const STRICT_SIGNATURE_EXT: &[&str] = &["jpg", "jpeg", "jpe", "jfif", "png", "gif", "bmp", "webp"];

/// Extensions qui ne peuvent pas être des médias : pas besoin de lire leurs magic bytes.
const NON_MEDIA_EXT: &[&str] = &[
    "json", "xmp", "txt", "md", "rtf", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt",
    "ods", "csv", "xml", "html", "htm", "css", "js", "mjs", "ts", "tsx", "jsx", "py", "rs", "c",
    "h", "cpp", "java", "sh", "bat", "ps1", "exe", "dll", "sys", "msi", "dmg", "pkg", "app",
    "iso", "zip", "rar", "7z", "gz", "tar", "bz2", "xz", "mp3", "wav", "flac", "m4a", "aac", "ogg",
    "wma", "opus", "ini", "log", "plist", "db", "sqlite", "lnk", "url", "ico", "icns", "svg",
    "ttf", "otf", "woff", "woff2", "aae", "thm", "lrv", "dat", "tmp", "bak", "cfg", "conf",
];

pub fn ext_lower(path: &Path) -> Option<String> {
    path.extension()
        .and_then(OsStr::to_str)
        .map(|e| e.to_ascii_lowercase())
        .filter(|e| !e.is_empty())
}

/// Vrai pour un fichier ou dossier système à ignorer (AppleDouble `._*` inclus).
pub fn is_system_name(name: &str) -> bool {
    if name.starts_with("._") {
        return true;
    }
    let lower = name.to_lowercase();
    SYSTEM_NAMES.contains(&lower.as_str())
}

/// Résultat du parcours : fichiers à analyser + sidecars + erreurs d'accès.
#[derive(Debug, Default)]
pub struct ScanResult {
    pub files: Vec<(PathBuf, u64)>,
    pub sidecars: Vec<PathBuf>,
    pub errors: Vec<(String, String)>,
    pub skipped: u64,
}

/// Parcourt `root` récursivement, sans suivre les liens symboliques, en
/// sautant les dossiers système et le sous-arbre `exclude` (destination).
pub fn scan(
    root: &Path,
    exclude: Option<&Path>,
    cancel: &dyn Fn() -> bool,
    mut tick: impl FnMut(u64),
) -> ScanResult {
    let mut out = ScanResult::default();
    let walker = WalkDir::new(root)
        .follow_links(false)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            let name = e.file_name().to_string_lossy();
            if is_system_name(&name) {
                return false;
            }
            !matches!(exclude, Some(ex) if e.path() == ex)
        });

    let mut seen: u64 = 0;
    for entry in walker {
        if cancel() {
            break;
        }
        let entry = match entry {
            Ok(e) => e,
            Err(err) => {
                let path = err
                    .path()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| root.display().to_string());
                out.errors.push((path, format!("accès impossible : {err}")));
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        seen += 1;
        if seen % 256 == 0 {
            tick(seen);
        }
        let path = entry.path().to_path_buf();
        match ext_lower(&path).as_deref() {
            Some("json") | Some("xmp") => {
                out.sidecars.push(path);
                out.skipped += 1;
                continue;
            }
            Some(e) if NON_MEDIA_EXT.contains(&e) => {
                out.skipped += 1;
                continue;
            }
            _ => {}
        }
        match entry.metadata() {
            Ok(md) => out.files.push((path, md.len())),
            Err(err) => out
                .errors
                .push((path.display().to_string(), format!("métadonnées illisibles : {err}"))),
        }
    }
    tick(seen);
    out
}

/// Verdict de la détection d'un fichier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detection {
    /// Média reconnu ; extension réelle détectée (si magic bytes).
    Media(MediaType, Option<&'static str>),
    /// Extension média mais contenu illisible / incohérent.
    Corrupt(MediaType, String),
    NotMedia,
}

fn read_head(path: &Path, n: usize) -> std::io::Result<Vec<u8>> {
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; n];
    let mut read = 0;
    while read < n {
        let k = f.read(&mut buf[read..])?;
        if k == 0 {
            break;
        }
        read += k;
    }
    buf.truncate(read);
    Ok(buf)
}

fn is_mpeg_ts(head: &[u8]) -> bool {
    // TS : paquets de 188 octets (sync 0x47) ; M2TS : 192 octets avec préfixe de 4 octets.
    (head.len() > 188 && head[0] == 0x47 && head[188] == 0x47)
        || (head.len() > 196 && head[4] == 0x47 && head[196] == 0x47)
}

/// Détecte un média par magic bytes (`infer`), avec l'extension en secours.
pub fn detect(path: &Path) -> std::io::Result<Detection> {
    let head = read_head(path, 8192)?;
    let ext = ext_lower(path);
    let ext_kind = ext.as_deref().and_then(|e| {
        if IMAGE_EXT.contains(&e) {
            Some(MediaType::Image)
        } else if VIDEO_EXT.contains(&e) {
            Some(MediaType::Video)
        } else {
            None
        }
    });

    if head.is_empty() {
        return Ok(match ext_kind {
            Some(k) => Detection::Corrupt(k, "fichier vide (0 octet)".into()),
            None => Detection::NotMedia,
        });
    }

    if let Some(t) = infer::get(&head) {
        match t.matcher_type() {
            infer::MatcherType::Image if !matches!(t.extension(), "ico" | "cur") => {
                // Les RAW TIFF (cr2, nef, arw, dng…) sont vus comme « tif » : on garde l'extension d'origine.
                return Ok(Detection::Media(MediaType::Image, Some(t.extension())));
            }
            infer::MatcherType::Video => {
                return Ok(Detection::Media(MediaType::Video, Some(t.extension())));
            }
            _ => {}
        }
    }

    match (ext.as_deref(), ext_kind) {
        (Some("mts" | "m2ts" | "m2t"), _) => Ok(if is_mpeg_ts(&head) {
            Detection::Media(MediaType::Video, None)
        } else {
            Detection::Corrupt(MediaType::Video, "flux MPEG-TS invalide".into())
        }),
        (Some(e), Some(k)) if STRICT_SIGNATURE_EXT.contains(&e) => Ok(Detection::Corrupt(
            k,
            "signature binaire invalide (fichier corrompu ?)".into(),
        )),
        (_, Some(k)) => Ok(Detection::Media(k, None)),
        _ => Ok(Detection::NotMedia),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::fixtures;

    #[test]
    fn system_names() {
        assert!(is_system_name(".DS_Store"));
        assert!(is_system_name("._IMG_0001.JPG"));
        assert!(is_system_name("Thumbs.db"));
        assert!(is_system_name("$RECYCLE.BIN"));
        assert!(is_system_name("System Volume Information"));
        assert!(!is_system_name("IMG_0001.JPG"));
        assert!(!is_system_name(".hidden_photo.jpg"));
    }

    #[test]
    fn detects_by_magic_bytes_without_extension() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sans_extension");
        std::fs::write(&p, fixtures::jpeg_with_exif(Some("2020:01:02 03:04:05"), 20_000, 1)).unwrap();
        assert_eq!(detect(&p).unwrap(), Detection::Media(MediaType::Image, Some("jpg")));
    }

    #[test]
    fn detects_uppercase_and_wrong_extension() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("VIDEO.JPG");
        std::fs::write(&p, fixtures::mp4(Some(3_000_000_000), 4_000, 2)).unwrap();
        assert!(matches!(detect(&p).unwrap(), Detection::Media(MediaType::Video, _)));
    }

    #[test]
    fn corrupt_and_empty_and_non_media() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("casse.jpg");
        std::fs::write(&bad, b"ceci n'est pas une image").unwrap();
        assert!(matches!(detect(&bad).unwrap(), Detection::Corrupt(MediaType::Image, _)));
        let empty = dir.path().join("vide.mp4");
        std::fs::write(&empty, b"").unwrap();
        assert!(matches!(detect(&empty).unwrap(), Detection::Corrupt(MediaType::Video, _)));
        let txt = dir.path().join("notes");
        std::fs::write(&txt, b"hello").unwrap();
        assert_eq!(detect(&txt).unwrap(), Detection::NotMedia);
    }

    #[test]
    fn scan_skips_system_files_and_excluded_dir() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join(".DS_Store"), b"x").unwrap();
        std::fs::write(root.join("._a.jpg"), b"x").unwrap();
        std::fs::write(root.join("a.jpg"), b"x").unwrap();
        std::fs::write(root.join("a.jpg.json"), b"{}").unwrap();
        std::fs::write(root.join("doc.pdf"), b"x").unwrap();
        std::fs::create_dir(root.join(".Spotlight-V100")).unwrap();
        std::fs::write(root.join(".Spotlight-V100/b.jpg"), b"x").unwrap();
        std::fs::create_dir(root.join("out")).unwrap();
        std::fs::write(root.join("out/c.jpg"), b"x").unwrap();
        let excl = root.join("out");
        let r = scan(root, Some(&excl), &|| false, |_| {});
        let names: Vec<_> = r.files.iter().map(|(p, _)| p.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(names, vec!["a.jpg"]);
        assert_eq!(r.sidecars.len(), 1);
        assert_eq!(r.skipped, 2);
    }
}
