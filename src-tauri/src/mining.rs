//! The UI joins the two small lists by provider. Sending the full many-to-many
//! join would duplicate each signature for hundreds of map locations.
use crate::catalog::{self, Channel};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

// Sum separate quality slots once per rock, before expanding the cluster sizes.
// The strongest constituent is primary. Secondary ores in the LIVE catalogue
// have an upper bound of either 5% (low) or 10% (substantial).
const ORES: &str = "WITH parts AS (
 SELECT DISTINCT provider,mode,rock,cluster,rs,composition,part,name,max_percent
 FROM mining WHERE probability>0 AND max_percent>0 AND rs>0
), amounts AS (
 SELECT provider,mode,rock,cluster,rs,composition,name,sum(max_percent) AS upper_pct
 FROM parts GROUP BY provider,mode,rock,cluster,rs,composition,name
), ranked AS (
 SELECT *, CASE WHEN upper_pct=max(upper_pct) OVER
   (PARTITION BY provider,mode,rock,cluster,rs,composition) THEN 2
   WHEN upper_pct>5 THEN 1 ELSE 0 END AS tier
 FROM amounts
)
SELECT s.provider,s.mode,s.name,s.base_rs,s.rocks,s.signature,
 CASE max(r.tier) WHEN 2 THEN 'primary' WHEN 1 THEN 'substantial' ELSE 'low' END
 FROM signatures s JOIN ranked r ON r.provider=s.provider AND r.mode=s.mode
 AND r.rock=s.rock AND r.cluster IS s.cluster AND r.rs=s.base_rs AND r.name=s.name
 WHERE trim(s.name)<>'' AND s.signature>0 AND s.rocks>0
 GROUP BY s.provider,s.mode,s.name,s.base_rs,s.rocks,s.signature
 ORDER BY s.name,s.mode,s.base_rs,s.rocks,s.provider";
const SITES: &str = "WITH RECURSIVE tree(record,parent,system,depth) AS (
 SELECT record,parent,name,0 FROM locations WHERE parent IS NULL OR parent=''
 UNION ALL
 SELECT l.record,l.parent,t.system,t.depth+1 FROM locations l JOIN tree t ON t.record=l.parent
 WHERE t.depth<12
)
SELECT DISTINCT m.provider, l.record, trim(l.name), coalesce(t.system,''), m.relation
FROM mining_locations m JOIN locations l ON l.record=m.location
LEFT JOIN tree t ON t.record=l.record
WHERE trim(l.name)<>'' AND trim(l.name) NOT LIKE '@%' AND trim(l.name) NOT LIKE '<%'
ORDER BY 3,4,2,1";
#[derive(Serialize)]
pub struct Deposit {
    provider: String,
    mode: String,
    name: String,
    base: f64,
    rocks: u32,
    rs: f64,
    tier: String,
}
#[derive(Serialize)]
pub struct Site {
    provider: String,
    record: String,
    name: String,
    system: String,
    relation: String,
}
#[derive(Serialize)]
pub struct MiningIndex {
    build: String,
    deposits: Vec<Deposit>,
    sites: Vec<Site>,
    miners: Vec<String>,
}

fn index(db: &Connection, build: String) -> rusqlite::Result<MiningIndex> {
    let deposits = db
        .prepare(ORES)?
        .query_map([], |r| {
            Ok(Deposit {
                provider: r.get(0)?,
                mode: r.get(1)?,
                name: r.get(2)?,
                base: r.get(3)?,
                rocks: r.get(4)?,
                rs: r.get(5)?,
                tier: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let sites = db
        .prepare(SITES)?
        .query_map([], |r| {
            Ok(Site {
                provider: r.get(0)?,
                record: r.get(1)?,
                name: r.get(2)?,
                system: r.get(3)?,
                relation: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(MiningIndex {
        build,
        deposits,
        sites,
        miners: Vec::new(),
    })
}

// Require a mining tool in the default loadout and a ship hull. The live
// vehicle type is checked separately, including before each OCR capture.
static MINERS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, Vec<String>>>,
> = std::sync::LazyLock::new(Default::default);
pub(crate) fn equipped(ch: Channel, build: &str, class: &str) -> bool {
    MINERS.lock().is_ok_and(|cache| {
        cache
            .get(&format!("{}/{build}", ch.name()))
            .is_some_and(|ships| ships.iter().any(|s| s.eq_ignore_ascii_case(class)))
    })
}

#[tauri::command]
pub async fn mining(channel: Channel, expected: String) -> Result<MiningIndex, &'static str> {
    let (dir, build) = catalog::active(channel).ok_or("Catalogue unavailable")?;
    if build != expected {
        return Err("Build mismatch");
    }
    let db =
        Connection::open_with_flags(dir.join("catalog.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "Cannot open catalogue")?;
    let mut result = index(&db, build).map_err(|_| "Mining index unavailable")?;
    result.miners = db.prepare("SELECT DISTINCT s.class_name FROM ships s
        JOIN loadouts l ON l.parent=s.record JOIN items i ON l.item=i.record
        WHERE lower(s.hull) LIKE '%/spaceships/%' AND i.item_type IN ('WeaponMining','MiningController')")
        .and_then(|mut stmt| stmt.query_map([], |r|r.get(0))?.collect())
        .unwrap_or_default();
    if let Ok(mut cache) = MINERS.lock() {
        cache.insert(
            format!("{}/{}", channel.name(), result.build),
            result.miners.clone(),
        );
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signatures_keep_their_provider_and_group_size() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE locations(record,name,parent);
        INSERT INTO locations VALUES ('a','System',NULL),('b','Moon','a'),('c','@hidden','b');
        CREATE TABLE mining_locations(provider,location,relation);
        INSERT INTO mining_locations VALUES ('p','b','nearby'),('q','c','surface');
        CREATE TABLE mining(provider,mode,rock,cluster,rs,composition,part,name,max_percent,probability);
        INSERT INTO mining VALUES
        ('p','ship','a','c',3900,'a',1,'Ore',60,1),
        ('p','ship','a','c',3900,'a',2,'Gold',5,1),
        ('p','ship','a','c',3900,'a',2,'Gold',5,1),
        ('p','ship','a','c',3900,'a',3,'Tin',5,1),
        ('p','ship','a','c',3900,'a',4,'Tin',5,1),
        ('p','ship','a','c',3900,'a',5,'Unavailable',100,0),
        ('q','ship','b',NULL,3900,'b',1,'Gold',80,1);
        CREATE TABLE sizes(provider,rocks);
        INSERT INTO sizes VALUES ('p',1),('p',3),('q',2);
        CREATE VIEW signatures AS SELECT provider,mode,name,rs AS base_rs,rocks,rs*rocks AS signature,
        rock,cluster FROM mining JOIN sizes USING(provider) WHERE probability>0;").unwrap();
        let data = index(&db, "42".into()).unwrap();
        assert_eq!(data.sites.len(), 1);
        assert_eq!(data.sites[0].system, "System");
        let matches: Vec<_> = data
            .deposits
            .iter()
            .filter(|d| d.provider == data.sites[0].provider && d.tier == "primary")
            .map(|d| d.rocks)
            .collect();
        assert_eq!(matches, [1, 3]);
        assert_eq!(data.deposits.len(), 7);
        for d in data.deposits {
            let expected = match (d.provider.as_str(), d.name.as_str()) {
                ("p", "Gold") => "low",
                ("p", "Tin") => "substantial",
                _ => "primary",
            };
            assert_eq!(d.tier, expected);
        }
    }
    #[tokio::test]
    #[ignore = "uses the two local extracted catalogues"]
    async fn local_catalogues_mining() {
        for c in [Channel::Ptu, Channel::Live] {
            let expected = catalog::build(c).unwrap();
            let data = mining(c, expected.clone()).await.unwrap();
            assert_eq!(data.build, expected);
            assert!(!data.sites.is_empty());
            assert!(!data.deposits.is_empty());
            assert!(equipped(c, &expected, "MISC_Prospector"));
            assert!(equipped(c, &expected, "ARGO_MOLE"));
            assert!(equipped(c, &expected, "DRAK_Golem"));
            assert!(!equipped(c, &expected, "DRAK_Golem_OX"));
            assert!(data
                .deposits
                .iter()
                .all(|d| (d.rs - d.base * f64::from(d.rocks)).abs() < 0.001));
            assert!(mining(c, "0".into()).await.is_err());
        }
    }
}
