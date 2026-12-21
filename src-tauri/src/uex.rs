//! Public UEX reads only. A single persistent gate covers every panel and restart.
use crate::catalog::{self, Channel};
use reqwest::{blocking::Client, redirect};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    env, fs,
    io::Read,
    path::PathBuf,
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
type Result<T> = std::result::Result<T, &'static str>;
const STORE: &str = "UEX cache unavailable";
const OFFLINE: &str = "offline";
const STEP: i64 = 1050;
const MAX: u64 = 32 * 1024 * 1024;
static CLIENT: OnceLock<Client> = OnceLock::new();
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
fn endpoint(kind: &str, id: u32) -> Result<(String, i64)> {
    let (name, age) = match (kind, id) {
        (
            "commodities" | "terminals" | "vehicles" | "categories" | "items_prices_all"
            | "refineries_yields",
            0,
        ) => (kind.to_string(), 86400),
        ("commodities_prices_all" | "commodities_raw_prices_all", 0) => (kind.to_string(), 1800),
        ("prices", 1..) => (format!("commodities_prices?id_commodity={id}"), 1800),
        ("ore", 1..) => (format!("commodities_raw_prices?id_commodity={id}"), 1800),
        ("routes", 1..) => (format!("commodities_routes?id_terminal_origin={id}"), 1800),
        ("items", 1..) => (format!("items?id_category={id}"), 86400),
        _ => return Err("Invalid UEX resource"),
    };
    Ok((name, age * 1000))
}
fn init(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS cache(k TEXT PRIMARY KEY,stamp INTEGER NOT NULL,body TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS gate(id INTEGER PRIMARY KEY,local INTEGER NOT NULL,remote INTEGER NOT NULL);
 INSERT OR IGNORE INTO gate VALUES(1,0,0);").map_err(|_|STORE)
}
fn database() -> Result<Connection> {
    let path = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or(STORE)?)
        .join("SC Flight Companion")
        .join("uex");
    fs::create_dir_all(&path).map_err(|_| STORE)?;
    let db = Connection::open(path.join("public-v1.sqlite")).map_err(|_| STORE)?;
    init(&db)?;
    Ok(db)
}
// Reserve before doing any IO. A failed transfer still consumes its slot.
fn reserve(db: &mut Connection, at: i64) -> Result<Option<(&'static str, i64)>> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| STORE)?;
    let (local, remote): (i64, i64) = tx
        .query_row("SELECT local,remote FROM gate WHERE id=1", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map_err(|_| STORE)?;
    if remote > at {
        return Ok(Some(("server", remote)));
    }
    if local > at {
        return Ok(Some(("client", local)));
    }
    tx.execute("UPDATE gate SET local=?1 WHERE id=1", [at + STEP])
        .map_err(|_| STORE)?;
    tx.commit().map_err(|_| STORE)?;
    Ok(None)
}
fn retry_at(header: Option<&str>, at: i64) -> i64 {
    let deadline = header.and_then(|s| {
        if let Ok(sec) = s.trim().parse::<i64>() {
            return Some(at.saturating_add(sec.saturating_mul(1000)));
        }
        Some(
            httpdate::parse_http_date(s)
                .ok()?
                .duration_since(UNIX_EPOCH)
                .ok()?
                .as_millis() as i64,
        )
    });
    deadline.unwrap_or(at + 60000).max(at + STEP)
}
fn block(db: &Connection, until: i64) -> Result<()> {
    db.execute("UPDATE gate SET remote=max(remote,?1) WHERE id=1", [until])
        .map_err(|_| STORE)?;
    Ok(())
}
fn limited(code: u16, value: &Value) -> bool {
    code == 429
        || value["http_code"].as_u64() == Some(429)
        || value["http_code"] == "429"
        || matches!(
            value["status"].as_str(),
            Some("requests_limit_reached" | "rate_limit_exceeded" | "too_many_requests")
        )
}
#[derive(Serialize, Debug)]
pub struct Reply {
    data: Option<Value>,
    stamp: i64,
    expires: i64,
    issue: &'static str,
    until: i64,
}
fn fetch(path: &str) -> Result<(u16, Option<String>, Value)> {
    if CLIENT.get().is_none() {
        let c = Client::builder()
            .user_agent(concat!("SC-Xeneon-Companion/", env!("CARGO_PKG_VERSION")))
            .https_only(true)
            .redirect(redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(18))
            .build()
            .map_err(|_| OFFLINE)?;
        let _ = CLIENT.set(c);
    }
    let res = CLIENT
        .get()
        .ok_or(OFFLINE)?
        .get(format!("https://api.uexcorp.uk/2.0/{path}"))
        .send()
        .map_err(|_| OFFLINE)?;
    let code = res.status().as_u16();
    let delay = res
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    if code == 429 {
        return Ok((code, delay, Value::Null));
    }
    let mut buf = Vec::new();
    res.take(MAX + 1)
        .read_to_end(&mut buf)
        .map_err(|_| OFFLINE)?;
    if buf.len() as u64 > MAX {
        return Err(OFFLINE);
    }
    let v = serde_json::from_slice(&buf).map_err(|_| OFFLINE)?;
    Ok((code, delay, v))
}
fn query(
    db: &mut Connection,
    path: &str,
    ttl: i64,
    download: impl FnOnce(&str) -> Result<(u16, Option<String>, Value)>,
) -> Result<Reply> {
    let keep_nonempty = path.starts_with("commodities_routes?") || path == "refineries_yields";
    let saved: Option<(i64, String)> = db
        .query_row("SELECT stamp,body FROM cache WHERE k=?1", [path], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()
        .map_err(|_| STORE)?;
    let mut reply = Reply {
        data: None,
        stamp: 0,
        expires: 0,
        issue: "",
        until: 0,
    };
    if let Some((stamp, body)) = saved {
        // Old releases cached an empty route response for the full price TTL.
        if let Some(data) = serde_json::from_str::<Value>(&body).ok().filter(|v| {
            v.as_array()
                .is_some_and(|rows| !keep_nonempty || !rows.is_empty())
        }) {
            reply.data = Some(data);
            reply.stamp = stamp;
            reply.expires = stamp + ttl;
            if stamp <= now() && now() < reply.expires {
                return Ok(reply);
            }
        }
    }
    if let Some((reason, until)) = reserve(db, now())? {
        reply.issue = reason;
        reply.until = until;
        return Ok(reply);
    }
    let Ok((code, delay, mut response)) = download(path) else {
        reply.issue = OFFLINE;
        return Ok(reply);
    };
    if limited(code, &response) {
        reply.issue = "server";
        reply.until = retry_at(delay.as_deref(), now());
        block(db, reply.until)?;
    } else if code == 200 && response["status"] == "ok" && response["data"].is_array() {
        let data = response["data"].take();
        if keep_nonempty && data.as_array().is_some_and(Vec::is_empty) {
            // Upstream lists can disappear briefly during a refresh.
            // Keep the last useful list and let the visible panel retry only once.
            reply.issue = "empty";
            reply.until = now() + 3000;
            return Ok(reply);
        }
        let stamp = now();
        db.execute(
            "INSERT OR REPLACE INTO cache VALUES(?1,?2,?3)",
            params![path, stamp, data.to_string()],
        )
        .map_err(|_| STORE)?;
        reply = Reply {
            data: Some(data),
            stamp,
            expires: stamp + ttl,
            issue: "",
            until: 0,
        };
    } else {
        reply.issue = OFFLINE
    }
    Ok(reply)
}
static FLIGHT: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[tauri::command]
pub async fn uex(kind: String, id: u32) -> Result<Reply> {
    let (path, ttl) = endpoint(&kind, id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = FLIGHT.lock().map_err(|_| STORE)?;
        query(&mut database()?, &path, ttl, fetch)
    })
    .await
    .map_err(|_| OFFLINE)?
}
fn page_link(section: &str, slug: &str) -> Result<String> {
    if slug.is_empty()
        || slug.len() > 190
        || !slug
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err("Invalid UEX link");
    }
    let path = match section {
        "prices" => format!("commodities/info/name/{slug}/"),
        "routes" => format!("trade/route?code={slug}"),
        "equipment" => format!("items/info?name={slug}"),
        _ => return Err("Invalid UEX link"),
    };
    Ok(format!("https://uexcorp.space/{path}"))
}
#[tauri::command]
pub fn uex_browser(window: tauri::WebviewWindow, section: String, slug: String) -> Result<()> {
    if window.label() != "main" {
        return Err("Invalid UEX link");
    }
    let url = page_link(&section, &slug)?;
    // Hand only the validated UEX HTTPS URL to the user's registered browser.
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let address: Vec<u16> = url.encode_utf16().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            windows_sys::w!("open"),
            address.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err("Cannot open browser");
    }
    Ok(())
}

// Public item UUIDs allow a local join. Do not send ship state or identifiers to UEX.
const NO_CATALOG: &str = "Catalogue unavailable";
fn live_db() -> Result<Connection> {
    let (root, _) = catalog::active(Channel::Live).ok_or(NO_CATALOG)?;
    Connection::open_with_flags(
        root.join("catalog.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|_| NO_CATALOG)
}
fn local_catalogue() -> Result<Value> {
    let db = live_db()?;
    let mut ships = Vec::new();
    let mut items = Vec::new();
    let mut rows=db.prepare("SELECT class_name,lower(guid),name FROM ships WHERE name<>'' AND name NOT LIKE '<%' ORDER BY length(class_name)").map_err(|_|NO_CATALOG)?;
    for row in rows
        .query_map([], |r| {
            Ok(json!([
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?
            ]))
        })
        .map_err(|_| NO_CATALOG)?
        .flatten()
    {
        ships.push(row)
    }
    let mut rows=db.prepare("SELECT lower(guid),item_type,subtype,size,grade,name FROM items WHERE size>0 AND item_type IN ('Cooler','Shield','PowerPlant','QuantumDrive','WeaponMining','WeaponGun','SalvageHead','MiningModifier','TractorBeam','MissileLauncher','Missile','Radar','JumpDrive','Turret','Bomb','SalvageModifier')").map_err(|_|NO_CATALOG)?;
    for row in rows
        .query_map([], |r| {
            Ok(json!([
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, Option<String>>(5)?
            ]))
        })
        .map_err(|_| NO_CATALOG)?
        .flatten()
    {
        items.push(row)
    }
    Ok(json!({"ships":ships,"items":items}))
}
fn fittings(class_name: &str) -> Result<Value> {
    let db = live_db()?;
    let record: String = db
        .query_row(
            "SELECT record FROM ships WHERE class_name=?1 COLLATE NOCASE LIMIT 1",
            [class_name],
            |r| r.get(0),
        )
        .map_err(|_| NO_CATALOG)?;
    let mut list = Vec::new();
    let mut ports = db
        .prepare("SELECT definition FROM ports WHERE parent=?1")
        .map_err(|_| NO_CATALOG)?;
    for row in ports
        .query_map([&record], |r| r.get::<_, String>(0))
        .map_err(|_| NO_CATALOG)?
        .flatten()
    {
        let Ok(d) = serde_json::from_str::<Value>(&row) else {
            continue;
        };
        let flags = d["Flags"].as_str().unwrap_or("");
        if !flags.split_whitespace().any(|s| s == "$editable") || flags.contains("uneditable") {
            continue;
        }
        let restricted = !d["RequiredPortTags"].as_str().unwrap_or("").is_empty()
            || d["itemPortRules"].as_array().is_some_and(|v| !v.is_empty());
        for ty in d["Types"].as_array().into_iter().flatten() {
            list.push(json!({"kind":ty["Type"],"min":d["MinSize"],"max":d["MaxSize"],"sub":ty["SubTypes"],"restricted":restricted}))
        }
    }
    // Where the port is inherited, the stock size is only a hint, never a compatibility guarantee.
    let mut stock=db.prepare("SELECT DISTINCT i.item_type,i.size,lower(i.guid) FROM loadouts l JOIN items i ON l.item=i.record WHERE l.parent=?1 AND i.size>0").map_err(|_|NO_CATALOG)?;
    for (kind, size, uuid) in stock
        .query_map([&record], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|_| NO_CATALOG)?
        .flatten()
    {
        list.push(json!({"kind":kind,"min":size,"max":size,"stock":uuid,"restricted":true}))
    }
    Ok(Value::Array(list))
}
#[tauri::command]
pub async fn uex_catalog(ship: Option<String>) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || match ship {
        Some(s) => fittings(&s),
        None => local_catalogue(),
    })
    .await
    .map_err(|_| NO_CATALOG)?
}
#[cfg(test)]
mod tests {
    use super::*;
    fn memory() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        init(&db).unwrap();
        db
    }
    #[test]
    fn one_local_gate_for_every_endpoint() {
        let mut db = memory();
        let mut sent = 0;
        for at in (0..60000).step_by(5) {
            if reserve(&mut db, at).unwrap().is_none() {
                sent += 1
            }
        }
        assert!(sent <= 60 && sent >= 55);
        assert_eq!(reserve(&mut db, 60000).unwrap().unwrap().0, "client");
    }
    #[test]
    fn deny_injection() {
        for s in ["https://example.net", "../", "-- x", "", "foo?x", "a/b"] {
            assert!(page_link("prices", s).is_err())
        }
        assert!(page_link("prices", "torite-ore").is_ok());
        assert_eq!(
            page_link("routes", "03468759").unwrap(),
            "https://uexcorp.space/trade/route?code=03468759"
        );
        assert_eq!(
            page_link("equipment", "palisade").unwrap(),
            "https://uexcorp.space/items/info?name=palisade"
        );
        assert!(page_link("other", "abc").is_err());
        assert!(endpoint("anything", 1).is_err());
        assert!(endpoint("routes", 0).is_err());
        assert_eq!(endpoint("refineries_yields", 0).unwrap().1, 86_400_000);
        assert!(endpoint("refineries_yields", 1).is_err());
    }
    #[test]
    fn rate_limits_preserve_cache() {
        let mut db = memory();
        let path = "items_prices_all";
        let result = query(&mut db, path, 10000, |_| {
            Ok((200, None, json!({"status":"ok","data":[{"x":4}]})))
        })
        .unwrap();
        assert!(result.data.is_some());
        assert_eq!(
            query(&mut db, path, 10000, |_| panic!()).unwrap().data,
            result.data
        );
        assert_eq!(
            query(&mut db, "routes", 10000, |_| panic!()).unwrap().issue,
            "client"
        );
        db.execute("UPDATE gate SET local=0", []).unwrap();
        let reply = query(&mut db, path, 0, |_| {
            Ok((429, Some("78".into()), Value::Null))
        })
        .unwrap();
        assert_eq!(reply.issue, "server");
        assert!(reply.until > now() + 75000);
        assert_eq!(reply.data, result.data);
        assert_eq!(
            query(&mut db, "vehicles", 1, |_| panic!()).unwrap().issue,
            "server"
        );
        assert!(limited(200, &json!({"status":"requests_limit_reached"})));
        assert_eq!(retry_at(None, 1), 60001);
        assert_eq!(retry_at(Some("Thu, 01 Jan 1970 00:01:00 GMT"), 0), 60000);
    }
    #[test]
    fn transient_empty_routes_do_not_poison_cache() {
        let mut db = memory();
        let (path, ttl) = endpoint("routes", 1).unwrap();
        db.execute("INSERT INTO cache VALUES(?1,?2,'[]')", params![path, now()])
            .unwrap();
        let full = query(&mut db, &path, ttl, |_| {
            Ok((200, None, json!({"status":"ok","data":[{"code":"abc"}]})))
        })
        .unwrap();
        assert_eq!(full.data.as_ref().unwrap()[0]["code"], "abc");
        db.execute_batch("UPDATE gate SET local=0;UPDATE cache SET stamp=1;")
            .unwrap();
        let empty = query(&mut db, &path, ttl, |_| {
            Ok((200, None, json!({"status":"ok","data":[]})))
        })
        .unwrap();
        assert_eq!(empty.issue, "empty");
        assert_eq!(empty.data, full.data);
        assert!(empty.until > now());
        let next = query(&mut db, &path, ttl, |_| panic!()).unwrap();
        assert_eq!(next.issue, "client");
        assert_eq!(next.data, full.data);
    }
    #[test]
    fn outage_keeps_last_good_read() {
        let mut db = memory();
        db.execute("INSERT INTO cache VALUES('x',1,'[123]')", [])
            .unwrap();
        let r = query(&mut db, "x", 1, |_| Err(OFFLINE)).unwrap();
        assert_eq!(r.data, Some(json!([123])));
        assert_eq!(r.issue, OFFLINE)
    }
    #[test]
    #[ignore = "reads LIVE catalogue only"]
    fn local_uex_live() {
        let data = local_catalogue().unwrap();
        assert!(data["items"].as_array().unwrap().len() > 100);
        assert!(fittings("MISC_Prospector")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["kind"] == "Shield" && p["min"] == 1));
    }
}
