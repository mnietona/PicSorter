//! Commandes Tauri exposées au frontend.

use crate::engine::{self, options::SortOptions, types::Summary};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[derive(Default)]
pub struct SortState {
    cancel: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

/// Lance le tri dans un thread dédié ; la progression arrive par l'événement `sort://progress`.
#[tauri::command]
pub async fn start_sort(app: AppHandle, state: State<'_, SortState>, options: SortOptions) -> Result<Summary, String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("Un tri est déjà en cours.".into());
    }
    state.cancel.store(false, Ordering::SeqCst);
    let cancel = state.cancel.clone();
    let running = state.running.clone();
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let emit = move |p| {
            let _ = handle.emit("sort://progress", p);
        };
        engine::run(&options, &cancel, &emit)
    })
    .await
    .map_err(|e| format!("Erreur interne : {e}"));
    running.store(false, Ordering::SeqCst);
    result?
}

#[tauri::command]
pub fn cancel_sort(state: State<'_, SortState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathInfo {
    exists: bool,
    is_dir: bool,
}

/// Indique si un chemin déposé est un dossier.
#[tauri::command]
pub fn inspect_path(path: String) -> PathInfo {
    let p = std::path::Path::new(&path);
    PathInfo { exists: p.exists(), is_dir: p.is_dir() }
}
