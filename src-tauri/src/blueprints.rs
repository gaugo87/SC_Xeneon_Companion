//! Blueprint names, success rewards and fabrication costs from a single build.
//! Group by visible contract and giver, never by generated session identifier.
use crate::catalog::{self, Channel};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use serde_json::Value;

const LIBRARY: &str = "WITH missions AS (
 SELECT blueprint,count(*) AS total FROM (
   SELECT DISTINCT blueprint,title,giver FROM mission_blueprints
   WHERE blueprint IS NOT NULL AND nullif(trim(title),'') IS NOT NULL
 ) GROUP BY blueprint
)
SELECT r.blueprint,r.tier,coalesce(r.name,''),coalesce(r.product,''),r.seconds,
 coalesce(m.total,0),d.blueprint IS NOT NULL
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
}

fn open(channel: Channel, expected: &str) -> Result<Connection, &'static str> {
    let (dir, build) = catalog::active(channel).ok_or("Catalogue unavailable")?;
    if build != expected {
        return Err("Build mismatch");
    }
    Connection::open_with_flags(dir.join("catalog.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "Cannot open catalogue")
}

fn library(db: &Connection) -> rusqlite::Result<Vec<Plan>> {
    db.prepare(LIBRARY)?
        .query_map([], |r| {
            Ok(Plan {
                id: r.get(0)?,
                tier: r.get(1)?,
                name: r.get(2)?,
                product: r.get(3)?,
                seconds: r.get(4)?,
                missions: r.get(5)?,
                standard: r.get(6)?,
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
    })
}

#[tauri::command]
pub async fn blueprints(channel: Channel, expected: String) -> Result<Vec<Plan>, &'static str> {
    library(&open(channel, &expected)?).map_err(|_| "Blueprint index unavailable")
}
#[tauri::command]
pub async fn blueprint_detail(
    channel: Channel,
    expected: String,
    id: String,
    tier: u32,
) -> Result<Detail, &'static str> {
    detail(&open(channel, &expected)?, &id, tier).map_err(|_| "Blueprint unavailable")
}

#[cfg(test)]
mod tests {
    use super::*;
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
            let plans = library(&db).unwrap();
            let p = plans.iter().find(|p| p.id.ends_with("_SonicLite_SCItem") && !p.name.is_empty()).unwrap();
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
