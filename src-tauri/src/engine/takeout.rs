//! Résolution des fichiers compagnons (sidecars) : JSON Google Takeout et XMP.
//!
//! Variantes Takeout gérées :
//! - `photo.jpg.json`, `photo.json` (ancien format)
//! - `photo.jpg.supplemental-metadata.json` et toutes ses troncatures
//!   (`.supplemental-metadat.json`, `.supplemental-meta.json`, `.supp.json`…)
//! - troncature du nom complet à ~51 caractères
//! - doublons : `photo(1).jpg` ↔ `photo.jpg(1).json` / `photo.jpg.supplemental-metadata(1).json`
//! - retouches : `photo-modifié.jpg` / `photo-edited.jpg` ↔ JSON de `photo.jpg`
//! - Live Photos : `IMG_1234.MP4` ↔ `IMG_1234.HEIC.json`

use std::collections::HashMap;
use std::path::{Path, PathBuf};

const SUPPLEMENTAL: &str = "supplemental-metadata";
/// Au-delà de cette longueur, Takeout a pu tronquer le nom du JSON.
const TRUNCATION_THRESHOLD: usize = 46;

const EDITED_SUFFIXES: &[&str] = &[
    "-edited",
    "-modifié",
    "-modifie\u{301}",
    "-modifie",
    "-bearbeitet",
    "-editado",
    "-modificato",
    "-bewerkt",
    "-redigeret",
    "-redigerad",
    "-muokattu",
    "-edytowane",
    "-upraveno",
    "-編集済み",
];

/// Sépare un suffixe de doublon `(n)` final : `photo(1)` → (`photo`, Some(1)).
pub fn split_dup(s: &str) -> (&str, Option<u32>) {
    if let Some(stripped) = s.strip_suffix(')') {
        if let Some(open) = stripped.rfind('(') {
            let digits = &stripped[open + 1..];
            if !digits.is_empty() && digits.len() <= 4 && digits.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(n) = digits.parse() {
                    return (&s[..open], Some(n));
                }
            }
        }
    }
    (s, None)
}

fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}

/// Retire un suffixe de retouche (`-edited`, `-modifié`…) du radical.
pub fn strip_edited(stem: &str) -> Option<&str> {
    let lower = stem.to_lowercase();
    EDITED_SUFFIXES.iter().find_map(|suf| {
        if lower.ends_with(suf) && lower.len() == stem.len() {
            Some(&stem[..stem.len() - suf.len()])
        } else if lower.ends_with(suf) {
            // to_lowercase a pu changer la longueur en octets : on retombe sur une comparaison en caractères.
            let n = suf.chars().count();
            let cut = stem.char_indices().rev().nth(n - 1).map(|(i, _)| i)?;
            Some(&stem[..cut])
        } else {
            None
        }
    })
}

#[derive(Debug, Clone)]
struct JsonEntry {
    target: String,
    dup: Option<u32>,
    name_len: usize,
    path: PathBuf,
}

/// Analyse un nom de JSON Takeout → (cible probable en minuscules, numéro de doublon).
fn parse_json_name(name: &str) -> Option<(String, Option<u32>)> {
    let lower = name.to_lowercase();
    let base = lower.strip_suffix(".json")?;
    let (base, dup) = split_dup(base);
    let target = match base.rsplit_once('.') {
        Some((head, tail)) if !head.is_empty() && (tail.is_empty() || (tail.len() >= 2 && SUPPLEMENTAL.starts_with(tail))) => head,
        _ => base,
    };
    if target.is_empty() || target == "metadata" || target.starts_with("print-subscriptions") {
        return None;
    }
    Some((target.to_string(), dup))
}

#[derive(Debug, Default)]
pub struct SidecarIndex {
    exact: HashMap<(PathBuf, String, Option<u32>), PathBuf>,
    /// Cible sans extension (Live Photos : `img_1234.heic` → `img_1234`).
    by_stem: HashMap<(PathBuf, String, Option<u32>), PathBuf>,
    long: HashMap<PathBuf, Vec<JsonEntry>>,
    xmp: HashMap<(PathBuf, String), PathBuf>,
}

impl SidecarIndex {
    pub fn build(paths: &[PathBuf]) -> Self {
        let mut idx = SidecarIndex::default();
        for p in paths {
            let (Some(dir), Some(name)) = (p.parent(), p.file_name().and_then(|n| n.to_str())) else {
                continue;
            };
            let lower = name.to_lowercase();
            if lower.ends_with(".xmp") {
                idx.xmp.insert((dir.to_path_buf(), lower), p.clone());
                continue;
            }
            let Some((target, dup)) = parse_json_name(name) else { continue };
            let key = (dir.to_path_buf(), target.clone(), dup);
            idx.exact.entry(key).or_insert_with(|| p.clone());
            let (tstem, text) = split_ext(&target);
            if !text.is_empty() {
                idx.by_stem
                    .entry((dir.to_path_buf(), tstem.to_string(), dup))
                    .or_insert_with(|| p.clone());
            }
            let name_len = name.chars().count();
            if name_len >= TRUNCATION_THRESHOLD {
                idx.long.entry(dir.to_path_buf()).or_default().push(JsonEntry {
                    target,
                    dup,
                    name_len,
                    path: p.clone(),
                });
            }
        }
        idx
    }

    pub fn is_empty(&self) -> bool {
        self.exact.is_empty() && self.xmp.is_empty()
    }

    /// Trouve le JSON Takeout correspondant à un média.
    pub fn takeout_json(&self, media: &Path) -> Option<&Path> {
        let dir = media.parent()?.to_path_buf();
        let name = media.file_name()?.to_str()?.to_lowercase();
        let (stem, ext) = split_ext(&name);
        let (base_stem, dup) = split_dup(stem);
        let unedited = strip_edited(base_stem);

        let get = |t: &str, d: Option<u32>| self.exact.get(&(dir.clone(), t.to_string(), d));

        // 1. Correspondance exacte du nom complet.
        if let Some(p) = get(&name, None) {
            return Some(p);
        }
        // 2. Doublon Takeout : photo(1).jpg ↔ photo.jpg(1).json
        if dup.is_some() {
            if let Some(p) = get(&format!("{base_stem}{ext}"), dup) {
                return Some(p);
            }
        }
        // 3. Retouche : photo-edited.jpg ↔ photo.jpg.json
        if let Some(orig) = unedited {
            if let Some(p) = get(&format!("{orig}{ext}"), dup).or_else(|| get(&format!("{orig}{ext}"), None)) {
                return Some(p);
            }
        }
        // 4. Ancien format sans extension : photo.json
        if let Some(p) = get(stem, None).or_else(|| dup.and_then(|_| get(base_stem, dup))) {
            return Some(p);
        }
        // 5. Nom tronqué par Takeout (noms longs).
        if let Some(list) = self.long.get(&dir) {
            let full_orig = format!("{}{ext}", unedited.unwrap_or(base_stem));
            let best = list
                .iter()
                .filter(|j| j.dup == dup && j.target.chars().count() >= 10)
                .filter(|j| full_orig.starts_with(&j.target) || name.starts_with(&j.target))
                .max_by_key(|j| (j.target.len(), j.name_len));
            if let Some(j) = best {
                return Some(&j.path);
            }
        }
        // 6. Live Photo : même radical, autre extension.
        let s = unedited.unwrap_or(base_stem);
        self.by_stem
            .get(&(dir.clone(), s.to_string(), dup))
            .or_else(|| self.by_stem.get(&(dir, s.to_string(), None)))
            .map(PathBuf::as_path)
    }

    /// Trouve le `.xmp` associé : `photo.jpg.xmp` ou `photo.xmp`.
    pub fn xmp(&self, media: &Path) -> Option<&Path> {
        let dir = media.parent()?.to_path_buf();
        let name = media.file_name()?.to_str()?.to_lowercase();
        let (stem, _) = split_ext(&name);
        self.xmp
            .get(&(dir.clone(), format!("{name}.xmp")))
            .or_else(|| self.xmp.get(&(dir, format!("{stem}.xmp"))))
            .map(PathBuf::as_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idx(names: &[&str]) -> SidecarIndex {
        let paths: Vec<PathBuf> = names.iter().map(|n| PathBuf::from("/t").join(n)).collect();
        SidecarIndex::build(&paths)
    }

    fn found(i: &SidecarIndex, media: &str) -> Option<String> {
        i.takeout_json(&PathBuf::from("/t").join(media))
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
    }

    #[test]
    fn exact_and_supplemental_variants() {
        let i = idx(&["a.jpg.json", "b.jpg.supplemental-metadata.json", "c.jpg.supplemental-metadat.json", "d.jpg.supplemental-meta.json", "e.jpg.supp.json", "f.json"]);
        assert_eq!(found(&i, "a.jpg").as_deref(), Some("a.jpg.json"));
        assert_eq!(found(&i, "b.jpg").as_deref(), Some("b.jpg.supplemental-metadata.json"));
        assert_eq!(found(&i, "c.jpg").as_deref(), Some("c.jpg.supplemental-metadat.json"));
        assert_eq!(found(&i, "d.jpg").as_deref(), Some("d.jpg.supplemental-meta.json"));
        assert_eq!(found(&i, "e.jpg").as_deref(), Some("e.jpg.supp.json"));
        assert_eq!(found(&i, "f.png").as_deref(), Some("f.json"));
        assert_eq!(found(&i, "zzz.jpg"), None);
    }

    #[test]
    fn duplicates_and_edited() {
        let i = idx(&["photo.jpg.json", "photo.jpg(1).json", "img.jpg.supplemental-metadata(2).json"]);
        assert_eq!(found(&i, "photo(1).jpg").as_deref(), Some("photo.jpg(1).json"));
        assert_eq!(found(&i, "photo.jpg").as_deref(), Some("photo.jpg.json"));
        assert_eq!(found(&i, "img(2).jpg").as_deref(), Some("img.jpg.supplemental-metadata(2).json"));
        assert_eq!(found(&i, "photo-edited.jpg").as_deref(), Some("photo.jpg.json"));
        assert_eq!(found(&i, "photo-modifié.jpg").as_deref(), Some("photo.jpg.json"));
        assert_eq!(found(&i, "photo-modifie\u{301}.jpg").as_deref(), Some("photo.jpg.json"));
        assert_eq!(found(&i, "PHOTO-EDITED.JPG").as_deref(), Some("photo.jpg.json"));
    }

    #[test]
    fn truncated_long_names() {
        // 47 caractères + .json = 51
        let media = "Screenshot_20190514-221530_Une_tres_longue_application.jpg";
        let json = "Screenshot_20190514-221530_Une_tres_longue_appl.json";
        let i = idx(&[json]);
        assert_eq!(found(&i, media).as_deref(), Some(json));
        // Un nom court ne doit pas matcher par préfixe.
        let i2 = idx(&["IMG_12.json"]);
        assert_eq!(found(&i2, "IMG_1234.jpg"), None);
    }

    #[test]
    fn live_photo_and_xmp() {
        let i = idx(&["IMG_1234.HEIC.json", "DSC_1.NEF.xmp", "DSC_2.xmp"]);
        assert_eq!(found(&i, "IMG_1234.MP4").as_deref(), Some("IMG_1234.HEIC.json"));
        assert!(i.xmp(Path::new("/t/DSC_1.NEF")).is_some());
        assert!(i.xmp(Path::new("/t/DSC_2.ARW")).is_some());
        assert!(i.xmp(Path::new("/t/DSC_3.ARW")).is_none());
    }

    #[test]
    fn dup_parsing() {
        assert_eq!(split_dup("photo(12)"), ("photo", Some(12)));
        assert_eq!(split_dup("photo(a)"), ("photo(a)", None));
        assert_eq!(split_dup("photo()"), ("photo()", None));
        assert_eq!(split_dup("photo"), ("photo", None));
    }
}
