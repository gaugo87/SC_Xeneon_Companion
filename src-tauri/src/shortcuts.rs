//! Pilot preferences persist semantic labels only. The command, state and
//! confirmation timeout always come from the current allowlisted controls.
use crate::controls::{self, Available, Control};
use sc_telemetry_proto::v1::TelemetryStreamResponse as Frame;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        LazyLock, Mutex,
    },
};

const MODES: [&str; 5] = ["normal", "station", "mining", "salvage", "refueling"];
type Row = [String; 7];
type Rows = BTreeMap<String, Row>;
#[derive(Serialize)]
struct Choice {
    label: &'static str,
    group: &'static str,
    hold: u64,
}
struct Library {
    defaults: Rows,
    actions: Vec<Choice>,
}
fn key(label: &'static str) -> &'static str {
    match label {
        "NAV → SCM" | "SCM → NAV" => "Cycle mode",
        other => other,
    }
}
fn section(c: &Control) -> &'static str {
    match c.label {
        "Laser type" | "Module" | "Consum. 1" | "Consum. 2" | "Consum. 3" | "Jettison" => {
            "Mining tools"
        }
        "Left" | "Right" | "Fracture" | "Disintegrate" | "All heads" => "Salvage tools",
        "ATC" | "Cargo ATC" | "Docking" => "Station",
        "Light amp" => "Flight assists",
        _ => match c.group {
            "Quick" | "Systems & weapons" => "Ship systems",
            group => group,
        },
    }
}
static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
    let mut defaults = Rows::new();
    let mut actions = Vec::new();
    let mut known = HashSet::new();
    for mode in MODES {
        let candidates = controls::shortcut_example(mode);
        let row: Vec<_> = candidates
            .iter()
            .filter(|c| c.group == "Quick")
            .map(|c| key(c.label).to_owned())
            .collect();
        defaults.insert(
            mode.into(),
            row.try_into().expect("seven default pilot controls"),
        );
        for c in candidates {
            let label = key(c.label);
            if known.insert(label) {
                actions.push(Choice {
                    label,
                    group: section(&c),
                    hold: c.confirm_ms,
                });
            }
        }
    }
    Library { defaults, actions }
});
fn path() -> Result<PathBuf, &'static str> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Settings unavailable")?)
            .join("SC Flight Companion")
            .join("settings")
            .join("shortcuts.json"),
    )
}
fn valid(rows: &Rows) -> bool {
    rows.len() == MODES.len()
        && MODES.iter().all(|m| {
            rows.get(*m).is_some_and(|row| {
                row.iter().enumerate().all(|(i, k)| {
                    !row[..i].contains(k) && LIBRARY.actions.iter().any(|a| a.label == k)
                })
            })
        })
}
fn load(path: &Path) -> Option<Rows> {
    if fs::metadata(path).ok()?.len() > 8192 {
        return None;
    }
    let mut rows = serde_json::from_slice::<Rows>(&fs::read(path).ok()?).ok()?;
    // Older preferences have four rows. Preserve all user edits without
    // writing anything to disk until the next explicit Save.
    rows.entry("refueling".to_owned())
        .or_insert_with(|| LIBRARY.defaults["refueling"].clone());
    valid(&rows).then_some(rows)
}
fn save(path: &Path, rows: &Rows) -> Result<(), &'static str> {
    if !valid(rows) {
        return Err("Invalid shortcuts");
    }
    let error = "Could not save shortcuts";
    fs::create_dir_all(path.parent().ok_or(error)?).map_err(|_| error)?;
    let temp = path.with_extension("tmp");
    fs::write(&temp, serde_json::to_vec(rows).map_err(|_| error)?).map_err(|_| error)?;
    fs::rename(&temp, path).map_err(|_| error)
}
static ROWS: LazyLock<Mutex<Rows>> = LazyLock::new(|| {
    let defaults = || LIBRARY.defaults.clone();
    #[cfg(not(test))]
    let rows = path().ok().and_then(|p| load(&p)).unwrap_or_else(defaults);
    #[cfg(test)]
    let rows = defaults();
    Mutex::new(rows)
});
static REVISION: AtomicU64 = AtomicU64::new(0);
pub fn revision() -> u64 {
    REVISION.load(Ordering::Acquire)
}
#[derive(Serialize)]
pub struct Editor {
    rows: Rows,
    defaults: &'static Rows,
    actions: &'static [Choice],
}
#[tauri::command]
pub fn shortcut_editor(window: tauri::WebviewWindow) -> Result<Editor, &'static str> {
    if window.label() != "settings" {
        return Err("Use the settings window");
    }
    let rows = ROWS.lock().map_err(|_| "Settings unavailable")?.clone();
    Ok(Editor {
        rows,
        defaults: &LIBRARY.defaults,
        actions: &LIBRARY.actions,
    })
}
#[tauri::command]
pub fn save_shortcuts(window: tauri::WebviewWindow, rows: Rows) -> Result<(), &'static str> {
    if window.label() != "settings" {
        return Err("Use the settings window");
    }
    {
        let mut current = ROWS.lock().map_err(|_| "Settings unavailable")?;
        save(&path()?, &rows)?;
        *current = rows;
        REVISION.fetch_add(1, Ordering::Release);
    }
    crate::live::shortcuts_changed();
    Ok(())
}

pub fn apply(f: &Frame, available: Option<&Available>, items: Vec<Control>) -> Vec<Control> {
    if controls::role(f) != "Pilot" || items.first().is_none_or(|c| c.group != "Quick") {
        return items;
    }
    let mode = controls::pilot_mode(f);
    let Ok(rows) = ROWS.lock() else {
        return items;
    };
    let row = &rows[mode];
    if row == &LIBRARY.defaults[mode] {
        return items;
    }
    arrange(f, available, items, row)
}
fn arrange(
    f: &Frame,
    available: Option<&Available>,
    mut items: Vec<Control>,
    row: &Row,
) -> Vec<Control> {
    let mut quick = Vec::with_capacity(7);
    let mut extra = None;
    for name in row {
        let mut c = if let Some(i) = items.iter().position(|c| key(c.label) == name) {
            items.remove(i)
        } else {
            let pool = extra.get_or_insert_with(|| controls::extra_ship_keys(f, available));
            if let Some(c) = pool.iter().find(|c| key(c.label) == name) {
                c.clone()
            } else {
                let Some(entry) = LIBRARY.actions.iter().find(|a| a.label == name) else {
                    unreachable!("validated layout")
                };
                Control {
                    label: entry.label,
                    group: "Quick",
                    state: "—",
                    action: None,
                    lit: false,
                    confirm_ms: 0,
                }
            }
        };
        c.group = "Quick";
        quick.push(c);
    }
    // Rehome displaced shortcuts without losing access, or duplicating a control.
    let mut displaced = Vec::new();
    items.retain(|c| {
        if c.group != "Quick" {
            return true;
        }
        if c.action.is_some() {
            displaced.push(c.clone());
        }
        false
    });
    for mut c in displaced {
        let target = match section(&c) {
            "Salvage tools" => "Salvage tools",
            "Flight assists" => "Flight assists",
            _ if items.iter().any(|b| b.group == "Systems & weapons") => "Systems & weapons",
            _ => "Ship systems",
        };
        c.group = target;
        let i = items
            .iter()
            .rposition(|b| b.group == target)
            .map(|p| p + 1)
            .or_else(|| items.iter().position(|b| b.group == "Emergency"))
            .unwrap_or(items.len());
        items.insert(i, c);
    }
    quick.extend(items);
    quick
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refueling_overrides_station_and_preserves_four_row_settings() {
        let defaults = &LIBRARY.defaults;
        assert_eq!(&defaults["normal"][..6], &defaults["refueling"][..6]);
        assert_eq!(defaults["refueling"][6], "Docking");
        assert_eq!(defaults["normal"][6], "Light amp");
        let mut f = controls::fixture(false);
        f.actor.as_mut().unwrap().state.as_mut().unwrap().operator_mode = Some(9);
        assert_eq!(controls::pilot_mode(&f), "refueling");
        let available: Available = ["v_toggle_docking_request".to_owned()].into();
        let items = controls::controls(&f, &available);
        assert_eq!(items[6].action, Some("v_toggle_docking_request"));
        assert_eq!(controls::controls(&f, &Available::new())[6].action, None);
        let path = std::env::temp_dir().join(format!("scfc-legacy-{}.json", std::process::id()));
        let mut legacy = defaults.clone();
        legacy.remove("refueling");
        legacy.get_mut("normal").unwrap().swap(0, 3);
        fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();
        let restored = load(&path).unwrap();
        assert_eq!(restored["normal"], legacy["normal"]);
        assert_eq!(restored["refueling"], defaults["refueling"]);
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn five_distinct_presets_and_persistence() {
        let mut rows = LIBRARY.defaults.clone();
        assert!(valid(&rows));
        assert_ne!(rows["station"], rows["normal"]);
        rows.get_mut("mining").unwrap().swap(0, 5);
        let path =
            std::env::temp_dir().join(format!("scfc-layout-test-{}.json", std::process::id()));
        save(&path, &rows).unwrap();
        assert_eq!(load(&path).unwrap(), rows);
        let previous = rows.clone();
        rows.get_mut("normal").unwrap()[0] = "Engines".into();
        assert!(save(&path, &rows).is_err());
        rows.get_mut("normal").unwrap()[0] = "unknown".into();
        assert!(save(&path, &rows).is_err());
        assert_eq!(load(&path).unwrap(), previous);
        save(&path, &LIBRARY.defaults).unwrap();
        assert_eq!(load(&path).unwrap(), LIBRARY.defaults);
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn pinned_controls_keep_allowlist_status_and_holds() {
        let mut row = LIBRARY.defaults["station"].clone();
        row[0] = "Self-destruct".into();
        row[1] = "VTOL".into();
        row[2] = "Cycle mode".into();
        row[3] = "Jettison".into();
        let f = controls::fixture(false);
        let allowed: Available = [
            "v_power_set_off",
            "v_self_destruct",
            "v_master_mode_set_nav",
            "v_jettison_volatile_cargo",
        ]
        .map(String::from)
        .into();
        let panel = arrange(&f, Some(&allowed), controls::controls(&f, &allowed), &row);
        assert_eq!(panel[0].confirm_ms, 2000);
        assert_eq!(panel[0].action, Some("v_self_destruct"));
        assert_eq!(panel[1].action, None);
        assert_eq!(panel[2].label, "SCM → NAV");
        assert_eq!(panel[3].action, None);
        assert_eq!(panel.iter().filter(|c| c.group == "Quick").count(), 7);
        let off = panel.iter().find(|c| c.label == "Power").unwrap();
        assert_ne!(off.group, "Quick");
        assert_eq!(off.confirm_ms, 1000);
        assert!(panel
            .iter()
            .all(|c| panel.iter().filter(|d| d.label == c.label).count() == 1));
        let blank = Available::new();
        assert!(
            arrange(&f, Some(&blank), controls::controls(&f, &blank), &row)
                .iter()
                .all(|c| c.action.is_none())
        );
    }
}
