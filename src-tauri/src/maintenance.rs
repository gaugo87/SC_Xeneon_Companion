//! Fixed, bundled operations only. The webview never supplies a shell command.
use crate::{
    catalog::{self, Channel},
    windows_host,
};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, AtomicU8, Ordering},
    sync::Mutex,
    time::Instant,
};
use tauri::{Manager, WebviewWindow};

static RUNNING: AtomicU8 = AtomicU8::new(0);
// A settings window can be closed and reopened while the worker is still alive.
static LAST_SUCCESS: AtomicU8 = AtomicU8::new(0);
const BUSY: &str = "Maintenance already running";
const FAILED: &str = "Catalog operation failed";
const UNAVAILABLE: &str = "Check the companion and game installations";
const CLOSED: &str = "Close Star Citizen before continuing";

// No console output, installation path or game data is exposed to the webview.
struct Progress {
    channel: Channel,
    started: Instant,
    phase: u8,
    rendered: Option<(u32, u32)>,
}
static PROGRESS: Mutex<Option<Progress>> = Mutex::new(None);

impl Progress {
    fn new(channel: Channel) -> Self {
        Self {
            channel,
            started: Instant::now(),
            phase: 0,
            rendered: None,
        }
    }

    fn observe(&mut self, line: &str) {
        let mut words = line.split_ascii_whitespace();
        let first = words.next();
        if first == Some("Rendered") && self.phase == 2 {
            if let (Some(a), Some("/"), Some(b)) = (words.next(), words.next(), words.next()) {
                if let (Ok(done), Ok(total)) = (a.parse::<u32>(), b.parse::<u32>()) {
                    if total > 0 && done <= total {
                        self.rendered = Some((done, total))
                    }
                }
            }
            return;
        }
        if first != Some(self.channel.name()) {
            return;
        }
        let Some(build) = words.next() else { return };
        if !build.bytes().all(|b| b.is_ascii_digit()) {
            return;
        }
        let stage = match words.next() {
            Some("pak" | "soc" | "regions" | "gear" | "plans" | "contracts" | "mine" | "shops") => {
                1
            }
            Some("mesh") => 2,
            Some("catalog") => 3,
            Some("published") => 4,
            _ => return,
        };
        if stage > self.phase {
            self.phase = stage;
            self.rendered = None
        }
    }
}
#[tauri::command]
pub fn catalog_progress() -> Option<Value> {
    let guard = PROGRESS.lock().ok()?;
    let p = guard.as_ref()?;
    Some(
        json!({"channel":p.channel.name(),"elapsed":p.started.elapsed().as_secs(),
        "phase":p.phase,"rendered":p.rendered}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_uses_only_valid_current_channel_output() {
        let mut p = Progress::new(Channel::Live);
        for line in [
            "PTU 12 published",
            "LIVE 12 needs update",
            "Rendered 20 / 40",
        ] {
            p.observe(line)
        }
        assert_eq!(p.phase, 0);
        assert!(p.rendered.is_none());
        for line in [
            "LIVE 12 pak",
            "LIVE 12 plans",
            "LIVE 12 mesh",
            "Rendered 75 / 300",
            "Rendered 500 / 300",
            "Rendered 3 / 0",
            "LIVE 12 soc",
        ] {
            p.observe(line)
        }
        assert_eq!(p.phase, 2);
        assert_eq!(p.rendered, Some((75, 300)));
        p.observe("LIVE 12 catalog");
        assert_eq!(p.phase, 3);
        assert!(p.rendered.is_none());
        p.observe("LIVE 12 published");
        assert_eq!(p.phase, 4);
    }
}
pub(crate) struct Job;
impl Drop for Job {
    fn drop(&mut self) {
        *PROGRESS.lock().unwrap() = None;
        RUNNING.store(0, Ordering::Release)
    }
}
pub(crate) fn start(window: &WebviewWindow, id: u8) -> Result<Job, &'static str> {
    if window.label() != "settings" {
        return Err("Use the settings window");
    }
    if !matches!(windows_host::detect(), Ok(None)) {
        return Err(CLOSED);
    }
    RUNNING
        .compare_exchange(0, id, Ordering::AcqRel, Ordering::Acquire)
        .map_err(|_| BUSY)?;
    Ok(Job)
}
pub(crate) fn script(name: &str) -> Result<Command, &'static str> {
    let exe = env::current_exe().map_err(|_| UNAVAILABLE)?;
    let dir = exe.parent().ok_or(UNAVAILABLE)?.join("tools");
    let file = dir.join(name);
    if !file.is_file() {
        return Err(UNAVAILABLE);
    }
    let ps = std::path::PathBuf::from(env::var_os("SystemRoot").ok_or(UNAVAILABLE)?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut cmd = Command::new(ps);
    cmd.current_dir(&dir)
        .creation_flags(0x08000000)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(file);
    Ok(cmd)
}

#[tauri::command]
pub async fn inspection() -> Result<Value, &'static str> {
    tauri::async_runtime::spawn_blocking(||{
        let mut data=json!({"version":env!("CARGO_PKG_VERSION"),"running":RUNNING.load(Ordering::Acquire),
           "game":!matches!(windows_host::detect(),Ok(None)),
           "first":catalog::active(Channel::Live).is_none() && catalog::active(Channel::Ptu).is_none()});
        let options=env::var_os("LOCALAPPDATA").and_then(|base|fs::read(std::path::PathBuf::from(base)
            .join("SC Flight Companion").join("catalog-options.json")).ok())
            .and_then(|blob|serde_json::from_slice::<Value>(&blob).ok()).unwrap_or_default();
        data["lastSuccess"]=json!(LAST_SUCCESS.load(Ordering::Acquire));
        data["translations"]=json!(options["translations"]!=false);
        data["manual"]=json!(options["root"].is_string());
        let scan=script("Build.ps1").and_then(|mut cmd|{
            let out=cmd.arg("-Inspect").output().map_err(|_|UNAVAILABLE)?;
            if !out.status.success(){return Err(UNAVAILABLE)}
            serde_json::from_slice::<Value>(&out.stdout).map_err(|_|UNAVAILABLE)
        });
        if let Ok(rows)=scan {data["rows"]=rows}
        else {data["error"]=json!(UNAVAILABLE)}
        data["release"]=crate::updates::status();
        Ok(data)
    }).await.map_err(|_|UNAVAILABLE)?
}

#[tauri::command]
pub async fn rebuild(window: WebviewWindow, channel: Channel) -> Result<(), &'static str> {
    let job = start(&window, if channel == Channel::Live { 1 } else { 2 })?;
    LAST_SUCCESS.store(0, Ordering::Release);
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _job = job;
        let mut cmd = script("Build.ps1")?;
        *PROGRESS.lock().unwrap() = Some(Progress::new(channel));
        // Drain stdout while the worker runs. An unread stderr pipe could block it.
        let mut child = cmd
            .args(["-Channel", channel.name(), "-Force"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| FAILED)?;
        if let Some(stdout) = child.stdout.take() {
            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if let Some(p) = PROGRESS.lock().unwrap().as_mut() {
                            p.observe(&String::from_utf8_lossy(&buf))
                        }
                    }
                }
            }
        }
        let result = child.wait().map_err(|_| FAILED)?;
        // A failure in a secondary visual stage can follow successful publication.
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.eval("location.reload()");
        }
        if result.success() {
            LAST_SUCCESS.store(
                if channel == Channel::Live { 1 } else { 2 },
                Ordering::Release,
            );
            Ok(())
        } else {
            Err(FAILED)
        }
    })
    .await
    .map_err(|_| FAILED)?
}

#[tauri::command]
pub async fn choose_update(window: WebviewWindow) -> Result<(), &'static str> {
    let job = start(&window, 3)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _job = job;
        let out = script("Update.ps1")?
            .current_dir(std::env::temp_dir())
            .arg("-Current")
            .arg(env!("CARGO_PKG_VERSION"))
            .output()
            .map_err(|_| FAILED)?;
        if out.status.success() {
            Ok(())
        } else {
            Err("Select a newer SC Xeneon Companion installer")
        }
    })
    .await
    .map_err(|_| FAILED)?
}

#[tauri::command]
pub async fn catalog_option(window: WebviewWindow, choice: String) -> Result<(), &'static str> {
    if !matches!(
        choice.as_str(),
        "folder" | "auto" | "translations" | "original"
    ) {
        return Err(FAILED);
    }
    let job = start(&window, 4)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _job = job;
        let output = script("Options.ps1")?
            .arg("-Choice")
            .arg(choice)
            .output()
            .map_err(|_| FAILED)?;
        if output.status.success() {
            Ok(())
        } else {
            Err("Check the StarCitizen folder")
        }
    })
    .await
    .map_err(|_| FAILED)?
}

pub async fn first_run(app: tauri::AppHandle) {
    let Some(base) = env::var_os("LOCALAPPDATA") else {
        return;
    };
    let dir = std::path::PathBuf::from(base).join("SC Flight Companion");
    let seen = dir.join("setup.seen");
    if seen.exists()
        || catalog::active(Channel::Live).is_some()
        || catalog::active(Channel::Ptu).is_some()
        || !matches!(windows_host::detect(), Ok(None))
    {
        return;
    }
    if crate::panel::settings(app, Channel::Live).await.is_ok() {
        let _ = fs::create_dir_all(&dir);
        let _ = fs::write(seen, b"1");
    }
}

static BRIEF_REVISION: AtomicU64 = AtomicU64::new(0);
pub fn brief_revision() -> u64 {
    BRIEF_REVISION.load(Ordering::Acquire)
}

fn translation_worker(request: Value) -> Result<Value, &'static str> {
    let output = script("Build.ps1")?
        .arg("-Translation")
        .env("SCFC_TRANSLATION", request.to_string())
        .output()
        .map_err(|_| FAILED)?;
    if !output.status.success() {
        return Err(UNAVAILABLE);
    }
    let response: Value = serde_json::from_slice(&output.stdout).map_err(|_| FAILED)?;
    if request["scope"] == "briefs"
        && response.get("error").is_none()
        && response.get("enabled").is_some()
        && (matches!(
            request["action"].as_str(),
            Some("apply" | "import" | "enable" | "disable")
        ) || request["action"] == "poll" && response["result"] == "updated")
    {
        BRIEF_REVISION.fetch_add(1, Ordering::Release);
    }
    Ok(response)
}

#[tauri::command]
pub async fn translation(
    window: WebviewWindow,
    channel: Channel,
    build: String,
    action: String,
    source: String,
    auto: bool,
    scope: String,
) -> Result<Value, &'static str> {
    let allowed = match scope.as_str() {
        "game" => matches!(action.as_str(), "read" | "apply" | "disable" | "restore"),
        "briefs" => matches!(
            action.as_str(),
            "read" | "apply" | "import" | "enable" | "disable" | "stop"
        ),
        _ => false,
    };
    if window.label() != "settings" || source.chars().count() > 4096 || !allowed {
        return Err(FAILED);
    }
    let job = if scope == "game" && matches!(action.as_str(), "apply" | "restore") {
        Some(start(&window, 5)?)
    } else if action != "read" {
        RUNNING
            .compare_exchange(0, 5, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| BUSY)?;
        Some(Job)
    } else {
        None
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _job = job;
        translation_worker(json!({"channel":channel,"build":build,"action":action,
            "source":source,"auto":auto,"scope":scope}))
    })
    .await
    .map_err(|_| FAILED)?
}

async fn check_translation(channel: &'static str, build: &str) {
    if build.is_empty() || !build.bytes().all(|b| b.is_ascii_digit()) {
        return;
    }
    let version = build.to_owned();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let Some(app) = env::var_os("LOCALAPPDATA") else {
            return;
        };
        let base = std::path::PathBuf::from(app)
            .join("SC Flight Companion")
            .join("translations")
            .join(channel)
            .join(&version);
        let Ok(dirs) = base.read_dir() else { return };
        let due = dirs
            .flatten()
            .filter_map(|d| fs::read(d.path().join("source.json")).ok())
            .filter_map(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .any(|v| {
                let now = std::time::UNIX_EPOCH
                    .elapsed()
                    .unwrap_or_default()
                    .as_secs();
                let last = v["checked"].as_u64().unwrap_or(0);
                v["auto"] == true && (v["result"] == "game" || now < last || now - last >= 3600)
            });
        if !due
            || !matches!(windows_host::detect(), Ok(None))
            || RUNNING
                .compare_exchange(0, 5, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
        {
            return;
        }
        let _job = Job;
        let _ = translation_worker(json!({"channel":channel,"build":version,"action":"poll"}));
    })
    .await;
}

async fn check_briefs(channel: Channel, version: &str) {
    let build = version.to_owned();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        if !crate::mission::brief_due(channel, &build)
            || RUNNING
                .compare_exchange(0, 5, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
        {
            return;
        }
        let _job = Job;
        let _ = translation_worker(
            json!({"scope":"briefs","channel":channel,"build":build,"action":"poll"}),
        );
    })
    .await;
}

pub async fn watch_updates() {
    let mut last = [String::new(), String::new()];
    loop {
        if let Ok(scan) = inspection().await {
            if scan["running"] == 0 {
                for (i, key) in ["LIVE", "PTU"].iter().enumerate() {
                    let row = &scan["rows"][*key];
                    if let Some(version) = row["build"].as_str() {
                        if scan["game"] == false {
                            check_translation(key, version).await;
                        }
                        if row["catalog"] == version {
                            check_briefs(
                                if *key == "LIVE" {
                                    Channel::Live
                                } else {
                                    Channel::Ptu
                                },
                                version,
                            )
                            .await;
                        }
                    }
                    if row["state"] == "current" {
                        last[i].clear();
                    }
                    if row["state"] == "stale" && row["catalog"] != row["build"] {
                        if let Some(version) = row["build"].as_str() {
                            if last[i] != version {
                                crate::panel::notify_update(i + 1);
                                last[i] = version.to_owned();
                            }
                        }
                    }
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(120)).await;
    }
}
