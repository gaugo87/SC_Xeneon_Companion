#![windows_subsystem = "windows"]
mod voice;
mod local_api;
mod blueprints;
mod catalog;
mod controls;
mod injuries;
mod journal;
mod live;
mod location;
mod maintenance;
mod updates;
mod mining;
mod scanner;
mod overlay;
mod mission;
mod outfit;
mod panel;
mod shortcuts;
mod startup;
mod windows_host;
mod uex;
mod wire;
use catalog::Channel;

#[tauri::command]
fn credential(
    window: tauri::WebviewWindow,
    channel: Channel,
    secret: Option<String>,
) -> Result<(), &'static str> {
    if window.label() != "settings" {
        return Err("Use the settings window");
    }
    match secret {
        Some(value) => windows_host::save(channel, zeroize::Zeroizing::new(value))?,
        None => windows_host::forget(channel)?,
    }
    live::retry();
    Ok(())
}
#[tauri::command]
fn reconnect() {
    live::retry()
}
#[tauri::command]
fn close_panel(window: tauri::WebviewWindow) {
    if window.label() == "main" {
        panel::visibility(false)
    } else {
        let _ = window.destroy();
    }
}
fn main() {
    if std::env::args_os().any(|a| a == "--quit-for-update") {
        panel::quit_existing();
        return;
    }
    let autostart = std::env::args_os().any(|a| a == "--autostart");
    use windows_sys::Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
    };
    unsafe {
        // Keep a single control surface in this desktop session.
        let guard = CreateMutexW(
            std::ptr::null(),
            0,
            windows_sys::w!("Local\\SCFlightCompanion.Panel"),
        );
        if guard.is_null() {
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if !autostart {
                panel::restore_existing();
            }
            return;
        }
    }
    startup::init_rendering();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            local_api::navigation_request,
            local_api::navigation_result,
            catalog::model,
            catalog::ship_stats,
            uex::uex,
            uex::uex_browser,
            uex::uex_catalog,
            outfit::outfit,
            location::last_place,
            blueprints::blueprints,
            blueprints::blueprint_detail,
            mining::mining,
            scanner::scan_game,
            overlay::show_alert,
            overlay::dismiss_alert,
            journal::refinery_events,
            mission::mission_info,
            mission::objective_texts,
            journal::journal,
            live::snapshot,
            live::perform,
            live::begin_hold,
            controls::preview_controls,
            shortcuts::shortcut_editor,
            shortcuts::save_shortcuts,
            panel::settings,
            maintenance::inspection,
            maintenance::catalog_progress,
            maintenance::rebuild,
            maintenance::translation,
            maintenance::catalog_option,
            maintenance::choose_update,
            updates::check_release,
            updates::release_status,
            updates::release_preference,
            updates::install_release,
            startup::startup,
            startup::rendering,
            startup::follow_game,
            startup::demo_mode,
            startup::auto_open_contracts,
            startup::language,
            startup::keyboard_layout,
            voice::voice_config,
            voice::voice_ticket,
            voice::voice_actions,
            voice::voice_action,
            credential,
            reconnect,
            close_panel
        ])
        .setup(move |app| {
            panel::create(app, autostart)?;
            tauri::async_runtime::spawn(voice::hotkey(app.handle().clone()));
            tauri::async_runtime::spawn(local_api::serve(app.handle().clone()));
            tauri::async_runtime::spawn(maintenance::watch_updates());
            tauri::async_runtime::spawn(updates::watch());
            tauri::async_runtime::spawn(maintenance::first_run(app.handle().clone()));
            tauri::async_runtime::spawn(live::monitor());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Desktop startup failed")
        .run(|_, event| match event {
            // Closing the last webview returns to the native tray. Explicit
            // quits (including Setup's shutdown request) carry an exit code.
            tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } => api.prevent_exit(),
            tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::Destroyed,
                ..
            } if label == "main" => panel::destroyed(),
            _ => {}
        });
}
