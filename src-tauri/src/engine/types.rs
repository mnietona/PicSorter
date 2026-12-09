use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaType {
    Image,
    Video,
}

/// D'où vient la date retenue. L'ordre reflète la confiance (plus petit = meilleur).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DateSource {
    Exif,
    VideoMetadata,
    TakeoutJson,
    Xmp,
    FileName,
    FolderName,
    None,
}

impl DateSource {
    pub fn label(self) -> &'static str {
        match self {
            DateSource::Exif => "exif",
            DateSource::VideoMetadata => "video_metadata",
            DateSource::TakeoutJson => "takeout_json",
            DateSource::Xmp => "xmp",
            DateSource::FileName => "file_name",
            DateSource::FolderName => "folder_name",
            DateSource::None => "none",
        }
    }
}

/// Précision de la date trouvée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Precision {
    Second,
    Day,
    Month,
    Year,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoundDate {
    pub dt: NaiveDateTime,
    pub precision: Precision,
    pub source: DateSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// Classé dans l'arborescence datée.
    Dated,
    /// Rangé dans `_Sans_Date/`.
    Undated,
    /// Doublon exact (isolé ou ignoré).
    Duplicate,
    /// Mini-image < seuil (isolée ou ignorée).
    Thumbnail,
    /// Illisible / corrompu / échec de transfert.
    Error,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Dated => "date",
            Status::Undated => "sans_date",
            Status::Duplicate => "doublon",
            Status::Thumbnail => "miniature",
            Status::Error => "erreur",
        }
    }
}

/// Une ligne du journal / du rapport CSV.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub source: String,
    /// Chemin absolu de destination (None = laissé en place).
    pub destination: Option<String>,
    /// Chemin relatif à la destination, séparateur `/` (pour l'aperçu).
    pub relative: Option<String>,
    pub media_type: Option<MediaType>,
    pub size: u64,
    /// Date retenue au format `AAAA-MM-JJ HH:mm:ss`.
    pub date: Option<String>,
    pub date_source: DateSource,
    pub hash: Option<String>,
    pub status: Status,
    /// Pour un doublon : fichier conservé.
    pub duplicate_of: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Counters {
    pub detected: u64,
    pub dated: u64,
    pub undated: u64,
    pub duplicates: u64,
    pub thumbnails: u64,
    pub errors: u64,
    /// Fichiers non médias ignorés (documents, sidecars…).
    pub skipped: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Scan,
    Analyze,
    Dedup,
    Transfer,
    Report,
    Done,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub phase: Phase,
    pub done: u64,
    pub total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub elapsed_ms: u64,
    pub current: Option<String>,
    pub counters: Counters,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub source: String,
    pub destination: String,
    pub dry_run: bool,
    pub cancelled: bool,
    pub elapsed_ms: u64,
    pub bytes_total: u64,
    pub counters: Counters,
    pub report_path: Option<String>,
    pub entries: Vec<LogEntry>,
}
