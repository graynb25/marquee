mod availability;
mod browse;
mod calendar;
mod commands;
mod db;
mod domain;
// `error` and `ext` are public so the offline `pack_check` example can drive
// the real parser, sandbox and row validation. Nothing else consumes them.
pub mod error;
pub mod ext;
mod image_cache;
mod jellyfin;
mod media_server_url;
mod player;
mod plex;
mod proxy;
mod security;
mod state;
mod storage_crypto;
mod stremio;
mod tmdb;

use std::fs;

use tauri::Manager;
use tracing_subscriber::EnvFilter;

use crate::db::Db;
use crate::image_cache::ImageCache;
use crate::state::AppState;

fn init_tracing() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("marquee_lib=info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_tracing();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            fs::create_dir_all(&data_dir)?;
            let database_path = data_dir.join("marquee.db");
            let db = Db::open(&database_path)?;
            let images = ImageCache::new(data_dir.join("image-cache"), env!("CARGO_PKG_VERSION"))?;
            let state = AppState::new(db, images, env!("CARGO_PKG_VERSION"))?;
            tracing::info!(
                schema_version = state.db.schema_version(),
                demo_mode = state.demo_mode(),
                "Marquee data layer ready"
            );
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::app::bootstrap,
            commands::app::settings_get,
            commands::app::settings_update,
            commands::app::tmdb_set_key,
            commands::app::tmdb_test_key,
            commands::app::tmdb_clear_key,
            commands::catalog::catalog_home,
            commands::catalog::catalog_browse,
            commands::catalog::catalog_search,
            commands::catalog::title_detail,
            commands::catalog::season_detail,
            commands::catalog::providers_list,
            commands::images::image_cache_resolve,
            commands::images::image_cache_stats,
            commands::offer::offer_open,
            commands::player::player_source,
            commands::player::player_source_open,
            commands::library::library_list,
            commands::library::library_upsert,
            commands::library::library_remove,
            commands::library::continue_list,
            commands::library::progress_set,
            commands::library::history_list,
            commands::library::history_clear,
            commands::calendar::calendar,
            commands::extensions::extension_list,
            commands::extensions::extension_inspect,
            commands::extensions::extension_install,
            commands::extensions::extension_remove,
            commands::extensions::extension_toggle,
            commands::extensions::extension_health,
            commands::extensions::extension_run,
            commands::extensions::extension_open,
            commands::extensions::extension_logs,
            commands::extensions::extension_plan,
            commands::extensions::extension_verify,
            commands::extensions::extension_progress,
            commands::extensions::aether_pack_import,
            commands::extensions::fork_registry_preview,
            commands::extensions::fork_registry_import,
            commands::extensions::cloudstream_preview,
            commands::extensions::cloudstream_import,
            commands::media::media_server_add,
            commands::media::jellyfin_quick_connect_start,
            commands::media::jellyfin_quick_connect_poll,
            commands::media::jellyfin_quick_connect_cancel,
            commands::media::plex_pin_start,
            commands::media::plex_pin_complete,
            commands::media::plex_open_link,
            commands::media::media_server_test,
            commands::media::media_server_remove,
            commands::media::media_server_list,
            commands::media::media_server_browse,
            commands::media::media_playback_plan,
            commands::media::media_transcode_stop,
            commands::media::media_progress_set,
            commands::media::media_playback_open,
            commands::stremio::stremio_addon_add,
            commands::stremio::stremio_addon_list,
            commands::stremio::stremio_addon_remove,
            commands::stremio::stremio_addon_toggle,
            commands::stremio::stremio_addon_streams,
            commands::stremio::stremio_addon_health,
            commands::stremio::stremio_addon_open,
            commands::stremio::stremio_addon_plan,
            commands::stremio::stremio_addon_progress_set,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Marquee");

    app.run(|handle, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            if let Some(state) = handle.try_state::<AppState>() {
                state.proxy.shutdown_all();
            }
        }
    });
}
