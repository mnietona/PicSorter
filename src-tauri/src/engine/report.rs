//! Rapport d'audit `rapport_tri.csv` (UTF-8 avec BOM, séparateur `;` pour Excel FR).

use super::types::LogEntry;
use std::io::{self, BufWriter, Write};
use std::path::Path;

pub const HEADER: &[&str] = &[
    "source",
    "destination",
    "date_retenue",
    "source_date",
    "hash_blake3",
    "statut",
    "type",
    "taille_octets",
    "message",
];

/// Échappe un champ CSV et neutralise les injections de formules tableur.
pub fn field(s: &str) -> String {
    let mut v = s.to_string();
    if v.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        v.insert(0, '\'');
    }
    if v.contains([';', '"', '\n', '\r', ',']) {
        format!("\"{}\"", v.replace('"', "\"\""))
    } else {
        v
    }
}

pub fn write_csv(path: &Path, entries: &[LogEntry]) -> io::Result<()> {
    let f = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    let mut w = BufWriter::new(f);
    w.write_all("\u{FEFF}".as_bytes())?;
    writeln!(w, "{}", HEADER.join(";"))?;
    for e in entries {
        let media = match e.media_type {
            Some(super::types::MediaType::Image) => "image",
            Some(super::types::MediaType::Video) => "video",
            None => "",
        };
        let row = [
            field(&e.source),
            field(e.destination.as_deref().unwrap_or("")),
            field(e.date.as_deref().unwrap_or("")),
            e.date_source.label().to_string(),
            e.hash.clone().unwrap_or_default(),
            e.status.label().to_string(),
            media.to_string(),
            e.size.to_string(),
            field(e.message.as_deref().unwrap_or("")),
        ];
        writeln!(w, "{}", row.join(";"))?;
    }
    w.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping() {
        assert_eq!(field("simple"), "simple");
        assert_eq!(field("a;b"), "\"a;b\"");
        assert_eq!(field("dit \"oui\""), "\"dit \"\"oui\"\"\"");
        assert_eq!(field("=CMD()"), "'=CMD()");
        assert_eq!(field("été à Nîmes"), "été à Nîmes");
    }
}
