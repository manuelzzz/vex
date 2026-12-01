mod commands;
mod pty;

use pty::PtyManager;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(PtyManager::new())
        .invoke_handler(tauri::generate_handler![
            commands::spawn_agent_session,
            commands::write_to_session,
            commands::resize_session,
            commands::kill_session,
            commands::get_git_branch,
            commands::get_repo_tree,
            commands::get_git_status,
            commands::read_file_content,
            commands::create_git_worktree,
            commands::remove_git_worktree,
            commands::list_git_worktrees,
            commands::get_git_diff_stats,
            commands::merge_worktree_branch,
            commands::send_native_notification,
            commands::get_provider_real_usage,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Vex Tauri application");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            app_handle.state::<PtyManager>().kill_all();
        }
    });
}
