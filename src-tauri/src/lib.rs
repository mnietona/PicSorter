//! PicSorter — tri de photos et vidéos par vraie date de prise de vue.

mod commands;
pub mod engine;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .manage(commands::SortState::default())
        .invoke_handler(tauri::generate_handler![
            commands::start_sort,
            commands::cancel_sort,
            commands::inspect_path
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de PicSorter");
}
