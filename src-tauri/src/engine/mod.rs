//! Moteur de tri PicSorter : scan → analyse → doublons → plan → transfert → rapport.

pub mod dates;
#[doc(hidden)]
pub mod fixtures;
pub mod options;
pub mod report;
pub mod scan;
pub mod takeout;
pub mod transfer;
pub mod types;

use options::{FolderLayout, Language, SetAside, SortOptions, TransferMode};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use takeout::SidecarIndex;
use transfer::TransferError;
use types::*;

pub const DIR_UNDATED: &str = "_Sans_Date";
pub const DIR_DUPLICATES: &str = "_Doublons";
pub const DIR_THUMBS: &str = "_Miniatures_Ignorees";
pub const DIR_ERRORS: &str = "_Erreurs";
pub const REPORT_NAME: &str = "rapport_tri.csv";

const MONTHS_FR: [&str; 12] = [
    "Janvier", "Février", "Mars", "Avril", "Mai", "Juin", "Juillet", "Août", "Septembre", "Octobre", "Novembre",
    "Décembre",
];
const MONTHS_EN: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December",
];

pub type ProgressFn<'a> = &'a (dyn Fn(Progress) + Sync);

#[derive(Debug, Clone)]
struct Item {
    path: PathBuf,
    size: u64,
    media: Option<MediaType>,
    /// Extension cible (minuscules, sans point).
    ext: Option<String>,
    date: Option<FoundDate>,
    status: Status,
    hash: Option<blake3::Hash>,
    dup_of: Option<String>,
    message: Option<String>,
    dest: Option<PathBuf>,
}

impl Item {
    fn error(path: PathBuf, size: u64, media: Option<MediaType>, msg: String) -> Self {
        Item {
            path,
            size,
            media,
            ext: None,
            date: None,
            status: Status::Error,
            hash: None,
            dup_of: None,
            message: Some(msg),
            dest: None,
        }
    }
}

#[derive(Default)]
struct LiveCounters {
    detected: AtomicU64,
    dated: AtomicU64,
    undated: AtomicU64,
    duplicates: AtomicU64,
    thumbnails: AtomicU64,
    errors: AtomicU64,
    skipped: AtomicU64,
}

impl LiveCounters {
    fn snapshot(&self) -> Counters {
        let g = |a: &AtomicU64| a.load(Ordering::Relaxed);
        Counters {
            detected: g(&self.detected),
            dated: g(&self.dated),
            undated: g(&self.undated),
            duplicates: g(&self.duplicates),
            thumbnails: g(&self.thumbnails),
            errors: g(&self.errors),
            skipped: g(&self.skipped),
        }
    }
}

struct Reporter<'a> {
    cb: ProgressFn<'a>,
    start: Instant,
    last: Mutex<Instant>,
}

impl<'a> Reporter<'a> {
    fn new(cb: ProgressFn<'a>) -> Self {
        let start = Instant::now();
        Reporter { cb, start, last: Mutex::new(start - Duration::from_secs(1)) }
    }
    fn elapsed_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
    #[allow(clippy::too_many_arguments)]
    fn emit(&self, force: bool, phase: Phase, done: u64, total: u64, bytes: (u64, u64), current: Option<&Path>, c: Counters) {
        if !force {
            let Ok(mut last) = self.last.try_lock() else { return };
            if last.elapsed() < Duration::from_millis(80) {
                return;
            }
            *last = Instant::now();
        }
        (self.cb)(Progress {
            phase,
            done,
            total,
            bytes_done: bytes.0,
            bytes_total: bytes.1,
            elapsed_ms: self.elapsed_ms(),
            current: current.map(|p| p.display().to_string()),
            counters: c,
        });
    }
}

/// Rend un chemin absolu et canonique même s'il n'existe pas encore.
pub fn absolutize(p: &Path) -> PathBuf {
    if let Ok(c) = std::fs::canonicalize(p) {
        return c;
    }
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(p)
    };
    let mut rest = Vec::new();
    let mut cur = abs.as_path();
    loop {
        if let Ok(c) = std::fs::canonicalize(cur) {
            return rest.iter().rev().fold(c, |acc: PathBuf, part| acc.join(part));
        }
        match (cur.parent(), cur.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                cur = parent;
            }
            _ => return abs,
        }
    }
}

fn month_dir(m: u32, layout: FolderLayout, lang: Language) -> Option<String> {
    let idx = (m.clamp(1, 12) - 1) as usize;
    match layout {
        FolderLayout::Year => None,
        FolderLayout::YearMonth => Some(format!("{m:02}")),
        FolderLayout::YearMonthName => {
            let name = match lang {
                Language::Fr => MONTHS_FR[idx],
                Language::En => MONTHS_EN[idx],
            };
            Some(format!("{m:02} - {name}"))
        }
    }
}

fn file_name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "fichier".into())
}

fn split_name(name: &str) -> (&str, Option<&str>) {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => (&name[..i], Some(&name[i + 1..])),
        _ => (name, None),
    }
}

fn ext_matches(ext: &str, media: MediaType) -> bool {
    match media {
        MediaType::Image => scan::IMAGE_EXT.contains(&ext),
        MediaType::Video => scan::VIDEO_EXT.contains(&ext),
    }
}

/// Planificateur de noms : garantit l'unicité (insensible à la casse) et
/// n'écrase jamais un fichier existant.
struct NamePlanner {
    taken: HashSet<String>,
}

impl NamePlanner {
    fn key(p: &Path) -> String {
        p.to_string_lossy().to_lowercase()
    }

    /// Candidats successifs : `nom.ext`, `nom_1.ext`, `nom_2.ext`…
    fn candidate(dir: &Path, stem: &str, ext: Option<&str>, n: u32) -> PathBuf {
        let base = if n == 0 { stem.to_string() } else { format!("{stem}_{n}") };
        match ext {
            Some(e) => dir.join(format!("{base}.{e}")),
            None => dir.join(base),
        }
    }

    /// Premier nom libre. `same_content` est appelé si un fichier existe déjà sur
    /// le disque : s'il renvoie vrai, le média est déjà présent (on renvoie Err(chemin)).
    fn reserve(
        &mut self,
        dir: &Path,
        stem: &str,
        ext: Option<&str>,
        mut same_content: impl FnMut(&Path) -> bool,
    ) -> Result<PathBuf, PathBuf> {
        for n in 0..u32::MAX {
            let p = Self::candidate(dir, stem, ext, n);
            let k = Self::key(&p);
            if self.taken.contains(&k) {
                continue;
            }
            if p.exists() {
                if same_content(&p) {
                    return Err(p);
                }
                continue;
            }
            self.taken.insert(k);
            return Ok(p);
        }
        unreachable!("espace de noms épuisé")
    }
}

fn same_file_content(item: &mut Item, other: &Path) -> bool {
    let Ok(md) = std::fs::metadata(other) else { return false };
    if !md.is_file() || md.len() != item.size {
        return false;
    }
    if item.hash.is_none() {
        item.hash = transfer::hash_file(&item.path).ok();
    }
    match (item.hash, transfer::hash_file(other)) {
        (Some(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn analyze_one(path: &Path, size: u64, opts: &SortOptions, sidecars: Option<&SidecarIndex>) -> Option<Item> {
    let ext = scan::ext_lower(path);
    match scan::detect(path) {
        Err(e) => {
            let media = ext.as_deref().and_then(|e| {
                if scan::IMAGE_EXT.contains(&e) {
                    Some(MediaType::Image)
                } else if scan::VIDEO_EXT.contains(&e) {
                    Some(MediaType::Video)
                } else {
                    None
                }
            });
            Some(Item::error(path.to_path_buf(), size, media, format!("lecture impossible : {e}")))
        }
        Ok(scan::Detection::NotMedia) => None,
        Ok(scan::Detection::Corrupt(k, msg)) => Some(Item::error(path.to_path_buf(), size, Some(k), msg)),
        Ok(scan::Detection::Media(kind, detected)) => {
            let target_ext = match (&ext, detected) {
                (Some(e), Some(d)) if !ext_matches(e, kind) => Some(d.to_string()),
                (Some(e), _) => Some(e.clone()),
                (None, Some(d)) => Some(d.to_string()),
                (None, None) => None,
            };
            let mut item = Item {
                path: path.to_path_buf(),
                size,
                media: Some(kind),
                ext: target_ext,
                date: None,
                status: Status::Undated,
                hash: None,
                dup_of: None,
                message: None,
                dest: None,
            };
            if kind == MediaType::Image && opts.thumbnail_filter && size < opts.thumbnail_max_kb.saturating_mul(1024) {
                item.status = Status::Thumbnail;
                item.message = Some(format!("image < {} Ko (cache / icône)", opts.thumbnail_max_kb));
                return Some(item);
            }
            item.date = dates::resolve(path, kind, sidecars, opts.use_filename_dates);
            item.status = if item.date.is_some() { Status::Dated } else { Status::Undated };
            Some(item)
        }
    }
}

fn validate(opts: &SortOptions) -> Result<(PathBuf, PathBuf), String> {
    if opts.source.trim().is_empty() {
        return Err("Aucun dossier source sélectionné.".into());
    }
    if opts.destination.trim().is_empty() {
        return Err("Aucun dossier de destination sélectionné.".into());
    }
    let src = std::fs::canonicalize(&opts.source).map_err(|e| format!("Source inaccessible : {e}"))?;
    if !src.is_dir() {
        return Err("La source doit être un dossier.".into());
    }
    let dst = absolutize(Path::new(&opts.destination));
    if dst == src {
        return Err("La destination doit être différente de la source.".into());
    }
    if dst.exists() && !dst.is_dir() {
        return Err("La destination existe et n'est pas un dossier.".into());
    }
    Ok((src, dst))
}

/// Lance un tri complet. Ne panique pas : toutes les erreurs par fichier sont journalisées.
pub fn run(opts: &SortOptions, cancel: &AtomicBool, cb: ProgressFn) -> Result<Summary, String> {
    let (src, dst) = validate(opts)?;
    if !opts.dry_run {
        std::fs::create_dir_all(&dst).map_err(|e| format!("Impossible de créer la destination : {e}"))?;
    }
    let rep = Reporter::new(cb);
    let live = LiveCounters::default();
    let is_cancelled = || cancel.load(Ordering::Relaxed);

    // 1. Parcours
    let exclude = dst.starts_with(&src).then(|| dst.clone());
    let scanned = scan::scan(&src, exclude.as_deref(), &is_cancelled, |n| {
        rep.emit(false, Phase::Scan, n, 0, (0, 0), None, live.snapshot())
    });
    live.skipped.store(scanned.skipped, Ordering::Relaxed);
    let sidecars = opts.use_sidecars.then(|| SidecarIndex::build(&scanned.sidecars));
    let sidecars = sidecars.as_ref().filter(|s| !s.is_empty());

    // 2. Analyse (parallèle)
    let total = scanned.files.len() as u64;
    let done = AtomicU64::new(0);
    let analyzed: Vec<Item> = scanned
        .files
        .par_iter()
        .filter_map(|(path, size)| {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let item = analyze_one(path, *size, opts, sidecars);
            match &item {
                None => {
                    live.skipped.fetch_add(1, Ordering::Relaxed);
                }
                Some(it) => {
                    live.detected.fetch_add(it.media.is_some() as u64, Ordering::Relaxed);
                    let c = match it.status {
                        Status::Dated => &live.dated,
                        Status::Undated => &live.undated,
                        Status::Thumbnail => &live.thumbnails,
                        _ => &live.errors,
                    };
                    c.fetch_add(1, Ordering::Relaxed);
                }
            }
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            rep.emit(false, Phase::Analyze, n, total, (0, 0), Some(path), live.snapshot());
            item
        })
        .collect();
    let mut items = analyzed;
    for (p, msg) in &scanned.errors {
        live.errors.fetch_add(1, Ordering::Relaxed);
        items.push(Item::error(PathBuf::from(p), 0, None, msg.clone()));
    }
    items.sort_by(|a, b| a.path.cmp(&b.path));

    // 3. Doublons exacts : taille identique puis blake3
    if !is_cancelled() {
        dedup(&mut items, cancel, &rep, &live);
    }

    // 4. Plan des destinations
    plan(&mut items, opts, &dst);

    // 5. Transfert
    let mut cancelled = is_cancelled();
    if !opts.dry_run && !cancelled {
        cancelled = execute(&mut items, opts, &dst, cancel, &rep, &live);
    }

    // 6. Rapport
    let entries: Vec<LogEntry> = items.iter().map(|i| to_entry(i, &dst)).collect();
    let counters = count(&entries, live.skipped.load(Ordering::Relaxed));
    let mut report_path = None;
    if !opts.dry_run {
        rep.emit(true, Phase::Report, 0, 1, (0, 0), None, counters);
        let (stem, ext) = split_name(REPORT_NAME);
        let mut planner = NamePlanner { taken: HashSet::new() };
        if let Ok(p) = planner.reserve(&dst, stem, ext, |_| false) {
            match report::write_csv(&p, &entries) {
                Ok(()) => report_path = Some(p.display().to_string()),
                Err(e) => eprintln!("rapport CSV impossible : {e}"),
            }
        }
    }
    let bytes_total = items.iter().filter(|i| i.dest.is_some()).map(|i| i.size).sum();
    rep.emit(true, Phase::Done, 1, 1, (bytes_total, bytes_total), None, counters);
    Ok(Summary {
        source: src.display().to_string(),
        destination: dst.display().to_string(),
        dry_run: opts.dry_run,
        cancelled,
        elapsed_ms: rep.elapsed_ms(),
        bytes_total,
        counters,
        report_path,
        entries,
    })
}

fn dedup(items: &mut [Item], cancel: &AtomicBool, rep: &Reporter, live: &LiveCounters) {
    let mut by_size: HashMap<u64, Vec<usize>> = HashMap::new();
    for (i, it) in items.iter().enumerate() {
        if matches!(it.status, Status::Dated | Status::Undated) && it.size > 0 {
            by_size.entry(it.size).or_default().push(i);
        }
    }
    let to_hash: Vec<usize> = by_size.into_values().filter(|v| v.len() > 1).flatten().collect();
    let total = to_hash.len() as u64;
    let bytes_total: u64 = to_hash.iter().map(|&i| items[i].size).sum();
    let done = AtomicU64::new(0);
    let bytes = AtomicU64::new(0);
    let hashes: Vec<(usize, Result<blake3::Hash, String>)> = to_hash
        .par_iter()
        .map(|&i| {
            if cancel.load(Ordering::Relaxed) {
                return (i, Err("annulé".into()));
            }
            let r = transfer::hash_file(&items[i].path).map_err(|e| format!("lecture impossible : {e}"));
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            let b = bytes.fetch_add(items[i].size, Ordering::Relaxed) + items[i].size;
            rep.emit(false, Phase::Dedup, n, total, (b, bytes_total), Some(&items[i].path), live.snapshot());
            (i, r)
        })
        .collect();

    let mut groups: HashMap<blake3::Hash, Vec<usize>> = HashMap::new();
    for (i, r) in hashes {
        match r {
            Ok(h) => {
                items[i].hash = Some(h);
                groups.entry(h).or_default().push(i);
            }
            Err(msg) if msg != "annulé" => {
                adjust(live, items[i].status, -1);
                items[i].status = Status::Error;
                items[i].message = Some(msg);
                live.errors.fetch_add(1, Ordering::Relaxed);
            }
            Err(_) => {}
        }
    }
    for idxs in groups.into_values().filter(|v| v.len() > 1) {
        // Exemplaire conservé : meilleure source de date, puis chemin le plus court / alphabétique.
        let keeper = *idxs
            .iter()
            .min_by_key(|&&i| {
                let it = &items[i];
                (
                    it.date.map(|d| d.source).unwrap_or(DateSource::None),
                    it.path.as_os_str().len(),
                    it.path.clone(),
                )
            })
            .unwrap();
        let keeper_path = items[keeper].path.display().to_string();
        for i in idxs.into_iter().filter(|&i| i != keeper) {
            adjust(live, items[i].status, -1);
            items[i].status = Status::Duplicate;
            items[i].dup_of = Some(keeper_path.clone());
            live.duplicates.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn adjust(live: &LiveCounters, s: Status, delta: i64) {
    let c = match s {
        Status::Dated => &live.dated,
        Status::Undated => &live.undated,
        Status::Duplicate => &live.duplicates,
        Status::Thumbnail => &live.thumbnails,
        Status::Error => &live.errors,
    };
    if delta < 0 {
        c.fetch_sub(1, Ordering::Relaxed);
    } else {
        c.fetch_add(1, Ordering::Relaxed);
    }
}

fn date_stem(d: &FoundDate) -> String {
    let fmt = match d.precision {
        Precision::Second => "%Y-%m-%d_%H-%M-%S",
        Precision::Day => "%Y-%m-%d",
        Precision::Month => "%Y-%m",
        Precision::Year => "%Y",
    };
    d.dt.format(fmt).to_string()
}

fn plan(items: &mut [Item], opts: &SortOptions, dst: &Path) {
    use chrono::Datelike;
    let mut planner = NamePlanner { taken: HashSet::new() };
    // Ordre stable : par date puis chemin, pour que les rafales reçoivent _1, _2… dans l'ordre.
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| {
        let name_len = |i: usize| items[i].path.file_name().map_or(0, |n| n.len());
        let ka = (items[a].date.map(|d| d.dt), name_len(a), &items[a].path);
        let kb = (items[b].date.map(|d| d.dt), name_len(b), &items[b].path);
        ka.cmp(&kb)
    });
    for i in order {
        let it = &mut items[i];
        let orig = file_name_of(&it.path);
        let (orig_stem, orig_ext) = split_name(&orig);
        let orig_ext = orig_ext.map(str::to_string).or_else(|| it.ext.clone());
        let (dir, stem, ext): (PathBuf, String, Option<String>) = match it.status {
            Status::Dated => {
                let d = it.date.expect("daté");
                let mut dir = dst.join(format!("{:04}", d.dt.year()));
                if d.precision != Precision::Year {
                    if let Some(m) = month_dir(d.dt.month(), opts.layout, opts.language) {
                        dir = dir.join(m);
                    }
                }
                // Date au jour près minimum pour renommer ; sinon on garde le nom d'origine.
                if opts.rename && d.precision <= Precision::Day {
                    (dir, date_stem(&d), it.ext.clone())
                } else {
                    (dir, orig_stem.to_string(), orig_ext)
                }
            }
            Status::Undated => {
                let sub = if it.media == Some(MediaType::Video) { "Videos" } else { "Images" };
                (dst.join(DIR_UNDATED).join(sub), orig_stem.to_string(), orig_ext)
            }
            Status::Duplicate if opts.duplicates == SetAside::Isolate => {
                (dst.join(DIR_DUPLICATES), orig_stem.to_string(), orig_ext)
            }
            Status::Thumbnail if opts.thumbnails == SetAside::Isolate => {
                (dst.join(DIR_THUMBS), orig_stem.to_string(), orig_ext)
            }
            Status::Error if it.size > 0 || it.media.is_some() => {
                (dst.join(DIR_ERRORS), orig_stem.to_string(), orig_ext)
            }
            _ => continue,
        };
        let check_existing = true;
        let mut already: Option<PathBuf> = None;
        let res = {
            let it_ref = &mut *it;
            planner.reserve(&dir, &stem, ext.as_deref(), |p| check_existing && same_file_content(it_ref, p))
        };
        match res {
            Ok(p) => it.dest = Some(p),
            Err(existing) => already = Some(existing),
        }
        if let Some(existing) = already {
            if matches!(it.status, Status::Dated | Status::Undated) {
                it.status = Status::Duplicate;
            }
            it.dup_of = Some(existing.display().to_string());
            it.message = Some("déjà présent dans la destination".into());
            it.dest = None;
        }
    }
}

/// Exécute les transferts. Renvoie vrai si annulé.
fn execute(
    items: &mut [Item],
    opts: &SortOptions,
    dst: &Path,
    cancel: &AtomicBool,
    rep: &Reporter,
    live: &LiveCounters,
) -> bool {
    let todo: Vec<usize> = (0..items.len()).filter(|&i| items[i].dest.is_some()).collect();
    let total = todo.len() as u64;
    let bytes_total: u64 = todo.iter().map(|&i| items[i].size).sum();
    let mut bytes_done = 0u64;
    let mut planner = NamePlanner {
        taken: items.iter().filter_map(|i| i.dest.as_deref()).map(NamePlanner::key).collect(),
    };
    let mut cancelled = false;
    let mut counters = count_items(items, live.skipped.load(Ordering::Relaxed));
    for (n, &i) in todo.iter().enumerate() {
        if cancelled || cancel.load(Ordering::Relaxed) {
            cancelled = true;
            items[i].dest = None;
            items[i].message = Some("non traité (tri annulé)".into());
            continue;
        }
        let mode = if items[i].status == Status::Error { TransferMode::Copy } else { opts.transfer };
        let mut dest = items[i].dest.clone().unwrap();
        rep.emit(false, Phase::Transfer, n as u64, total, (bytes_done, bytes_total), Some(&items[i].path), counters);
        let mut warning: Option<String> = None;
        let mut on_bytes = |b: u64| bytes_done += b;
        let outcome = loop {
            let r = match mode {
                TransferMode::Copy => transfer::copy_file(&items[i].path, &dest, cancel, &mut on_bytes).map(Some),
                TransferMode::Move => {
                    transfer::move_file(&items[i].path, &dest, items[i].hash.as_ref(), cancel, &mut on_bytes).map(
                        |(h, warn)| {
                            warning = warn;
                            h
                        },
                    )
                }
            };
            match r {
                Err(TransferError::Exists) => {
                    let name = file_name_of(&dest);
                    let (stem, ext) = split_name(&name);
                    let dir = dest.parent().unwrap_or(dst).to_path_buf();
                    match planner.reserve(&dir, stem, ext, |_| false) {
                        Ok(p) => dest = p,
                        Err(_) => break Err("aucun nom libre".to_string()),
                    }
                }
                Err(TransferError::Cancelled) => break Err("annulé".to_string()),
                Err(TransferError::Io(e)) => break Err(e),
                Ok(h) => break Ok(h),
            }
        };
        let mut recount = false;
        let it = &mut items[i];
        match outcome {
            Ok(h) => {
                if let (Some(exp), Some(got)) = (it.hash, h) {
                    if exp != got {
                        let _ = std::fs::remove_file(&dest);
                        it.status = Status::Error;
                        it.message = Some("lecture instable : hash différent entre deux lectures".into());
                        it.dest = None;
                        recount = true;
                    } else {
                        it.hash = h.or(it.hash);
                        it.dest = Some(dest);
                    }
                } else {
                    it.hash = h.or(it.hash);
                    it.dest = Some(dest);
                }
                if let Some(w) = warning {
                    it.message = Some(w);
                }
            }
            Err(e) if e == "annulé" => {
                cancelled = true;
                it.dest = None;
                it.message = Some("non traité (tri annulé)".into());
            }
            Err(e) => {
                let was_error = it.status == Status::Error;
                it.dest = None;
                it.status = Status::Error;
                it.message = Some(match &it.message {
                    Some(m) if was_error => format!("{m} ; copie vers {DIR_ERRORS} impossible : {e}"),
                    _ => format!("transfert impossible : {e}"),
                });
                recount = true;
            }
        }
        if recount {
            counters = count_items(items, live.skipped.load(Ordering::Relaxed));
        }
    }
    rep.emit(true, Phase::Transfer, total, total, (bytes_done, bytes_total), None, counters);
    cancelled
}

fn to_entry(i: &Item, dst: &Path) -> LogEntry {
    let relative = i.dest.as_ref().and_then(|d| d.strip_prefix(dst).ok()).map(|r| {
        r.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
    });
    LogEntry {
        source: i.path.display().to_string(),
        destination: i.dest.as_ref().map(|d| d.display().to_string()),
        relative,
        media_type: i.media,
        size: i.size,
        date: i.date.map(|d| d.dt.format("%Y-%m-%d %H:%M:%S").to_string()),
        date_source: i.date.map(|d| d.source).unwrap_or(DateSource::None),
        hash: i.hash.map(|h| h.to_hex().to_string()),
        status: i.status,
        duplicate_of: i.dup_of.clone(),
        message: i.message.clone(),
    }
}

fn count_items(items: &[Item], skipped: u64) -> Counters {
    let mut c = Counters { skipped, ..Default::default() };
    for i in items {
        c.detected += i.media.is_some() as u64;
        match i.status {
            Status::Dated => c.dated += 1,
            Status::Undated => c.undated += 1,
            Status::Duplicate => c.duplicates += 1,
            Status::Thumbnail => c.thumbnails += 1,
            Status::Error => c.errors += 1,
        }
    }
    c
}

fn count(entries: &[LogEntry], skipped: u64) -> Counters {
    let mut c = Counters { skipped, ..Default::default() };
    for e in entries {
        c.detected += e.media_type.is_some() as u64;
        match e.status {
            Status::Dated => c.dated += 1,
            Status::Undated => c.undated += 1,
            Status::Duplicate => c.duplicates += 1,
            Status::Thumbnail => c.thumbnails += 1,
            Status::Error => c.errors += 1,
        }
    }
    c
}

#[cfg(test)]
mod tests;
