//! Optional push-to-talk. The webview receives a temporary Realtime secret only.
use crate::{live, windows_host as host};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use tauri::{Manager, WebviewWindow};
use windows_sys::Win32::Security::Credentials::{CredDeleteW, CRED_TYPE_GENERIC};
use zeroize::Zeroizing;
type Result<T> = std::result::Result<T, &'static str>;
const PROMPT: &str = include_str!("../../ai/prompt.md");
const MODEL: &str = "gpt-realtime-2.1-mini";
const UNAVAILABLE: &str = "Voice unavailable";
fn name() -> Vec<u16> {
    "SC Xeneon Companion/OpenAI\0".encode_utf16().collect()
}
fn path() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(UNAVAILABLE)?)
            .join("SC Flight Companion")
            .join("voice.json"),
    )
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Config {
    enabled: bool,
    actions: bool,
    key: u16,
    sink: String,
    volume: u8,
}
fn valid(c: &Config) -> bool {
    (c.key == 0
        || (0x70..=0x87).contains(&c.key)
        || (0x60..=0x6f).contains(&c.key)
        || (0x41..=0x5a).contains(&c.key)
        || (0x30..=0x39).contains(&c.key)
        || matches!(c.key, 0x13 | 0x14 | 0x2d | 0x91 | 0xa3 | 0xa5))
        && c.volume <= 100
        && c.sink.len() <= 256
}
// Store the timbre separately so older experimental builds can still read voice.json.
const VOICES: [&str; 10] = [
    "marin", "cedar", "alloy", "ash", "ballad", "coral", "echo", "sage", "shimmer", "verse",
];
fn selected_voice() -> &'static str {
    let name = path()
        .ok()
        .and_then(|p| fs::read_to_string(p.with_file_name("voice-name.txt")).ok());
    VOICES
        .iter()
        .copied()
        .find(|&v| Some(v) == name.as_deref())
        .unwrap_or("marin")
}
fn config() -> &'static Mutex<Config> {
    static SAVED: OnceLock<Mutex<Config>> = OnceLock::new();
    SAVED.get_or_init(|| {
        Mutex::new(
            path()
                .ok()
                .and_then(|p| fs::read(p).ok())
                .and_then(|bytes| serde_json::from_slice::<Config>(&bytes).ok())
                .filter(valid)
                .unwrap_or(Config {
                    volume: 75,
                    ..Default::default()
                }),
        )
    })
}
fn usable_key(key: &str) -> bool {
    (12..=1024).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic())
}
fn current() -> Config {
    config().lock().unwrap_or_else(|e| e.into_inner()).clone()
}
#[tauri::command]
pub fn voice_config(
    window: WebviewWindow,
    change: Option<Config>,
    voice: Option<String>,
    secret: Option<String>,
    forget: bool,
) -> Result<Value> {
    let editing = window.label() == "settings";
    if !editing && (change.is_some() || voice.is_some() || secret.is_some() || forget) {
        return Err(UNAVAILABLE);
    }
    if let Some(mut c) = change {
        if !valid(&c) || voice.as_deref().is_some_and(|v| !VOICES.contains(&v)) {
            return Err("Invalid voice settings");
        }
        if forget {
            c.enabled = false;
            if unsafe { CredDeleteW(name().as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
                && host::read_name(&name()).is_some()
            {
                return Err("Cannot forget the API key");
            }
        } else if let Some(key) = secret {
            let key = Zeroizing::new(key);
            if !usable_key(&key) {
                return Err("Invalid API key");
            }
            host::save_name(name(), key).map_err(|_| "Cannot save the API key")?;
        }
        if c.enabled && host::read_name(&name()).is_none() {
            return Err("Enter an API key first");
        }
        c.actions &= c.enabled;
        let p = path()?;
        fs::create_dir_all(p.parent().unwrap()).map_err(|_| UNAVAILABLE)?;
        if let Some(voice) = voice {
            fs::write(p.with_file_name("voice-name.txt"), voice).map_err(|_| UNAVAILABLE)?;
        }
        fs::write(p, serde_json::to_vec(&c).map_err(|_| UNAVAILABLE)?).map_err(|_| UNAVAILABLE)?;
        *config().lock().map_err(|_| UNAVAILABLE)? = c;
        if let Some(w) = window.get_webview_window("main") {
            let _ = w.eval("window.refreshVoice?.()");
        }
    }
    let cfg = current();
    // The panel only needs a local presence check. Never expose the credential.
    let saved = (editing || (window.label() == "main" && cfg.enabled))
        && host::read_name(&name()).is_some_and(|key| usable_key(&key));
    Ok(json!({"config":cfg,"voice":selected_voice(),"voices":VOICES,"saved":saved}))
}
fn session(voice: &str) -> Value {
    json!({"expires_after":{"anchor":"created_at","seconds":60},
        "session":{"type":"realtime","model":MODEL,"instructions":PROMPT,
            "audio":{"input":{"format":{"type":"audio/pcm","rate":24000},"turn_detection":null},
                     "output":{"format":{"type":"audio/pcm","rate":24000},"voice":voice}}}})
}
#[tauri::command]
pub async fn voice_ticket(window: WebviewWindow) -> Result<Value> {
    if window.label() != "main" || !current().enabled {
        return Err(UNAVAILABLE);
    }
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    {
        let mut last = LAST.lock().map_err(|_| UNAVAILABLE)?;
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
            return Err("Please wait a few seconds");
        }
        *last = Some(Instant::now());
    }
    let key = host::read_name(&name()).ok_or("Enter an API key first")?;
    let res = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|_| UNAVAILABLE)?
        .post("https://api.openai.com/v1/realtime/client_secrets")
        .bearer_auth(key.as_str())
        .header("Content-Type", "application/json")
        .body(session(selected_voice()).to_string())
        .send()
        .await
        .map_err(|_| "Voice connection failed")?;
    match res.status().as_u16() {
        200..=299 => (),
        401 | 403 => return Err("Check your API key and permissions"),
        429 => return Err("OpenAI limit reached"),
        _ => return Err("Could not start OpenAI Realtime"),
    }
    let reply: Value = serde_json::from_slice(&res.bytes().await.map_err(|_| UNAVAILABLE)?)
        .map_err(|_| UNAVAILABLE)?;
    let value = reply["value"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(UNAVAILABLE)?;
    if !current().enabled {
        return Err(UNAVAILABLE);
    }
    Ok(json!({"value":value,"model":MODEL}))
}
fn allowed(c: &Config) -> bool {
    c.enabled && c.actions
}
#[tauri::command]
pub fn voice_actions(window: WebviewWindow, session: u64) -> Result<Vec<String>> {
    if window.label() != "main" || !allowed(&current()) {
        return Err(UNAVAILABLE);
    }
    Ok(live::voice_actions(session))
}
#[tauri::command]
pub async fn voice_action(window: WebviewWindow, action: String, session: u64) -> Result<()> {
    if window.label() != "main" || !allowed(&current()) || action.is_empty() {
        return Err(UNAVAILABLE);
    }
    let (_tx, rx) = tokio::sync::oneshot::channel();
    live::api_action_for(&window, &action, "", rx, Some(session)).await
}

#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(key: i32) -> i16;
}
// Observe only the configured key. Do not intercept or synthesize input.
pub async fn hotkey(app: tauri::AppHandle) {
    let (mut last, mut held, mut sent) = (0u16, false, false);
    loop {
        let cfg = current();
        let key = if cfg.enabled { cfg.key } else { 0 };
        let foreground = key != 0 && live::game_foreground().unwrap_or(sent);
        let down = foreground && unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
        if sent && (!down || key != last) {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.eval(if foreground && last == key {
                    "window.voiceKey?.('up')"
                } else {
                    "window.voiceKey?.('cancel')"
                });
            }
            sent = false;
        } else if down && !held && key == last {
            if let Some(w) = app.get_webview_window("main") {
                if w.is_visible().unwrap_or(false) {
                    sent = w.eval("window.voiceKey?.('down')").is_ok();
                }
            }
        }
        held = down || !foreground;
        last = key;
        tokio::time::sleep(Duration::from_millis(if key == 0 {
            500
        } else if foreground {
            24
        } else {
            150
        }))
        .await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manual_turns_and_separate_opt_in() {
        assert!(!PROMPT.trim().is_empty());
        assert!(!usable_key("") && !usable_key("            "));
        assert!(usable_key("local-test-fixture"));
        assert_eq!(
            session("marin")["session"]["audio"]["input"]["turn_detection"],
            Value::Null
        );
        for v in VOICES {
            assert_eq!(session(v)["session"]["audio"]["output"]["voice"], v);
        }
        let mut c = Config::default();
        assert!(!allowed(&c));
        c.enabled = true;
        assert!(!allowed(&c));
        c.actions = true;
        assert!(allowed(&c));
        c.enabled = false;
        assert!(!allowed(&c));
        c.key = 1;
        assert!(!valid(&c));
        c.key = 120;
        assert!(valid(&c));
    }
}
