//! Independent per-user preferences for Windows sign-in and game visibility.
use std::{os::windows::ffi::OsStrExt, path::Path, sync::Mutex};
use windows_sys::{
    w,
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
        System::Registry::{
            RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
            RRF_RT_REG_SZ,
        },
    },
};

const RUN: windows_sys::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: windows_sys::core::PCWSTR = w!("SC Xeneon Companion");
type ResultFlag = Result<bool, &'static str>;

fn command(exe: &Path) -> Result<Vec<u16>, &'static str> {
    let mut line = vec![b'"' as u16];
    line.extend(exe.as_os_str().encode_wide());
    line.extend("\" --autostart\0".encode_utf16());
    if line.len() > 260 {
        return Err("Install path too long for Windows startup");
    }
    Ok(line)
}

fn preference(set: Option<bool>) -> ResultFlag {
    let line = command(&std::env::current_exe().map_err(|_| "Application path unavailable")?)?;
    let mut value = [0_u16; 512];
    let mut bytes = std::mem::size_of_val(&value) as u32;
    unsafe {
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            value.as_mut_ptr().cast(),
            &mut bytes,
        );
        let enabled = match status {
            ERROR_FILE_NOT_FOUND => false,
            ERROR_SUCCESS if value.get(..bytes as usize / 2) == Some(line.as_slice()) => true,
            ERROR_SUCCESS => return Err("Startup entry belongs to another installation"),
            _ => return Err("Cannot read Windows startup settings"),
        };
        let Some(on) = set.filter(|s| *s != enabled) else {
            return Ok(enabled);
        };
        // Only this explicit user action can create or delete our own named value.
        let result = if on {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ,
                line.as_ptr().cast(),
                (line.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME)
        };
        if result != ERROR_SUCCESS {
            return Err("Windows refused the startup change");
        }
        Ok(on)
    }
}

#[derive(Default)]
struct Policy {
    enabled: bool,
    game: Option<bool>,
}
impl Policy {
    // A user launch (including a fresh process) always opens the panel.
    fn initially_hidden(&self, autostart: bool) -> bool {
        autostart && self.enabled && self.game != Some(true)
    }

    // Only a game we have actually seen running can trigger an automatic hide.
    fn observe(&mut self, running: bool) -> Option<bool> {
        let previous = self.game.replace(running);
        match (self.enabled, previous, running) {
            (true, Some(true), false) => Some(false),
            (true, None | Some(false), true) => Some(true),
            _ => None,
        }
    }

    fn set_enabled(&mut self, enabled: bool) -> Option<bool> {
        let was_enabled = self.enabled;
        self.enabled = enabled;
        (was_enabled && !enabled).then_some(true)
    }
}
static POLICY: Mutex<Policy> = Mutex::new(Policy {
    enabled: false,
    game: None,
});

// An existing combined opt-in is the initial value only. Later sign-in
// changes must never implicitly enable or disable game visibility.
fn bool_setting(path: &Path, change: Option<bool>, initial: impl FnOnce() -> bool) -> ResultFlag {
    use std::{fs, io::ErrorKind};
    let value = if let Some(value) = change {
        value
    } else {
        match fs::read_to_string(path) {
            Ok(raw) => {
                return raw
                    .trim()
                    .parse::<bool>()
                    .map_err(|_| "Invalid window preference")
            }
            Err(e) if e.kind() == ErrorKind::NotFound => initial(),
            Err(_) => return Err("Cannot read window preference"),
        }
    };
    fs::create_dir_all(path.parent().ok_or("Unknown settings directory")?)
        .map_err(|_| "Cannot create settings directory")?;
    fs::write(path, value.to_string()).map_err(|_| "Cannot save window preference")?;
    Ok(value)
}
fn setting(name: &str, change: Option<bool>, initial: impl FnOnce() -> bool) -> ResultFlag {
    let base = std::env::var_os("LOCALAPPDATA").ok_or("Settings unavailable")?;
    let path = Path::new(&base)
        .join("SC Flight Companion")
        .join("settings")
        .join(name);
    bool_setting(&path, change, initial)
}
// Both WebViews share one runtime. Apply the saved choice once, before the
// application starts its threads, so the two windows always use the same mode.
static SOFTWARE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
const RENDER_PREF: &str = "software-rendering";
const WEBVIEW_ARGS: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";

pub fn init_rendering() {
    let software = setting(RENDER_PREF, None, || true).unwrap_or(true);
    let _ = SOFTWARE.set(software);
    if software {
        let mut args = std::env::var_os(WEBVIEW_ARGS).unwrap_or_default();
        if !args.is_empty() {
            args.push(" ");
        }
        args.push("--disable-gpu");
        // Process-local, leaving Windows, Star Citizen and other apps alone.
        std::env::set_var(WEBVIEW_ARGS, args);
    }
}

#[tauri::command]
pub fn rendering(
    window: tauri::WebviewWindow,
    software: Option<bool>,
) -> Result<serde_json::Value, &'static str> {
    if window.label() != "settings" {
        return Err("Use Advanced settings");
    }
    let active = *SOFTWARE.get().unwrap_or(&true);
    let saved = setting(RENDER_PREF, software, || true)?;
    Ok(serde_json::json!({"software":saved, "active":active}))
}

fn follow(change: Option<bool>) -> ResultFlag {
    setting("follow-game", change, || preference(None).unwrap_or(false))
}
pub fn app_updates(change: Option<bool>) -> ResultFlag {
    setting("check-releases", change, || true)
}
use std::sync::atomic::{AtomicBool, Ordering};
const LANGUAGES: [&str; 5] = ["en", "fr", "de", "es", "zh-CN"];
static LANGUAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn language_index(code: &str) -> Option<usize> {
    LANGUAGES.iter().position(|&item| item == code)
}

fn language_file() -> Result<std::path::PathBuf, &'static str> {
    let base = std::env::var_os("LOCALAPPDATA").ok_or("Settings unavailable")?;
    Ok(Path::new(&base)
        .join("SC Flight Companion")
        .join("settings")
        .join("language"))
}

fn saved_language(path: &Path) -> usize {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|code| language_index(code.trim()))
        .unwrap_or_else(|| {
            // Previous releases stored only a French/English switch.
            usize::from(
                std::fs::read_to_string(path.with_file_name("french"))
                    .is_ok_and(|v| v.trim() == "true"),
            )
        })
}

pub fn locale() -> &'static str {
    LANGUAGES[LANGUAGE.load(Ordering::Relaxed)]
}
pub fn settings_title() -> &'static str {
    match locale() {
        "fr" => "SC Xeneon Companion  /  Paramètres avancés",
        "de" => "SC Xeneon Companion  /  Erweiterte Einstellungen",
        "es" => "SC Xeneon Companion  /  Ajustes avanzados",
        "zh-CN" => "SC Xeneon Companion  /  高级设置",
        _ => "SC Xeneon Companion  /  Advanced settings",
    }
}
#[tauri::command]
pub fn language(window: tauri::WebviewWindow, code: String) -> Result<&'static str, &'static str> {
    if window.label() != "settings" {
        return Err("Use Advanced settings");
    }
    let index = language_index(&code).ok_or("Language unavailable")?;
    let path = language_file()?;
    std::fs::create_dir_all(path.parent().ok_or("Settings unavailable")?)
        .and_then(|_| std::fs::write(&path, code))
        .map_err(|_| "Cannot save window preference")?;
    LANGUAGE.store(index, Ordering::Relaxed);
    let _ = window.set_title(settings_title());
    Ok(locale())
}
// The touch layout follows its own preference, independently of the UI language.
static QWERTY: AtomicBool = AtomicBool::new(false);
const KEYBOARD_PREF: &str = "keyboard-qwerty";
pub fn uses_qwerty() -> bool {
    QWERTY.load(Ordering::Relaxed)
}
#[tauri::command]
pub fn keyboard_layout(window: tauri::WebviewWindow, qwerty: bool) -> ResultFlag {
    if window.label() != "settings" {
        return Err("Use Advanced settings");
    }
    let value = setting(KEYBOARD_PREF, Some(qwerty), || false)?;
    QWERTY.store(value, Ordering::Relaxed);
    Ok(value)
}
static DEMO: AtomicBool = AtomicBool::new(false);
pub fn demo_enabled() -> bool {
    DEMO.load(Ordering::Relaxed)
}
#[tauri::command]
pub fn demo_mode(window: tauri::WebviewWindow, enabled: Option<bool>) -> ResultFlag {
    if window.label() != "settings" {
        return Err("Use Advanced settings");
    }
    let on = setting("demo", enabled, || false)?;
    DEMO.store(on, Ordering::Relaxed);
    Ok(on)
}
static OPEN_CONTRACTS: AtomicBool = AtomicBool::new(false);
const OPEN_PREF: &str = "auto-open-contracts";
pub fn opens_contracts() -> bool {
    OPEN_CONTRACTS.load(Ordering::Relaxed)
}
#[tauri::command]
pub fn auto_open_contracts(window: tauri::WebviewWindow, enabled: Option<bool>) -> ResultFlag {
    if window.label() != "settings" {
        return Err("Use Advanced settings");
    }
    let on = setting(OPEN_PREF, enabled, || false)?;
    OPEN_CONTRACTS.store(on, Ordering::Relaxed);
    Ok(on)
}
pub fn initial_minimized(autostart: bool) -> bool {
    QWERTY.store(
        setting(KEYBOARD_PREF, None, || false).unwrap_or(false),
        Ordering::Relaxed,
    );
    OPEN_CONTRACTS.store(
        setting(OPEN_PREF, None, || false).unwrap_or(false),
        Ordering::Relaxed,
    );
    LANGUAGE.store(
        language_file()
            .map(|path| saved_language(&path))
            .unwrap_or(0),
        Ordering::Relaxed,
    );
    DEMO.store(
        setting("demo", None, || false).unwrap_or(false),
        Ordering::Relaxed,
    );
    let enabled = follow(None).unwrap_or(false);
    let game = crate::windows_host::detect().ok().map(|g| g.is_some());
    let mut policy = POLICY.lock().unwrap();
    *policy = Policy { enabled, game };
    policy.initially_hidden(autostart)
}
pub fn detected(running: bool) {
    let mut policy = POLICY.lock().unwrap();
    if let Some(show) = policy.observe(running) {
        crate::panel::visibility(show)
    }
}

// A click may arrive between the game exiting and the monitor's next poll.
// Consume that pending exit before queuing the explicit show on the UI thread.
pub fn restore_panel() {
    let mut policy = POLICY.lock().unwrap();
    if policy.game == Some(true) && matches!(crate::windows_host::detect(), Ok(None)) {
        policy.game = Some(false);
    }
    crate::panel::visibility(true);
}
#[tauri::command]
pub fn startup(window: tauri::WebviewWindow, enabled: Option<bool>) -> ResultFlag {
    if window.label() != "settings" {
        return Err("Use Advanced settings");
    }
    preference(enabled)
}
#[tauri::command]
pub fn follow_game(window: tauri::WebviewWindow, enabled: Option<bool>) -> ResultFlag {
    if window.label() != "settings" {
        return Err("Use Advanced settings");
    }
    let on = follow(enabled)?;
    if enabled.is_some() {
        let mut policy = POLICY.lock().unwrap();
        if let Some(show) = policy.set_enabled(on) {
            crate::panel::visibility(show)
        }
    }
    Ok(on)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrate_language_and_round_trip_each_locale() {
        let dir = std::env::temp_dir().join(format!(
            "scxc-{}-{:?}-locale",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("language");
        assert_eq!(LANGUAGES[saved_language(&file)], "en");
        std::fs::write(dir.join("french"), "true").unwrap();
        assert_eq!(LANGUAGES[saved_language(&file)], "fr");
        for code in LANGUAGES {
            std::fs::write(&file, code).unwrap();
            assert_eq!(LANGUAGES[saved_language(&file)], code);
        }
        assert_eq!(language_index("unsupported"), None);
        std::fs::remove_file(file).unwrap();
        std::fs::remove_file(dir.join("french")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn software_is_default_and_hardware_choice_survives_restart() {
        let path = std::env::temp_dir().join(format!(
            "scxc-{}-{:?}-render",
            std::process::id(),
            std::thread::current().id()
        ));
        assert!(bool_setting(&path, None, || true).unwrap());
        assert!(!bool_setting(&path, Some(false), || true).unwrap());
        assert!(!bool_setting(&path, None, || true).unwrap());
        assert!(bool_setting(&path, Some(true), || false).unwrap());
        assert!(bool_setting(&path, None, || false).unwrap());
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn migrate_combined_opt_in_once() {
        let path = std::env::temp_dir().join(format!(
            "scxc-{}-{:?}-follow",
            std::process::id(),
            std::thread::current().id()
        ));
        assert!(bool_setting(&path, None, || true).unwrap());
        assert!(bool_setting(&path, None, || false).unwrap());
        assert!(!bool_setting(&path, Some(false), || true).unwrap());
        assert!(!bool_setting(&path, None, || true).unwrap());
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn explicit_launch_stays_open_even_before_first_valid_process_scan() {
        for game in [None, Some(false), Some(true)] {
            let p = Policy {
                enabled: true,
                game,
            };
            assert!(!p.initially_hidden(false));
            assert_eq!(p.initially_hidden(true), game != Some(true));
        }
        let mut p = Policy {
            enabled: true,
            game: None,
        };
        assert_eq!(p.observe(false), None);
        assert_eq!(p.observe(false), None);
        assert_eq!(p.observe(true), Some(true));
    }

    #[test]
    fn hide_once_per_exit_and_respect_manual_restore() {
        let mut p = Policy {
            enabled: true,
            game: Some(false),
        };
        for _ in 0..2 {
            assert_eq!(p.observe(true), Some(true));
            assert_eq!(p.observe(true), None);
            assert_eq!(p.observe(false), Some(false));
            // No hide instructions after a manual restore while SC is closed.
            for _ in 0..10 {
                assert_eq!(p.observe(false), None);
            }
        }
    }

    #[test]
    fn enabling_follow_outside_game_does_not_close_the_panel() {
        let mut p = Policy::default();
        assert!(!p.initially_hidden(true));
        assert_eq!(p.observe(false), None);
        assert_eq!(p.set_enabled(true), None);
        assert_eq!(p.observe(false), None);
        assert_eq!(p.observe(true), Some(true));
        assert_eq!(p.set_enabled(false), Some(true));
        assert_eq!(p.observe(false), None);
        assert_eq!(p.observe(true), None);
    }
    #[test]
    fn quote_paths_with_spaces_and_unicode() {
        let path = Path::new("Étapes de test").join("Companion.exe");
        let text = String::from_utf16(&command(&path).unwrap()).unwrap();
        assert_eq!(text, format!("\"{}\" --autostart\0", path.display()));
        assert!(command(Path::new(&"a".repeat(280))).is_err())
    }
}
