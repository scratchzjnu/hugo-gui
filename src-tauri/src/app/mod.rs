pub mod commands;
pub mod credentials;
pub mod diagnostics;
pub mod git;
pub mod platform;
pub mod qr;
pub mod reference;
pub mod state;
pub mod update;
pub mod urlscheme;

use std::sync::Arc;

use state::AppState;

pub fn run() {
    platform::install_panic_hook();
    let app_state = Arc::new(AppState::load());
    {
        let pending = urlscheme::from_args(std::env::args().skip(1));
        if !pending.is_empty() {
            if let Ok(mut q) = app_state.pending_url_actions.lock() {
                q.extend(pending);
            }
        }
    }
    tauri::Builder::default()
        .manage(app_state)
        .setup(|app| {
            platform::setup_tray(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::hugo_detect,
            commands::hugo_install,
            commands::hugo_ensure_sass,
            commands::list_sites,
            commands::add_site,
            commands::watch_folder,
            commands::rescan_folders,
            commands::create_site,
            commands::import_git_site,
            commands::remove_site,
            commands::update_site_record,
            commands::server_state,
            commands::start_server,
            commands::stop_server,
            commands::restart_server,
            commands::get_site_settings,
            commands::set_server_options,
            commands::set_build_options,
            commands::logs,
            commands::log_stats,
            commands::clear_logs,
            commands::export_logs,
            commands::scan_pages_cmd,
            commands::search_pages_cmd,
            commands::read_page,
            commands::save_page,
            commands::save_front_matter,
            commands::create_page_cmd,
            commands::delete_page,
            commands::rename_page,
            commands::batch_edit_cmd,
            commands::custom_order_cmd,
            commands::outline_cmd,
            commands::site_completions_cmd,
            commands::backlinks_cmd,
            commands::taxonomy_values_cmd,
            commands::taxonomy_variants_cmd,
            commands::rename_taxonomy_cmd,
            commands::page_versions,
            commands::restore_version,
            commands::list_media,
            commands::add_media_cmd,
            commands::import_media_cmd,
            commands::rename_media_cmd,
            commands::trash_media,
            commands::move_media,
            commands::media_usage,
            commands::get_config,
            commands::preview_config,
            commands::save_config_cmd,
            commands::list_history,
            commands::undo_file,
            commands::restore_operation,
            commands::set_snapshot_settings,
            commands::list_themes_cmd,
            commands::new_theme_cmd,
            commands::template_tree_cmd,
            commands::template_preview_info,
            commands::run_check_cmd,
            commands::fix_preview_cmd,
            commands::fix_apply_cmd,
            commands::copy_diagnostics_cmd,
            commands::get_publish_targets,
            commands::add_target,
            commands::update_target,
            commands::remove_target,
            commands::test_target_connection,
            commands::publish_target_cmd,
            commands::git_detect,
            commands::source_push_status,
            commands::save_source_push,
            commands::diagnose_source_push,
            commands::credential_status,
            commands::save_target_credentials,
            commands::plan_publish_cmd,
            commands::run_publish_cmd,
            commands::diagnose_site_dir,
            commands::cancel_publish_cmd,
            commands::plan_changes_cmd,
            commands::publish_all_cmd,
            commands::check_live_cmd,
            commands::github_set_client_id,
            commands::github_start_auth,
            commands::github_poll_auth,
            commands::github_account_status,
            commands::github_disconnect,
            commands::github_sign_in_with_token,
            commands::github_prepare_target,
            commands::get_settings,
            commands::update_settings,
            commands::open_in_default_editor,
            commands::reveal_in_finder,
            commands::open_url,
            commands::clean_public,
            commands::clear_hugo_cache,
            commands::reference_search,
            commands::site_overview,
            commands::on_app_open,
            commands::mark_running_sites,
            commands::clear_crash_report_cmd,
            commands::open_notification_settings_cmd,
            commands::notification_permission_status,
            commands::run_pending_url_actions,
            commands::handle_url_scheme,
            commands::check_for_update_cmd,
            commands::download_update_cmd,
            commands::ui_heartbeat,
            commands::server_qr_cmd,
            commands::copy_page_cmd,
            commands::translate_page_cmd,
            commands::save_archetype_cmd,
            commands::new_album_cmd,
            commands::quick_look_media,
            commands::poll_server_notifications,
        ])
        .run(tauri::generate_context!())
        .expect("error while running HugoKit RS");
}
