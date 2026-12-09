use serde::{Deserialize, Serialize};

/// Copier (par défaut, protège les vieux disques) ou déplacer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TransferMode {
    #[default]
    Copy,
    Move,
}

/// Arborescence de destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum FolderLayout {
    /// `2022/08 - Août`
    #[default]
    YearMonthName,
    /// `2022/08`
    YearMonth,
    /// `2022`
    Year,
}

/// Ce que l'on fait d'un fichier écarté (doublon, mini-icône).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SetAside {
    /// Ranger dans un dossier dédié (`_Doublons/`, `_Miniatures_Ignorees/`).
    #[default]
    Isolate,
    /// Ne pas le transférer : il reste intact dans la source.
    Ignore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    #[default]
    Fr,
    En,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SortOptions {
    pub source: String,
    pub destination: String,
    pub transfer: TransferMode,
    pub dry_run: bool,
    pub layout: FolderLayout,
    /// Renommer en `AAAA-MM-JJ_HH-mm-ss.ext` (sinon conserver le nom d'origine).
    pub rename: bool,
    pub duplicates: SetAside,
    /// Filtre anti-polluants : images < `thumbnail_max_kb` Ko.
    pub thumbnail_filter: bool,
    pub thumbnails: SetAside,
    pub thumbnail_max_kb: u64,
    /// Lire les sidecars `.json` Google Takeout et `.xmp`.
    pub use_sidecars: bool,
    /// Utiliser les dates trouvées dans les noms de fichiers / dossiers.
    pub use_filename_dates: bool,
    pub language: Language,
}

impl Default for SortOptions {
    fn default() -> Self {
        Self {
            source: String::new(),
            destination: String::new(),
            transfer: TransferMode::Copy,
            dry_run: false,
            layout: FolderLayout::YearMonthName,
            rename: true,
            duplicates: SetAside::Isolate,
            thumbnail_filter: true,
            thumbnails: SetAside::Isolate,
            thumbnail_max_kb: 15,
            use_sidecars: true,
            use_filename_dates: true,
            language: Language::Fr,
        }
    }
}
