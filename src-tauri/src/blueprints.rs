//! Current blueprint catalogue and optional comparison with the last distinct build.
//! Group by visible contract and giver, never by generated session identifier.
use crate::catalog::{self, Channel};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;

const LIBRARY: &str = "WITH missions AS (
 SELECT blueprint,count(*) AS total FROM (
   SELECT DISTINCT blueprint,title,giver FROM mission_blueprints
   WHERE blueprint IS NOT NULL AND nullif(trim(title),'') IS NOT NULL
 ) GROUP BY blueprint
)
SELECT r.blueprint,r.tier,coalesce(r.name,''),coalesce(r.product,''),r.seconds,
 coalesce(m.total,0),d.blueprint IS NOT NULL,r.guid
FROM recipes r LEFT JOIN missions m ON m.blueprint=r.blueprint
 LEFT JOIN default_blueprints d ON d.blueprint=r.blueprint
ORDER BY r.name COLLATE NOCASE,r.blueprint,r.tier";
const SOURCES: &str = "WITH levels AS (
 SELECT standing,min(name) AS name,min(position) AS position
 FROM ranks GROUP BY standing HAVING count(DISTINCT name)=1
)
SELECT m.title,coalesce(m.giver,''),count(DISTINCT m.id),
 CASE WHEN count(DISTINCT coalesce(m.min_rank,''))>1 THEN 'Varies' ELSE min(r.name) END,
 CASE WHEN count(DISTINCT m.pool_size)=1 THEN min(m.pool_size) END,
 min(m.once_only='True')
FROM mission_blueprints m LEFT JOIN levels r ON m.min_rank=r.standing
WHERE m.blueprint=?1 AND nullif(trim(m.title),'') IS NOT NULL
GROUP BY m.title,m.giver
ORDER BY min(r.position) IS NULL,min(r.position),m.title COLLATE NOCASE,m.giver";
const MATERIALS: &str =
    "SELECT source_field,coalesce(name,''),quantity,coalesce(unit,''),min_quality
FROM ingredients WHERE blueprint=?1 AND tier=?2 ORDER BY rowid";

#[derive(Serialize)]
pub struct Plan {
    id: String,
    tier: u32,
    name: String,
    product: String,
    seconds: Option<f64>,
    missions: u32,
    standard: bool,
    added: Option<bool>,
}
#[derive(Serialize)]
pub struct Source {
    title: String,
    giver: String,
    variants: u32,
    rank: Option<String>,
    pool: Option<u32>,
    once: bool,
}
#[derive(Serialize)]
pub struct Material {
    #[serde(skip)]
    field: String,
    name: String,
    quantity: Option<f64>,
    unit: String,
    quality: Option<f64>,
    optional: bool,
    choice: Option<u32>,
}
#[derive(Serialize)]
pub struct Choice {
    take: u32,
    options: u32,
}
#[derive(Serialize)]
pub struct Detail {
    sources: Vec<Source>,
    materials: Vec<Material>,
    choices: Vec<Choice>,
    incomplete: bool,
    crafting: Option<Value>,
}

fn open(channel: Channel, expected: &str) -> Result<Connection, &'static str> {
    let (dir, build) = catalog::active(channel).ok_or("Catalogue unavailable")?;
    if build != expected {
        return Err("Build mismatch");
    }
    Connection::open_with_flags(dir.join("catalog.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "Cannot open catalogue")
}

fn blueprint_ids(db: &Connection) -> Option<HashSet<String>> {
    let mut stmt = db.prepare("SELECT DISTINCT guid FROM recipes").ok()?;
    let ids = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .ok()?
        .collect::<rusqlite::Result<HashSet<_>>>()
        .ok()?;
    (!ids.is_empty() && ids.iter().all(|id| !id.is_empty())).then_some(ids)
}

fn library(db: &Connection, prior: Option<&HashSet<String>>) -> rusqlite::Result<Vec<Plan>> {
    db.prepare(LIBRARY)?
        .query_map([], |r| {
            let guid: Option<String> = r.get(7)?;
            Ok(Plan {
                id: r.get(0)?,
                tier: r.get(1)?,
                name: r.get(2)?,
                product: r.get(3)?,
                seconds: r.get(4)?,
                missions: r.get(5)?,
                standard: r.get(6)?,
                added: guid
                    .filter(|id| !id.is_empty())
                    .and_then(|id| prior.map(|ids| !ids.contains(&id))),
            })
        })?
        .collect()
}

// The extractor retains the tree as well as a row for each ingredient.
// Do not turn a "choose two out of three" branch into three requirements.
fn choices(node: &Value, path: &str, groups: &mut Vec<(String, Choice)>) -> bool {
    if node["_"] != "CraftingCost_Select" {
        return matches!(
            node["_"].as_str(),
            Some("CraftingCost_Item" | "CraftingCost_Resource")
        );
    }
    let Some(children) = node["options"].as_array() else {
        return false;
    };
    let Some(take) = node["count"].as_u64() else {
        return false;
    };
    if take == 0 || take > children.len() as u64 {
        return false;
    }
    if take < children.len() as u64 {
        groups.push((
            format!("{path}.options["),
            Choice {
                take: take as u32,
                options: children.len() as u32,
            },
        ));
    }
    children
        .iter()
        .enumerate()
        .all(|(i, c)| choices(c, &format!("{path}.options[{i}]"), groups))
}

fn detail(db: &Connection, id: &str, tier: u32) -> rusqlite::Result<Detail> {
    let (path,raw):(String,String)=db.query_row(
        "SELECT source_field,coalesce(mandatory_cost,'') FROM recipes WHERE blueprint=?1 AND tier=?2",
        (id,tier),|r|Ok((r.get(0)?,r.get(1)?)))?;
    let mut groups = Vec::new();
    let mut incomplete = !serde_json::from_str::<Value>(&raw)
        .is_ok_and(|tree| choices(&tree, &format!("{path}.mandatoryCost"), &mut groups));
    let materials = db
        .prepare(MATERIALS)?
        .query_map((id, tier), |r| {
            let field: String = r.get(0)?;
            let choice = groups
                .iter()
                .position(|(prefix, _)| field.starts_with(prefix))
                .map(|i| i as u32);
            Ok(Material {
                field: field.clone(),
                name: r.get(1)?,
                quantity: r.get(2)?,
                unit: r.get(3)?,
                quality: r.get(4)?,
                optional: field.contains(".optionalCosts"),
                choice,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    // Multiple leaves under one alternative need a richer presentation.
    // Mark such costs as incomplete instead of inventing a flat choice.
    for (i, (_, group)) in groups.iter().enumerate() {
        if materials
            .iter()
            .filter(|m| m.choice == Some(i as u32))
            .count()
            != group.options as usize
        {
            incomplete = true;
        }
    }
    let sources = db
        .prepare(SOURCES)?
        .query_map([id], |r| {
            Ok(Source {
                title: r.get(0)?,
                giver: r.get(1)?,
                variants: r.get(2)?,
                rank: r.get(3)?,
                pool: r.get(4)?,
                once: r.get::<_, Option<bool>>(5)?.unwrap_or(false),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Detail {
        sources,
        materials,
        choices: groups.into_iter().map(|(_, x)| x).collect(),
        incomplete,
        crafting: None,
    })
}

// Keep older catalogues usable. Read only the selected tier, from the exact
// generation we opened, and bind effects by source path, never by display name.
fn crafting(
    db: &Connection,
    channel: Channel,
    build: &str,
    id: &str,
    tier: u32,
    materials: &[Material],
) -> Option<Value> {
    let path = std::path::Path::new(db.path()?).with_file_name("crafting.sqlite");
    let index = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let version: u32 = index
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .ok()?;
    if version != 1 {
        return None;
    }
    let raw: String = index
        .query_row(
            "SELECT data FROM crafting WHERE blueprint=?1 AND tier=?2 AND channel=?3 AND build=?4
         AND length(data)<=65536",
            (id, tier, channel.name(), build),
            |r| r.get(0),
        )
        .ok()?;
    let mut sim: Value = serde_json::from_str(&raw).ok()?;
    let by_field = sim.get_mut("slots")?.as_object_mut()?;
    let slots: Vec<_> = materials
        .iter()
        .map(|m| {
            by_field
                .remove(&m.field)
                .unwrap_or_else(|| Value::Array(Vec::new()))
        })
        .collect();
    if !by_field.is_empty() || !slots.iter().all(Value::is_array) {
        return None;
    }
    sim["slots"] = Value::Array(slots);
    Some(sim)
}

fn identity(db: &Connection, channel: Channel, build: &str) -> Option<Value> {
    let raw: String = db
        .query_row("SELECT value FROM metadata WHERE key='identity'", [], |r| {
            r.get(0)
        })
        .ok()?;
    let id: Value = serde_json::from_str(&raw).ok()?;
    (id["channel"] == channel.name() && id["build"] == build).then_some(id)
}

// The manifest's Version is a four-part binary version. The player-facing
// patch number is in the branch name, including on branches ending in -ptu.
fn patch_number(branch: &str) -> Option<&str> {
    branch.split('-').find(|part| {
        part.split('.').count() == 3
            && part
                .split('.')
                .all(|n| (1..=3).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit()))
    })
}

// Each successful catalogue is published under <channel>/<build>/<generation>.
// Ignore rebuilds of the same version, newer versions and unpublished staging folders.
fn previous_ids(
    root: &std::path::Path,
    channel: Channel,
    expected: &str,
) -> Option<HashSet<String>> {
    let current = expected.parse::<u64>().ok()?;
    let prior = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            if !entry.file_type().ok()?.is_dir() {
                return None;
            }
            let name = entry.file_name().into_string().ok()?;
            let n = name.parse::<u64>().ok()?;
            (n < current && name == n.to_string()).then_some(n)
        })
        .max()?
        .to_string();
    let path = std::fs::read_dir(root.join(&prior))
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let uid = entry.file_name().into_string().ok()?;
            if uid.len() != 32
                || !uid.bytes().all(|c| c.is_ascii_hexdigit())
                || !entry.file_type().ok()?.is_dir()
            {
                return None;
            }
            let path = entry.path().join("catalog.sqlite");
            let meta = path.symlink_metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            Some((meta.modified().ok()?, path))
        })
        .max()?
        .1;
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    identity(&db, channel, &prior)?;
    blueprint_ids(&db)
}

#[derive(Serialize)]
pub struct BlueprintIndex {
    plans: Vec<Plan>,
    patch: Option<String>,
}

#[tauri::command]
pub async fn blueprints(
    channel: Channel,
    expected: String,
) -> Result<BlueprintIndex, &'static str> {
    let db = open(channel, &expected)?;
    let current = identity(&db, channel, &expected);
    let patch = current
        .as_ref()
        .and_then(|id| patch_number(id["branch"].as_str()?))
        .map(str::to_owned);
    let prior = current.and_then(|_| previous_ids(&channel.root()?, channel, &expected));
    let plans = library(&db, prior.as_ref()).map_err(|_| "Blueprint index unavailable")?;
    Ok(BlueprintIndex { plans, patch })
}
#[tauri::command]
pub async fn blueprint_detail(
    channel: Channel,
    expected: String,
    id: String,
    tier: u32,
) -> Result<Detail, &'static str> {
    let db = open(channel, &expected)?;
    let mut result = detail(&db, &id, tier).map_err(|_| "Blueprint unavailable")?;
    if !result.incomplete {
        result.crafting = crafting(&db, channel, &expected, &id, tier, &result.materials);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crafting_matches_generation_and_ingredient_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Connection::open(tmp.path().join("catalog.sqlite")).unwrap();
        let material = |path: &str| Material {
            field: path.into(),
            name: "Same".into(),
            quantity: None,
            unit: String::new(),
            quality: None,
            optional: false,
            choice: None,
        };
        let items = [material("b"), material("a")];
        let lookup = |ch, version: &str, tier| crafting(&db, ch, version, "bp", tier, &items);
        assert!(lookup(Channel::Live, "42", 0).is_none());
        let index = Connection::open(tmp.path().join("crafting.sqlite")).unwrap();
        index.execute_batch("PRAGMA user_version=1;
            CREATE TABLE crafting(blueprint, tier, channel, build, data);
            INSERT INTO crafting VALUES('bp', 0, 'LIVE', '42', '{\"slots\":{\"a\":[1],\"b\":[2]}}');").unwrap();
        assert_eq!(
            lookup(Channel::Live, "42", 0).unwrap()["slots"],
            serde_json::json!([[2], [1]])
        );
        assert!(lookup(Channel::Ptu, "42", 0).is_none());
        assert!(lookup(Channel::Live, "43", 0).is_none());
        assert!(lookup(Channel::Live, "42", 1).is_none());
        assert!(crafting(&db, Channel::Live, "42", "bp", 0, &items[1..]).is_none());
    }

    #[test]
    fn patch_number_uses_the_branch_not_the_binary_version() {
        assert_eq!(patch_number("sc-alpha-5.0.0"), Some("5.0.0"));
        assert_eq!(patch_number("sc-alpha-4.8.1-ptu"), Some("4.8.1"));
        assert_eq!(patch_number("sc-alpha-4.10.2-hotfix"), Some("4.10.2"));
        assert_eq!(patch_number("5.0.205.33738"), None);
        assert_eq!(patch_number("unknown"), None);
    }

    #[test]
    fn previous_catalogue_is_older_and_on_the_same_channel() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for build in ["9", "10", "11", "12"] {
            let dir = root.join(build).join("a".repeat(32));
            std::fs::create_dir_all(&dir).unwrap();
            let db = Connection::open(dir.join("catalog.sqlite")).unwrap();
            db.execute_batch("CREATE TABLE recipes(guid);CREATE TABLE metadata(key,value);")
                .unwrap();
            db.execute("INSERT INTO recipes VALUES(?1)", [build])
                .unwrap();
            let id = serde_json::json!({"build":build,"channel":"LIVE"});
            db.execute(
                "INSERT INTO metadata VALUES('identity',?1)",
                [id.to_string()],
            )
            .unwrap();
        }
        assert!(previous_ids(root, Channel::Live, "9").is_none());
        assert!(previous_ids(root, Channel::Ptu, "11").is_none());
        assert_eq!(
            previous_ids(root, Channel::Live, "11").unwrap(),
            HashSet::from(["10".into()])
        );
    }
    #[test]
    fn additions_compare_ids_not_names_tiers_or_ownership() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE recipes(blueprint, tier, name, product, seconds, guid);
            CREATE TABLE mission_blueprints(blueprint, title, giver);
            CREATE TABLE default_blueprints(blueprint);
            INSERT INTO default_blueprints VALUES ('b');
            INSERT INTO recipes VALUES ('a',1,'One','A',12,'original');",
        )
        .unwrap();
        let prior = blueprint_ids(&db).unwrap();
        db.execute_batch(
            "UPDATE recipes SET name='Un',tier=2;
            INSERT INTO recipes VALUES ('b',1,'One','B',5,'new');",
        )
        .unwrap();
        let plans = library(&db, Some(&prior)).unwrap();
        assert_eq!(
            plans.iter().find(|p| p.id == "a").unwrap().added,
            Some(false)
        );
        assert_eq!(
            plans.iter().find(|p| p.id == "b").unwrap().added,
            Some(true)
        );
        assert!(library(&db, None)
            .unwrap()
            .iter()
            .all(|p| p.added.is_none()));
        db.execute_batch("DELETE FROM recipes").unwrap();
        assert!(blueprint_ids(&db).is_none());
    }
    #[test]
    fn library_keeps_distinct_products_with_identical_names() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE recipes(blueprint, tier, name, product, seconds, guid);
            CREATE TABLE mission_blueprints(blueprint, title, giver);
            CREATE TABLE default_blueprints(blueprint);
            INSERT INTO default_blueprints VALUES ('b');
            INSERT INTO recipes VALUES ('a',1,'One','A',12,'aa'),('b',1,'One','B',5,'bb');",
        )
        .unwrap();
        let plans = library(&db, None).unwrap();
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].product, "A");
        assert!(!plans[0].standard);
        assert_eq!(plans[1].product, "B");
        assert!(plans[1].standard);
    }
    #[test]
    fn recipe_choices_preserve_branch_and_count() {
        let leaf = serde_json::json!({"_":"CraftingCost_Item"});
        let mut tree =
            serde_json::json!({"_":"CraftingCost_Select","count":2,"options":[leaf,leaf,leaf]});
        let mut groups = vec![];
        assert!(choices(&tree, "root", &mut groups));
        assert_eq!(groups[0].0, "root.options[");
        assert_eq!((groups[0].1.take, groups[0].1.options), (2, 3));
        tree["count"] = 4.into();
        assert!(!choices(&tree, "root", &mut vec![]));
    }
    #[tokio::test]
    #[ignore = "uses the two local extracted catalogues"]
    async fn local_catalogues_blueprints() {
        for c in [Channel::Ptu, Channel::Live] {
            let build = catalog::build(c).unwrap();
            assert!(open(c, "0").is_err());
            let db = open(c, &build).unwrap();
            let plans = blueprints(c, build).await.unwrap().plans;
            let p = plans
                .iter()
                .find(|p| p.id.ends_with("_SonicLite_SCItem") && !p.name.is_empty())
                .unwrap();
            let d = detail(&db, &p.id, p.tier).unwrap();
            assert!(!d.incomplete);
            assert_eq!(d.sources.len() as u32, p.missions);
            assert!(p.missions > 0 && !d.materials.is_empty());
            assert!(d.sources.iter().all(|m| m.variants > 0));
            let plain = plans.iter().find(|p| p.missions == 0).unwrap();
            assert!(detail(&db, &plain.id, plain.tier)
                .unwrap()
                .sources
                .is_empty());
            assert!(detail(&db, "unknown", 0).is_err());
        }
    }
}
