//! Public GitHub releases. No URL, file path, or digest comes from the WebView.
use crate::{maintenance, panel, startup, windows_host};
use reqwest::{blocking::Client, redirect, Url};
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{Read, Write},
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tauri::WebviewWindow;

const API: &str = "https://api.github.com/repos/gaugo87/SC_Xeneon_Companion/releases/latest";
const DOWNLOADS: &str = "https://github.com/gaugo87/SC_Xeneon_Companion/releases/download";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const INTERVAL: Duration = Duration::from_secs(6 * 3600);
const MAX_SIZE: u64 = 512 * 1024 * 1024;
const OFFLINE: &str = "Unable to check GitHub for updates.";
const INVALID: &str = "No verifiable Windows installer for this release.";
const FAILED: &str = "Download failed. Please try again.";
const VERIFY: &str = "Installer verification failed. Nothing was installed.";
const BUSY: &str = "Maintenance already running";
const CLOSED: &str = "Close Star Citizen before continuing";
const CHANGED: &str = "The release changed. Check for updates again.";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Release {
    version: String,
    size: u64,
    hash: String,
}
fn version(s: &str) -> Option<[u16; 3]> {
    let mut parts = s.split('.');
    let mut output = [0; 3];
    for n in &mut output {
        let p = parts.next()?;
        *n = p.parse().ok()?;
        if p != n.to_string() {
            return None;
        }
    }
    parts.next().is_none().then_some(output)
}
fn filename(v: &str) -> String {
    format!("SC-Xeneon-Companion-Setup-{v}.exe")
}
fn asset_url(v: &str) -> String {
    format!("{DOWNLOADS}/v{v}/{}", filename(v))
}
fn parse(data: &Value, current: &str) -> Result<Option<Release>> {
    if data["draft"] != false || data["prerelease"] != false {
        return Err(INVALID);
    }
    let v = data["tag_name"]
        .as_str()
        .and_then(|t| t.strip_prefix('v'))
        .ok_or(INVALID)?;
    if version(v).ok_or(INVALID)? <= version(current).ok_or(INVALID)? {
        return Ok(None);
    }
    let name = filename(v);
    let mut matches = data["assets"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .filter(|a| a["name"] == name);
    let a = matches.next().ok_or(INVALID)?;
    if matches.next().is_some()
        || a["state"] != "uploaded"
        || a["browser_download_url"] != asset_url(v)
    {
        return Err(INVALID);
    }
    let hash = a["digest"]
        .as_str()
        .and_then(|h| h.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or(INVALID)?;
    let size = a["size"]
        .as_u64()
        .filter(|s| (1..=MAX_SIZE).contains(s))
        .ok_or(INVALID)?;
    Ok(Some(Release {
        version: v.into(),
        size,
        hash: hash.to_ascii_lowercase(),
    }))
}
fn allowed_redirect(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && matches!(
            url.host_str(),
            Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
        )
}
fn client(asset: bool) -> Result<Client> {
    let redirect = if asset {
        redirect::Policy::custom(|r| {
            if r.previous().len() <= 2 && allowed_redirect(r.url()) {
                r.follow()
            } else {
                r.stop()
            }
        })
    } else {
        redirect::Policy::none()
    };
    Client::builder()
        .https_only(true)
        .user_agent(concat!("SC-Xeneon-Companion/", env!("CARGO_PKG_VERSION")))
        .redirect(redirect)
        .retry(reqwest::retry::never())
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(if asset { 300 } else { 15 }))
        .build()
        .map_err(|_| OFFLINE)
}
fn latest(current: &str) -> Result<Option<Release>> {
    let response = client(false)?
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|_| OFFLINE)?;
    if response.status() != 200 {
        return Err(OFFLINE);
    }
    let mut data = Vec::new();
    response
        .take(1024 * 1024 + 1)
        .read_to_end(&mut data)
        .map_err(|_| OFFLINE)?;
    if data.len() > 1024 * 1024 {
        return Err(INVALID);
    }
    parse(
        &serde_json::from_slice(&data).map_err(|_| INVALID)?,
        current,
    )
}

#[derive(Default)]
struct State {
    checked: Option<Instant>,
    checking: bool,
    error: Option<&'static str>,
    available: Option<Release>,
    announced: Option<String>,
    progress: Option<u8>,
}
static STATE: Mutex<State> = Mutex::new(State {
    checked: None,
    checking: false,
    error: None,
    available: None,
    announced: None,
    progress: None,
});
fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn available_version() -> Option<String> {
    state().available.as_ref().map(|r| r.version.clone())
}
pub fn status() -> Value {
    let auto = startup::app_updates(None).unwrap_or(false);
    let s = state();
    json!({"automatic":auto,"checked":s.checked.is_some(),"checking":s.checking,
        "error":s.error,"version":s.available.as_ref().map(|r|&r.version),"progress":s.progress})
}
impl State {
    fn complete(&mut self, result: Result<Option<Release>>, notify: bool) -> bool {
        self.checking = false;
        self.checked = Some(Instant::now());
        self.error = result.as_ref().err().copied();
        // Keep the last known release on a network failure. Installation always rechecks it.
        if let Ok(release) = result {
            self.available = release
        }
        if self.error.is_none() {
            if let Some(release) = &self.available {
                if self.announced.as_ref() != Some(&release.version) {
                    self.announced = Some(release.version.clone());
                    return notify;
                }
            }
        }
        false
    }
}
async fn refresh(manual: bool) -> Result<Value> {
    {
        let mut s = state();
        if s.checking || s.progress.is_some() {
            return Err(BUSY);
        }
        if !manual && s.checked.is_some_and(|t| t.elapsed() < INTERVAL) {
            drop(s);
            return Ok(status());
        }
        s.checking = true;
    }
    let found = tauri::async_runtime::spawn_blocking(|| latest(CURRENT))
        .await
        .unwrap_or(Err(OFFLINE));
    let notify = !manual && startup::app_updates(None).unwrap_or(false);
    let announce = state().complete(found, notify);
    if announce {
        panel::notify_update(3)
    }
    panel::release_changed();
    Ok(status())
}
pub async fn watch() {
    loop {
        if startup::app_updates(None).unwrap_or(false) {
            let _ = refresh(false).await;
        }
        tokio::time::sleep(INTERVAL).await;
    }
}
fn settings_only(window: &WebviewWindow) -> Result<()> {
    if window.label() != "settings" {
        return Err("Use the settings window");
    }
    Ok(())
}
#[tauri::command]
pub async fn check_release(window: WebviewWindow) -> Result<Value> {
    settings_only(&window)?;
    refresh(true).await
}
#[tauri::command]
pub fn release_status() -> Value {
    status()
}
#[tauri::command]
pub fn release_preference(window: WebviewWindow, enabled: bool) -> Result<Value> {
    settings_only(&window)?;
    startup::app_updates(Some(enabled)).map_err(|_| "Cannot save update preference.")?;
    Ok(status())
}
fn copy_setup(
    mut input: impl Read,
    mut file: impl Write,
    expected: u64,
    mut progress: impl FnMut(u8),
) -> Result<()> {
    let mut bytes = 0;
    let mut buf = [0; 65536];
    let mut last = 0;
    loop {
        let n = input.read(&mut buf).map_err(|_| FAILED)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        if bytes > expected {
            return Err(VERIFY);
        }
        file.write_all(&buf[..n]).map_err(|_| FAILED)?;
        let percent = ((bytes * 100) / expected) as u8;
        if percent != last {
            progress(percent);
            last = percent
        }
    }
    if bytes != expected {
        return Err(VERIFY);
    }
    file.flush().map_err(|_| FAILED)
}
fn download(release: &Release, output: File, progress: impl FnMut(u8)) -> Result<()> {
    let response = client(true)?
        .get(asset_url(&release.version))
        .send()
        .map_err(|_| FAILED)?;
    if response.status() != 200 {
        return Err(FAILED);
    }
    if response.content_length().is_some_and(|n| n != release.size) {
        return Err(VERIFY);
    }
    copy_setup(response, output, release.size, progress)
}
fn install(release: Release) -> Result<()> {
    // Do not install a withdrawn or replaced asset, even if the version string is unchanged.
    if latest(CURRENT)?.as_ref() != Some(&release) {
        return Err(CHANGED);
    }
    let dir = tempfile::Builder::new()
        .prefix("scx-update-")
        .tempdir()
        .map_err(|_| FAILED)?;
    let output =
        File::create_new(dir.path().join(filename(&release.version))).map_err(|_| FAILED)?;
    download(&release, output, |p| state().progress = Some(p))?;
    if !matches!(windows_host::detect(), Ok(None)) {
        return Err(CLOSED);
    }
    // The bundled helper locks the file, checks its SHA-256 and product metadata,
    // then keeps it alive until Setup exits, even across a companion restart.
    let result = maintenance::script("Update.ps1")?
        // Setup needs to rename the old app folder while the helper is alive.
        .current_dir(std::env::temp_dir())
        .args([
            "-Current",
            CURRENT,
            "-Release",
            &release.version,
            "-Checksum",
            &release.hash,
        ])
        .arg("-DownloadDirectory")
        .arg(dir.path())
        .status()
        .map_err(|_| FAILED)?;
    match result.code() {
        Some(0) => Ok(()),
        Some(2) => Err(CLOSED),
        Some(3) => Err(VERIFY),
        _ => Err(FAILED),
    }
}
#[tauri::command]
pub async fn install_release(window: WebviewWindow, version: String) -> Result<()> {
    let job = maintenance::start(&window, 6)?;
    let release = {
        let mut s = state();
        if s.checking || s.progress.is_some() {
            return Err(BUSY);
        }
        let r = s
            .available
            .clone()
            .filter(|r| r.version == version)
            .ok_or(CHANGED)?;
        s.progress = Some(0);
        r
    };
    let result = tauri::async_runtime::spawn_blocking(move || {
        let _job = job;
        install(release)
    })
    .await
    .unwrap_or(Err(FAILED));
    state().progress = None;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Value {
        json!({"tag_name":"v1.0.10","draft":false,"prerelease":false,
            "assets":[{"name":filename("1.0.10"),"state":"uploaded","size":1000,
            "browser_download_url":asset_url("1.0.10"), "digest":format!("sha256:{}","ab".repeat(32))}]})
    }

    #[test]
    fn newer_stable_only() {
        let data = example();
        assert_eq!(parse(&data, "1.0.2").unwrap().unwrap().version, "1.0.10");
        assert_eq!(parse(&data, "1.0.10"), Ok(None));
        assert_eq!(parse(&data, "1.1.0"), Ok(None));
        for bad in [
            "1.0",
            "1.0.10.1",
            "1.0.2-beta",
            "1.+2.0",
            "1.01.2",
            "../2.0.0",
        ] {
            assert!(version(bad).is_none());
        }
        for field in ["draft", "prerelease"] {
            let mut d = example();
            d[field] = json!(true);
            assert_eq!(parse(&d, "1.0.1"), Err(INVALID));
        }
    }
    #[test]
    fn only_exact_installer_with_valid_metadata() {
        for (field, bad) in [
            ("name", json!("setup.exe")),
            ("digest", Value::Null),
            ("digest", json!(format!("sha256:{}", "g".repeat(64)))),
            ("digest", json!("sha256:abcd")),
            ("size", json!(0)),
            ("size", json!(MAX_SIZE + 1)),
            ("state", json!("new")),
            (
                "browser_download_url",
                json!("https://example.org/setup.exe"),
            ),
        ] {
            let mut d = example();
            d["assets"][0][field] = bad;
            assert_eq!(parse(&d, "1.0.1"), Err(INVALID));
        }
        let mut d = example();
        d["assets"] = json!([d["assets"][0], d["assets"][0]]);
        assert_eq!(parse(&d, "1.0.1"), Err(INVALID));
        assert!(allowed_redirect(
            &Url::parse("https://release-assets.githubusercontent.com/file").unwrap()
        ));
        for bad in [
            "http://objects.githubusercontent.com/file",
            "https://objects.githubusercontent.com.attacker.invalid",
            "https://github.com@objects.githubusercontent.com",
            "https://objects.githubusercontent.com:8888",
        ] {
            assert!(!allowed_redirect(&Url::parse(bad).unwrap()));
        }
    }
    #[test]
    fn notify_once_and_keep_last_offer_if_offline() {
        let mut s = State::default();
        let r = parse(&example(), "1.0.1");
        assert!(s.complete(r.clone(), true));
        assert!(!s.complete(Err(OFFLINE), true));
        assert_eq!(s.available, r.clone().unwrap());
        assert!(!s.complete(r.clone(), true));
        assert_eq!(s.error, None);
        assert!(!s.complete(Ok(None), true));
        assert_eq!(s.available, None);
        let mut s = State::default();
        assert!(!s.complete(r.clone(), false));
        assert!(!s.complete(r, true));
    }
    #[test]
    fn require_exact_length() {
        let input = vec![42u8; 100_000];
        let mut output = Vec::new();
        let mut events = Vec::new();
        copy_setup(&input[..], &mut output, 100_000, |p| events.push(p)).unwrap();
        assert_eq!(input, output);
        assert_eq!(events, vec![65, 100]);
        for size in [99_999, 100_001] {
            assert_eq!(
                copy_setup(&input[..], std::io::sink(), size, |_| {}),
                Err(VERIFY)
            );
        }
    }
    #[test]
    #[ignore = "Uses the public release API and downloads an installer without running it"]
    fn live_public_download() {
        let r = latest("0.0.0").unwrap().unwrap();
        let f = tempfile::tempfile().unwrap();
        download(&r, f, |_| {}).unwrap();
    }
}
