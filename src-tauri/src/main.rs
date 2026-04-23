#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use typr_lib::audio;
use typr_lib::downloader;
use typr_lib::history::{
    clear_history as clear_history_file, find_history_entry, load_history, HistoryEntry,
};
use typr_lib::paste::{copy_to_clipboard, output_text};
use typr_lib::recorder::{Recorder, RecordingState};
use typr_lib::settings::Settings;
use typr_lib::setup;
use typr_lib::transcribe_local;

struct AppState {
    recorder: Recorder,
    settings: Mutex<Settings>,
    app_dir: PathBuf,
}

fn get_app_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("com.wispr.app")
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(state: State<AppState>, settings: Settings) -> Result<Settings, String> {
    settings.save(&state.app_dir)?;
    *state.settings.lock().unwrap() = settings.clone();
    Ok(settings)
}

#[tauri::command]
fn complete_onboarding(state: State<AppState>) -> Result<Settings, String> {
    let mut settings = state.settings.lock().unwrap().clone();
    settings.onboarding_completed = true;
    settings.save(&state.app_dir)?;
    *state.settings.lock().unwrap() = settings.clone();
    Ok(settings)
}

#[tauri::command]
fn update_hotkey(
    app: AppHandle,
    state: State<AppState>,
    hotkey: String,
) -> Result<Settings, String> {
    let hotkey = hotkey.trim().to_string();
    if hotkey.is_empty() {
        return Err("Hotkey cannot be empty.".to_string());
    }

    let old_hotkey = state.settings.lock().unwrap().hotkey.clone();
    if hotkey == old_hotkey {
        return Ok(state.settings.lock().unwrap().clone());
    }

    let shortcuts = app.global_shortcut();
    if shortcuts.is_registered(old_hotkey.as_str()) {
        shortcuts
            .unregister(old_hotkey.as_str())
            .map_err(|e| format!("Failed to unregister old hotkey: {e}"))?;
    }

    if let Err(register_error) = register_hotkey(&app, &hotkey) {
        let _ = register_hotkey(&app, &old_hotkey);
        return Err(register_error);
    }

    let mut settings = state.settings.lock().unwrap().clone();
    settings.hotkey = hotkey;
    settings.save(&state.app_dir)?;
    *state.settings.lock().unwrap() = settings.clone();
    Ok(settings)
}

#[tauri::command]
fn list_microphones() -> Vec<audio::MicDevice> {
    audio::list_microphones()
}

#[tauri::command]
fn get_recording_state(state: State<AppState>) -> RecordingState {
    state.recorder.get_state()
}

#[tauri::command]
fn check_model_downloaded(state: State<AppState>, model_size: String) -> bool {
    let model_file = transcribe_local::model_filename(&model_size);
    state.app_dir.join(&model_file).exists()
}

#[tauri::command]
fn get_setup_status(state: State<AppState>) -> setup::SetupStatus {
    let settings = state.settings.lock().unwrap().clone();
    setup::get_setup_status(&state.app_dir, &settings)
}

#[tauri::command]
fn get_history(state: State<AppState>) -> Vec<HistoryEntry> {
    load_history(&state.app_dir)
}

#[tauri::command]
fn clear_history(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    clear_history_file(&state.app_dir)?;
    emit_history_updated(&app, &state.app_dir);
    Ok(())
}

#[tauri::command]
fn copy_history_item(state: State<AppState>, entry_id: String) -> Result<(), String> {
    let entry = find_history_entry(&state.app_dir, &entry_id)?;
    copy_to_clipboard(&entry.text)
}

#[tauri::command]
fn paste_history_item(state: State<AppState>, entry_id: String) -> Result<(), String> {
    let entry = find_history_entry(&state.app_dir, &entry_id)?;
    output_text(&entry.text, "paste")
}

#[tauri::command]
async fn download_model(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    model_size: String,
) -> Result<(), String> {
    let url = transcribe_local::model_download_url(&model_size);
    let model_file = transcribe_local::model_filename(&model_size);
    let dest = state.app_dir.join(&model_file);
    downloader::download_model(app, &url, &dest).await
}

#[tauri::command]
async fn toggle_recording(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    do_toggle_recording(&app, state.inner()).await
}

async fn do_toggle_recording(app: &tauri::AppHandle, state: &AppState) -> Result<String, String> {
    let current_state = state.recorder.get_state();
    match current_state {
        RecordingState::Ready => {
            let mic = state.settings.lock().unwrap().microphone.clone();
            state.recorder.start_recording(app, &mic)?;
            Ok("recording".to_string())
        }
        RecordingState::Recording => {
            let settings = state.settings.lock().unwrap().clone();
            let result = state
                .recorder
                .stop_and_transcribe(app, &settings, &state.app_dir)
                .await?;
            emit_history_updated(app, &state.app_dir);
            Ok(result.text)
        }
        RecordingState::Transcribing => Err("Currently transcribing, please wait.".to_string()),
    }
}

fn emit_history_updated(app: &AppHandle, app_dir: &PathBuf) {
    let _ = app.emit("history-updated", load_history(app_dir));
}

fn register_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    let handle = app.clone();
    app.global_shortcut()
        .on_shortcut(hotkey, move |_app, _shortcut, event| {
            handle_hotkey_event(handle.clone(), event.state);
        })
        .map_err(|e| format!("Failed to register global shortcut '{hotkey}': {e}"))
}

fn handle_hotkey_event(handle: AppHandle, state: ShortcutState) {
    match state {
        ShortcutState::Pressed => {
            tauri::async_runtime::spawn(async move {
                let app_state = handle.state::<AppState>();
                let mode = app_state.settings.lock().unwrap().recording_mode.clone();

                if mode == "toggle" {
                    if let Err(error) = do_toggle_recording(&handle, app_state.inner()).await {
                        eprintln!("[Wispr] Toggle shortcut error: {error}");
                    }
                } else if mode == "push-to-talk" {
                    let current = app_state.recorder.get_state();
                    if current == RecordingState::Ready {
                        let mic = app_state.settings.lock().unwrap().microphone.clone();
                        if let Err(error) = app_state.recorder.start_recording(&handle, &mic) {
                            eprintln!("[Wispr] Push-to-talk start error: {error}");
                        }
                    }
                }
            });
        }
        ShortcutState::Released => {
            tauri::async_runtime::spawn(async move {
                let app_state = handle.state::<AppState>();
                let mode = app_state.settings.lock().unwrap().recording_mode.clone();
                if mode == "push-to-talk" && app_state.recorder.get_state() == RecordingState::Recording
                {
                    let settings = app_state.settings.lock().unwrap().clone();
                    if let Err(error) = app_state
                        .recorder
                        .stop_and_transcribe(&handle, &settings, &app_state.app_dir)
                        .await
                    {
                        eprintln!("[Wispr] Push-to-talk stop error: {error}");
                    } else {
                        emit_history_updated(&handle, &app_state.app_dir);
                    }
                }
            });
        }
    }
}

fn show_main_window(app: &AppHandle, section: Option<&str>) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "Main window is not available.".to_string())?;

    window.show().map_err(|e| e.to_string())?;
    let _ = window.unminimize();
    let _ = window.set_focus();

    if let Some(section) = section {
        let _ = app.emit("navigate-section", section.to_string());
    }

    Ok(())
}

fn create_overlay_window(app: &AppHandle) {
    let monitor = app.primary_monitor().ok().flatten();
    let (x, y) = if let Some(monitor) = monitor {
        let size = monitor.size();
        let scale = monitor.scale_factor();
        let logical_w = size.width as f64 / scale;
        ((logical_w - 60.0) as i32, 10_i32)
    } else {
        (1380, 10)
    };

    let overlay = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("src/overlay.html".into()))
        .title("")
        .inner_size(50.0, 50.0)
        .position(x as f64, y as f64)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .shadow(false)
        .build();

    match overlay {
        Ok(_) => println!("[Wispr] Overlay window created"),
        Err(error) => eprintln!("[Wispr] Failed to create overlay: {error}"),
    }
}

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let open_settings = MenuItem::with_id(app, "tray_open_settings", "Open Settings", true, None::<&str>)?;
    let show_history = MenuItem::with_id(app, "tray_show_history", "Show History", true, None::<&str>)?;
    let toggle_recording = MenuItem::with_id(
        app,
        "tray_toggle_recording",
        "Start / Stop Recording",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "tray_quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open_settings, &show_history, &toggle_recording, &quit])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Wispr");

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder
        .on_menu_event(|app, event| match event.id.as_ref() {
            "tray_open_settings" => {
                let _ = show_main_window(app, Some("setup"));
            }
            "tray_show_history" => {
                let _ = show_main_window(app, Some("history"));
            }
            "tray_toggle_recording" => {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    let state = handle.state::<AppState>();
                    if let Err(error) = do_toggle_recording(&handle, state.inner()).await {
                        eprintln!("[Wispr] Tray toggle error: {error}");
                    }
                });
            }
            "tray_quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                let _ = show_main_window(&app, None);
            }
        })
        .build(app)?;

    Ok(())
}

fn main() {
    let app_dir = get_app_dir();
    let settings = Settings::load(&app_dir);
    let initial_hotkey = settings.hotkey.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_shell::init())
        .manage(AppState {
            recorder: Recorder::new(),
            settings: Mutex::new(settings),
            app_dir,
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            complete_onboarding,
            update_hotkey,
            list_microphones,
            get_recording_state,
            check_model_downloaded,
            get_setup_status,
            get_history,
            clear_history,
            copy_history_item,
            paste_history_item,
            download_model,
            toggle_recording,
        ])
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            create_overlay_window(&handle);
            create_tray(&handle)?;
            if let Err(error) = register_hotkey(&handle, &initial_hotkey) {
                eprintln!("[Wispr] Failed to register initial hotkey: {error}");
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
