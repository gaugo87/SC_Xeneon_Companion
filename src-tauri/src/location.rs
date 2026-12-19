//! A local inventory request can establish a past stop, never a current position.
use crate::{
    catalog::{self, Channel},
    live, outfit,
};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::{
    fs::File,
    io::{BufRead, BufReader},
};

struct Stop {
    code: String,
    observed: String,
    moved: bool,
}

#[derive(Serialize)]
pub struct PlaceHint {
    name: String,
    system: String,
    observed: String,
    moved: bool,
    site: Option<String>,
}

fn stop(mut reader: impl BufRead, build: &str, actor: Option<&str>) -> Option<Stop> {
    let mut row = Vec::new();
    reader.read_until(b'\n', &mut row).ok()?;
    if !String::from_utf8_lossy(&row).contains(&format!("Build({build})")) {
        return None;
    }
    let mut owner = String::new();
    let mut last: Option<Stop> = None;
    loop {
        row.clear();
        if reader.read_until(b'\n', &mut row).ok()? == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&row);
        let update = line.contains("<Update Inventory Location>");
        if !update && !line.contains("<RequestLocationInventory>") {
            continue;
        }
        let Some((player, tail)) = line
            .split_once("Player")
            .and_then(|(_, v)| v.trim_start().strip_prefix('['))
            .and_then(|v| v.split_once(']'))
        else {
            continue;
        };
        if player.is_empty() || actor.is_some_and(|who| !player.eq_ignore_ascii_case(who)) {
            continue;
        }
        if owner.is_empty() {
            owner = player.to_owned()
        }
        if !owner.eq_ignore_ascii_case(player) {
            return None;
        }
        if update {
            if let Some(s) = last.as_mut() {
                s.moved = true
            }
            continue;
        }
        let Some((code, _)) = tail
            .split_once("requested inventory for Location[")
            .and_then(|(_, v)| v.split_once(']'))
        else {
            continue;
        };
        let Some(stamp) = line
            .get(1..20)
            .filter(|s| s.bytes().all(|c| c.is_ascii_digit() || b"T:-".contains(&c)))
        else {
            continue;
        };
        if !code.is_empty()
            && code.len() <= 256
            && code
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
        {
            last = Some(Stop {
                code: code.into(),
                observed: stamp.replace('T', " "),
                moved: false,
            });
        }
    }
    last
}

fn resolve(db: &Connection, s: Stop) -> Option<PlaceHint> {
    // Walk only the recorded location's own ancestors. Never substitute a sibling site.
    let mut query = db
        .prepare(
            "WITH RECURSIVE tree(record,name,parent,depth) AS (
        SELECT record,name,parent,0 FROM locations WHERE record=?1 COLLATE NOCASE
        UNION ALL SELECT l.record,l.name,l.parent,t.depth+1 FROM locations l
        JOIN tree t ON l.record=t.parent WHERE t.depth<12
    ) SELECT record,trim(name),coalesce(parent,'')='',EXISTS(
        SELECT 1 FROM mining_locations m WHERE m.location=t.record)
        FROM tree t ORDER BY depth",
        )
        .ok()?;
    let code = s.code.strip_prefix("StarMapObject.").unwrap_or(&s.code);
    let mut rows = query.query([format!("StarMapObject.{code}")]).ok()?;
    let mut name = String::new();
    let mut site = None;
    while let Some(row) = rows.next().ok()? {
        let label: String = row.get(1).ok()?;
        if label.is_empty() || label.starts_with(['@', '<']) {
            continue;
        }
        if row.get::<_, bool>(2).ok()? {
            if name.is_empty() {
                return None;
            }
            return Some(PlaceHint {
                name,
                system: label,
                observed: s.observed,
                moved: s.moved,
                site,
            });
        }
        if name.is_empty() {
            name = label
        }
        if site.is_none() && !s.moved && row.get::<_, bool>(3).ok()? {
            site = Some(row.get(0).ok()?)
        }
    }
    None
}

fn lookup(channel: Channel, build: &str, actor: Option<&str>) -> Option<PlaceHint> {
    let (dir, version) = catalog::active(channel)?;
    if version != build {
        return None;
    }
    let root = outfit::installation(&dir, channel, build).ok()?;
    let log = File::open(root.join("Game.log")).ok()?;
    if log.metadata().ok()?.len() > 128 * 1024 * 1024 {
        return None;
    }
    let last = stop(BufReader::new(log), build, actor)?;
    let db =
        Connection::open_with_flags(dir.join("catalog.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .ok()?;
    resolve(&db, last)
}

#[tauri::command]
pub async fn last_place(channel: Channel, expected: String) -> Option<PlaceHint> {
    let actor = live::log_actor(channel, true).ok()?;
    tauri::async_runtime::spawn_blocking(move || lookup(channel, &expected, actor.as_deref()))
        .await
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_matching_player_and_build_can_suggest_a_stop() {
        let a="<2026-01-02T03:04:05.001Z> <RequestLocationInventory> Player[A] requested inventory for Location[City]\n";
        let log = format!("Build(7)\n{a}<Player Selected Quantum Target - Local> FarAway\n");
        assert!(stop(log.as_bytes(), "8", None).is_none());
        assert!(stop(log.as_bytes(), "7", Some("B")).is_none());
        let mixed = format!("{log}{}", a.replace("[A]", "[B]"));
        assert!(stop(mixed.as_bytes(), "7", None).is_none());
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE locations(record,name,parent);
            INSERT INTO locations VALUES ('StarMapObject.City','Port','Moon'),('Moon','Moon','Star'),('Star','System',NULL);
            CREATE TABLE mining_locations(location); INSERT INTO mining_locations VALUES ('Moon');").unwrap();
        let hint = resolve(&db, stop(mixed.as_bytes(), "7", Some("A")).unwrap()).unwrap();
        assert_eq!(hint.name, "Port");
        assert_eq!(hint.system, "System");
        assert_eq!(hint.site.as_deref(), Some("Moon"));
        let moved = format!("{log}<Update Inventory Location> Player [A] is changing location.\n");
        let s = stop(moved.as_bytes(), "7", None).unwrap();
        assert!(s.moved);
        assert!(resolve(&db, s).unwrap().site.is_none());
    }
    #[test]
    #[ignore = "requires a current PTU log with a location event"]
    fn recent_place() {
        let c = Channel::Ptu;
        let build = catalog::build(c).unwrap();
        let place = lookup(c, &build, None).unwrap();
        assert!(!place.system.is_empty());
        assert!(!place.name.is_empty());
        assert!(lookup(c, "0", None).is_none());
    }
}
