//! Last reported loadout. Never infer worn items from ordinary inventory events.
use crate::{
    catalog::{self, Channel},
    live,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    hash::{Hash, Hasher},
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
const RENDERER: &str = include_str!("../../extractor/render.cjs");
#[derive(Deserialize)]
struct Assets {
    build: String,
    install: PathBuf,
    classes: HashMap<String, Vec<String>>,
}
#[derive(Serialize)]
pub struct Outfit {
    revision: String,
    observed: String,
    image: Option<String>,
    partial: bool,
}
#[derive(Default, Hash)]
struct Loadout {
    observed: String,
    slots: BTreeMap<String, String>,
}
fn wearable(port: &str) -> bool {
    matches!(
        port,
        "armor_undersuit"
            | "armor_helmet"
            | "armor_torso"
            | "armor_arms"
            | "armor_legs"
            | "backpack"
            | "armor_backpack"
            | "clothing_hat"
            | "clothing_legs"
            | "clothing_feet"
            | "clothing_hands"
            | "clothing_torso_0"
            | "clothing_torso_1"
            | "clothing_torso_2"
    )
}
fn field<'a>(line: &'a str, tag: &str) -> Option<&'a str> {
    line.split_once(tag)?.1.split_once(']').map(|s| s.0)
}
fn scan(mut stream: impl BufRead, build: &str, actor: Option<&str>) -> Option<Loadout> {
    let mut row = Vec::new();
    stream.read_until(b'\n', &mut row).ok()?;
    if !String::from_utf8_lossy(&row).contains(&format!("Build({build})")) {
        return None;
    }
    let mut result = Loadout::default();
    let mut owner = String::new();
    loop {
        row.clear();
        if stream.read_until(b'\n', &mut row).ok()? == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&row);
        let Some(player) = field(&line, "<AttachmentReceived> Player[") else {
            continue;
        };
        if actor.is_some_and(|a| !a.eq_ignore_ascii_case(player)) {
            continue;
        }
        if player.is_empty() || field(&line, "Status[") != Some("persistent") {
            continue;
        }
        if owner.is_empty() {
            owner = player.to_owned()
        }
        if owner != player {
            return None;
        } // ambiguous offline session
        let Some(port) = field(&line, "Port[").map(str::to_ascii_lowercase) else {
            continue;
        };
        if port == "body_itemport" {
            result = Loadout::default();
            continue;
        }
        if !wearable(&port) {
            continue;
        }
        let Some(class) = field(&line, "Attachment[")
            .and_then(|v| v.split(',').nth(1))
            .map(str::trim)
        else {
            continue;
        };
        if class.is_empty()
            || class.len() > 200
            || !class
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        {
            continue;
        }
        result.slots.insert(port, class.to_owned());
        if let Some(time) = line
            .get(1..20)
            .filter(|s| s.bytes().all(|c| c.is_ascii_digit() || b"T:-".contains(&c)))
        {
            result.observed = time.replace('T', " ");
        }
    }
    (!result.slots.is_empty()).then_some(result)
}
fn read_gear(install: &Path, build: &str, actor: Option<&str>) -> Option<Loadout> {
    let file = File::open(install.join("Game.log")).ok()?;
    if file.metadata().ok()?.len() > 128 * 1024 * 1024 {
        return None;
    }
    scan(BufReader::new(file), build, actor)
}
fn assemble(folder: &Path, ids: &[&str]) -> Option<String> {
    if ids.is_empty() {
        return None;
    }
    let mut buf = Vec::new();
    for id in ids {
        if id.len() != 64 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let file = File::open(folder.join(format!("{id}.gz"))).ok()?;
        let n = GzDecoder::new(file)
            .take(32 * 1024 * 1024)
            .read_to_end(&mut buf)
            .ok()?;
        if n == 0 || n % 44 != 0 || buf.len() > 96 * 1024 * 1024 {
            return None;
        }
    }
    // Same depth-buffer renderer as the reference model. No user-supplied code,
    // shell, filenames or personal data in the command line.
    let bundled = std::env::current_exe().ok()?.parent()?.join("runtime");
    let node = if bundled.is_dir() {
        bundled.join("node.exe")
    } else {
        // Source builds can still use the developer environment created by Build.ps1.
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("SC Flight Companion/runtime/Lib/site-packages/nodejs_wheel/node.exe")
    };
    let mut child = Command::new(node)
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .args([
            "-e",
            &format!("process.argv[5]=1;\n{RENDERER}"),
            "outfit",
            "760",
            "top",
            "2",
            "stdout",
            "-",
        ])
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let written = child.stdin.take()?.write_all(&buf);
    let output = child.wait_with_output().ok()?;
    if written.is_err()
        || !output.status.success()
        || !output.stdout.starts_with(b"\x89PNG\r\n\x1a\n")
    {
        return None;
    }
    Some(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(output.stdout)
    ))
}

fn load_assets(dir: &Path, ch: Channel, version: &str) -> Result<Assets, &'static str> {
    let folder = dir.join("outfits");
    let index = fs::read(folder.join("index.json")).map_err(|_| "Missing clothing index")?;
    let assets: Assets =
        serde_json::from_slice(&index).map_err(|_| "Clothing index unavailable")?;
    if assets.build != version
        || assets
            .install
            .file_name()
            .and_then(|v| v.to_str())
            .is_none_or(|name| !name.eq_ignore_ascii_case(ch.name()))
    {
        return Err("Installation mismatch");
    }

    Ok(assets)
}

pub(crate) fn installation(
    dir: &Path,
    ch: Channel,
    version: &str,
) -> Result<PathBuf, &'static str> {
    Ok(load_assets(dir, ch, version)?.install)
}

fn resolve(
    ch: Channel,
    build: &str,
    actor: Option<&str>,
    previous: &str,
) -> Result<Option<Outfit>, &'static str> {
    let (dir, version) = catalog::active(ch).ok_or("Missing catalogue")?;
    if build != version {
        return Err("Build mismatch");
    }
    let folder = dir.join("outfits");
    let assets = load_assets(&dir, ch, build)?;
    let report = read_gear(&assets.install, build, actor).ok_or("No matching loadout")?;
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    report.hash(&mut hash);
    dir.hash(&mut hash);
    let revision = format!("{:x}", hash.finish());
    if revision == previous {
        return Ok(None);
    }
    let mut meshes = vec![];
    let mut seen = HashSet::new();
    let mut partial = false;
    for class in report.slots.values() {
        if let Some(parts) = assets.classes.get(&class.to_lowercase()) {
            for part in parts {
                if seen.insert(part.as_str()) {
                    meshes.push(part.as_str())
                }
            }
        } else {
            partial = true
        }
    }
    let complete_base = ["armor_undersuit", "armor_helmet"].iter().all(|p| {
        report
            .slots
            .get(*p)
            .is_some_and(|c| assets.classes.contains_key(&c.to_lowercase()))
    });
    let image = if complete_base {
        assemble(&folder, &meshes)
    } else {
        None
    };
    partial |= image.is_none();
    Ok(Some(Outfit {
        revision,
        observed: report.observed,
        image,
        partial,
    }))
}

#[tauri::command]
pub async fn outfit(
    channel: Channel,
    expected: String,
    previous: String,
) -> Result<Option<Outfit>, &'static str> {
    let actor = live::log_actor(channel, false)?;
    tauri::async_runtime::spawn_blocking(move || {
        resolve(channel, &expected, actor.as_deref(), &previous)
    })
    .await
    .map_err(|_| "Outfit unavailable")?
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(player: &str, port: &str, item: &str) -> String {
        format!("<2026-01-01T10:12:34.120Z> [Notice] <AttachmentReceived> Player[{player}] Attachment[id, {item}, 1] Status[persistent] Port[{port}]\n")
    }
    #[test]
    fn report_is_bound_to_actor_build_and_body() {
        let log = format!(
            "Build(123)\n{}{}{}{}{}{}<EquipItem> Class[Other]\n",
            event("A", "Armor_Helmet", "Original"),
            event("A", "Armor_Torso", "Old"),
            event("A", "Body_ItemPort", "New"),
            event("A", "Armor_Helmet", "Current"),
            event("A", "Wep_Sidearm", "Ignored"),
            event("B", "Armor_Helmet", "Other")
        );
        let a = scan(log.as_bytes(), "123", Some("A")).unwrap();
        assert_eq!(a.slots.len(), 1);
        assert_eq!(a.slots["armor_helmet"], "Current");
        assert!(scan(log.as_bytes(), "123", None).is_none());
        assert!(scan(log.as_bytes(), "555", Some("A")).is_none());
        assert!(scan(log.as_bytes(), "123", Some("C")).is_none());
    }
    #[test]
    #[ignore = "requires a same-build log with an equipped suit and helmet"]
    fn recent_outfit() {
        let c = Channel::Ptu;
        let build = catalog::build(c).unwrap();
        let data = resolve(c, &build, None, "").unwrap().unwrap();
        assert!(data.image.is_some());
        assert!(resolve(c, &build, None, &data.revision).unwrap().is_none());
        assert!(resolve(c, "0", None, "").is_err());
    }
}
