//! The UI joins the two small lists by provider. Sending the full many-to-many
//! join would duplicate each signature for hundreds of map locations.
use crate::catalog::{self, Channel};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

const ORES: &str = "SELECT DISTINCT provider,mode,name,base_rs,rocks,signature
 FROM signatures WHERE name IS NOT NULL AND trim(name)<>'' AND signature>0 AND rocks>0
 ORDER BY name,mode,base_rs,rocks,provider";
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
    index(&db, build).map_err(|_| "Mining index unavailable")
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
        CREATE TABLE signatures(provider,mode,name,base_rs,rocks,signature);
        INSERT INTO signatures VALUES ('p','ship','Ore',3900,1,3900),('p','ship','Ore',3900,3,11700),
        ('q','ship','Ore',3900,2,7800),('q','ship','Ore',3900,2,7800);").unwrap();
        let data = index(&db, "42".into()).unwrap();
        assert_eq!(data.sites.len(), 1);
        assert_eq!(data.sites[0].system, "System");
        let matches: Vec<_> = data
            .deposits
            .iter()
            .filter(|d| d.provider == data.sites[0].provider)
            .map(|d| d.rocks)
            .collect();
        assert_eq!(matches, [1, 3]);
        assert_eq!(data.deposits.len(), 3);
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
            assert!(data
                .deposits
                .iter()
                .all(|d| (d.rs - d.base * f64::from(d.rocks)).abs() < 0.001));
            assert!(mining(c, "0".into()).await.is_err());
        }
    }
}
