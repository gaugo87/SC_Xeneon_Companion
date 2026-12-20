//! Tracked contracts arrive as revisions, with details omitted on most frames.
use crate::catalog::{self, Channel};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use sc_telemetry_proto::v1::ActorContract;
use serde::Serialize;

#[derive(Clone, Serialize, Default)]
pub struct Tracked {
    id: String,
    title: String,
    giver: String,
    current: String,
    completed: u32,
    total: u32,
    ends: Option<i64>,
    history: Vec<String>,
}

#[derive(Default)]
pub struct Tracker {
    revision: Option<u32>,
    current: Option<Tracked>,
    pending: bool,
}
impl Tracker {
    pub fn snapshot(&self) -> Option<Tracked> {
        if self.pending {
            None
        } else {
            self.current.clone()
        }
    }
    pub fn receive(&mut self, tracked: Option<&ActorContract>) {
        let Some(c) = tracked else {
            *self = Self::default();
            return;
        };
        if self.revision != Some(c.revision) {
            self.revision = Some(c.revision);
            self.pending = true;
        }
        let Some(d) = &c.details else { return };
        let mut next = Tracked {
            id: d.contract_id.clone(),
            title: d.title.clone(),
            giver: d.giver_name.clone(),
            current: d
                .current_objective
                .as_ref()
                .map(|o| o.text.clone())
                .unwrap_or_default(),
            completed: d.objectives_completed,
            total: d.objectives_total,
            ends: d.ends_at_unix_ms.filter(|t| *t > 0),
            history: Vec::new(),
        };
        if let Some(old) = self.current.take() {
            // Several bounties can share the same definition but have different targets.
            let same = old.id == next.id && old.title == next.title && old.giver == next.giver;
            if same && next.completed >= old.completed {
                next.history = old.history;
                // Multiple visible objectives can finish in any order. Never guess which one.
                if old.total.saturating_sub(old.completed) == 1
                    && next.completed - old.completed == 1
                    && !old.current.is_empty()
                    && old.current != next.current
                {
                    next.history.push(old.current);
                    if next.history.len() > 128 {
                        next.history.remove(0);
                    }
                }
            }
        }
        self.current = Some(next);
        self.pending = false;
    }
}

#[derive(Serialize)]
struct Rank {
    name: String,
    threshold: i64,
    runs: i64,
}
#[derive(Serialize)]
struct Reward {
    id: String,
    name: String,
    tier: Option<u32>,
    probability: Option<f64>,
}
// Keep dynamic values bound to the exact contract family and the active game build.
#[derive(Serialize, Default)]
struct BriefHints {
    objectives: Vec<String>,
    constants: std::collections::BTreeMap<String, String>,
    // Missing rates are not proof that a fuel is out of scope.
    requested_fuel: Option<String>,
}

fn brief_hints(db: &Connection, id: &str) -> rusqlite::Result<BriefHints> {
    let mut hints = BriefHints::default();
    let (family, generator, source): (String, String, String) = db.query_row(
        "SELECT coalesce(template,''),generator,source_field FROM contracts WHERE id=?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let pattern = match family.as_str() {
        "ContractTemplate.ShipAmbush" => Some("ShipAmbush_obj_*"),
        "ContractTemplate.Bounty"
        | "ContractTemplate.Bounty_NearLocation"
        | "ContractTemplate.EliminateSpecific"
        | "ContractTemplate.EliminateSpecific_ParentLocation"
        | "ContractTemplate.EliminateSpecific_ParentLocation_MarkerToGuide" => Some("bounty_obj_*"),
        "ContractTemplate.RecoverCargo" => Some("hauling__recovery_objective_delivery_long*"),
        _ if generator.ends_with("_RecoverItem") => Some("delivery_*_short"),
        f if f.starts_with("ContractTemplate.ShipRefuel") => Some("ShipRefuel_obj_*"),
        "ContractTemplate.BoardShip" => Some("BoardShip_obj_*"),
        f if f.starts_with("ContractTemplate.DefendDestructible")
            || f.starts_with("ContractTemplate.DefendEntitesAndEscort") =>
        {
            Some("DefendDestructibleEntities_Defend*")
        }
        f if f.starts_with("ContractTemplate.ItemResourceGathering")
            || f.starts_with("ContractTemplate.Salvage_ResourceGathering") =>
        {
            Some("Industrial_Obj_*")
        }
        f if f.starts_with("ContractTemplate.HaulCargo_") => Some("HaulCargo_obj_*"),
        // A family without a custom matcher can still have static properties.
        _ => None,
    };
    // LIKE uses the catalogue's NOCASE index. GLOB also checks literal
    // underscores in the key, since they are single-character wildcards in LIKE.
    let prefix = pattern.map(|s| s.replace('*', "%"));
    hints.objectives = db
        .prepare(
            "SELECT value FROM localizations
             WHERE key IN ('TravelObjective_Short','TravelObjective_Short,P',
                           'TravelObjective_Long','TravelObjective_Long,P')
               AND value LIKE '%~mission(%'
             UNION SELECT value FROM localizations
             WHERE ?1 IS NOT NULL AND key LIKE ?2 AND key GLOB ?1 AND value LIKE '%~mission(%'
             UNION SELECT value FROM localizations
             WHERE ?1='bounty_obj_*' AND key LIKE 'LocateKill%'
               AND key GLOB 'LocateKill_TravelObjective_*' AND value LIKE '%~mission(%'",
        )?
        .query_map(rusqlite::params![pattern, prefix], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    hints.objectives.sort_by_key(|s| std::cmp::Reverse(s.len()));

    // Only expose single, invariant display options. Random approval codes and
    // generated ships/locations cannot be determined from the generator alone.
    let Some((group, _)) = source.split_once(".contracts[") else {
        return Ok(hints);
    };
    let props=db.prepare("WITH overrides AS (
        SELECT json_extract(body, '$.data.' || ?2 || '.contractParams.propertyOverrides') base,
               json_extract(body, '$.data.' || ?3 || '.paramOverrides.propertyOverrides') specific
        FROM raw_records WHERE domain='contracts' AND record=?1 AND json_valid(body)
    ), supplied AS (
        SELECT p.value v FROM overrides, json_each(base) p
        UNION ALL SELECT p.value v FROM overrides, json_each(specific) p
    ), props AS (
        SELECT v FROM supplied
        UNION ALL
        -- Fuel prices normally live on the exact contract template, while
        -- the requested fuels and quantities are set by the generator.
        SELECT p.value FROM raw_records t, json_each(t.body, '$.data.contractProperties') p
        WHERE ?5 GLOB 'ContractTemplate.ShipRefuel*'
          AND t.domain='contracts' AND t.record=?5 AND json_valid(t.body)
          AND lower(json_extract(p.value,'$.extendedTextToken')) IN
              ('fuelrate','qtfuelrate','hydrogenfuel','qtfuel','fueltype','refuelrequest')
          AND NOT EXISTS (
              SELECT 1 FROM supplied s WHERE
                lower(json_extract(s.v,'$.extendedTextToken'))=lower(json_extract(p.value,'$.extendedTextToken'))
                OR (nullif(json_extract(p.value,'$.missionVariableName'),'') IS NOT NULL AND
                    json_extract(s.v,'$.missionVariableName')=json_extract(p.value,'$.missionVariableName'))
          )
    )
    SELECT lower(json_extract(v,'$.extendedTextToken')) token, json_extract(v,'$.value')
    FROM props WHERE lower(json_extract(v,'$.extendedTextToken')) IN
        ('missionmaxscusize','scripamount','system','danger','objects','hint_tool','hint_location',
         'fueltype','refuelrequest','fuelrate','qtfuelrate','hydrogenfuel','qtfuel',
         'cargogradetoken','cargoroutetoken','reputationrank')
    AND json_type(v,'$.value')='object'
    -- A different title or description cannot change an unrelated invariant.
    -- Reject the particular field if a variant can override it, even by variable name.
    AND NOT EXISTS (
        SELECT 1 FROM variants x WHERE x.parent_id=?4 AND
          CASE WHEN NOT json_valid(x.overrides) THEN 1 ELSE EXISTS (
            SELECT 1 FROM json_each(x.overrides,'$.propertyOverrides') o
            WHERE lower(json_extract(o.value,'$.extendedTextToken'))=lower(json_extract(v,'$.extendedTextToken'))
               OR (nullif(json_extract(v,'$.missionVariableName'),'') IS NOT NULL AND
                   json_extract(o.value,'$.missionVariableName')=json_extract(v,'$.missionVariableName'))
          ) END
    )
    GROUP BY token HAVING count(*)=1")?
        .query_map(rusqlite::params![generator,group,source,id,family],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?)))?
        .collect::<Result<Vec<_>,_>>()?;
    let mut fuels = None;
    for (name, raw) in props {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let Some([item]) = value["options"].as_array().map(Vec::as_slice) else {
            continue;
        };
        if item["weighting"].as_f64().unwrap_or(0.0) <= 0.0 {
            continue;
        }
        match (name.as_str(), value["_"].as_str()) {
            ("scripamount" | "fuelrate" | "qtfuelrate" | "hydrogenfuel" | "qtfuel",
                Some("MissionPropertyValue_Integer"))
                if item["variation"].as_i64() == Some(0) =>
            {
                if let Some(n) = item["value"].as_u64().filter(|&n| n > 0 || name == "scripamount") {
                    hints.constants.insert(name, n.to_string());
                }
            }
            ("scripamount" | "fuelrate" | "qtfuelrate" | "hydrogenfuel" | "qtfuel", _) => {}
            (_, Some("MissionPropertyValue_StringHash")) => {
                if let Some(key) = item["textId"].as_str().and_then(|v| v.strip_prefix('@')) {
                    if name == "refuelrequest" {
                        fuels = key.strip_prefix("RefuelRequest_").map(str::to_owned);
                    }
                    if let Some(label) = db
                        .query_row(
                            "SELECT min(value) FROM localizations WHERE key=?1
                             AND trim(value)<>'' AND length(value)<=512 AND value NOT GLOB '@*'
                             AND (value NOT GLOB '*~*(*)*' OR ?2 IN ('refuelrequest','fueltype'))
                             AND value NOT LIKE '%LOC_UNINITIALIZED%'
                             AND (?2<>'missionmaxscusize' OR value LIKE '% SCU')
                             HAVING count(DISTINCT value)=1",
                            rusqlite::params![key, name],
                            |r| r.get::<_, String>(0),
                        )
                        .optional()?
                    {
                        hints.constants.insert(name, label);
                    }
                }
            }
            _ => {}
        }
    }
    if family.starts_with("ContractTemplate.ShipRefuel") {
        // Some translated briefs inline both prices even for one-fuel jobs.
        if !matches!(fuels.as_deref(), Some("Hydrogen" | "Both")) {
            hints.constants.remove("fuelrate");
            hints.constants.remove("hydrogenfuel");
        }
        if !matches!(fuels.as_deref(), Some("Quantum" | "Both")) {
            hints.constants.remove("qtfuelrate");
            hints.constants.remove("qtfuel");
        }
        hints.requested_fuel = fuels.filter(|kind| matches!(kind.as_str(), "Hydrogen" | "Quantum" | "Both"));
        // The stock wording nests the same tokens in two localized labels.
        // Expand only these fixed numeric fields, once, as plain text.
        for field in ["refuelrequest", "fueltype"] {
            let Some(mut label) = hints.constants.remove(field) else { continue };
            for token in ["FuelRate", "QTFuelRate", "HydrogenFuel", "QTFuel"] {
                let value = hints.constants.get(&token.to_ascii_lowercase())
                    .map(String::as_str).unwrap_or("—");
                label = label.replace(&format!("~mission({token})"), value);
            }
            if !label.contains("~mission(") {
                hints.constants.insert(field.to_owned(), label);
            }
        }
    }
    Ok(hints)
}

#[derive(Serialize)]
pub struct Info {
    hints: BriefHints,
    title: String,
    giver: String,
    brief: Option<String>,
    alternate_brief: bool,
    rank: Option<String>,
    gain: Option<i64>,
    ranks: Vec<Rank>,
    rewards: Vec<Reward>,
}

// A title is not a unique identifier. Only exact definitions can establish rewards.
fn lookup(db: &Connection, id: &str) -> rusqlite::Result<Option<Info>> {
    let Some((title, giver, brief, rank)) = db
        .query_row(
            "SELECT coalesce(c.title,''),coalesce(c.giver,''),
        (SELECT min(description) FROM mission_briefs b WHERE b.contract_id=c.id
         HAVING count(DISTINCT description)=1),
        (SELECT min(name) FROM ranks r WHERE r.standing=c.min_rank AND r.scope=c.scope
         HAVING count(DISTINCT name)=1)
        FROM contracts c WHERE c.id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
    else {
        return Ok(None);
    };
    let gain: Option<i64> = db
        .query_row(
            "SELECT min(amount) FROM reputation_gains WHERE id=?1
        HAVING count(DISTINCT faction)=1 AND count(DISTINCT amount)=1 AND min(amount)>0",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let ranks = if let Some(amount) = gain {
        db.prepare("SELECT DISTINCT name,threshold,successes_from_zero FROM reputation_steps
         WHERE id=?1 AND amount=?2 AND threshold>0 AND name IS NOT NULL AND successes_from_zero IS NOT NULL
         ORDER BY threshold")?.query_map(rusqlite::params![id,amount],|r|Ok(Rank{name:r.get(0)?,threshold:r.get(1)?,runs:r.get(2)?}))?
         .collect::<Result<Vec<_>,_>>()?
    } else {
        vec![]
    };
    // Probabilities are shown only for a complete, single draw with known weights.
    let rewards=db.prepare("WITH options AS (
        SELECT blueprint,pool,pool_size,chance,weight,source_field FROM mission_blueprints
        WHERE id=?1 AND blueprint IS NOT NULL
    ), odds AS (
        SELECT CASE WHEN count(DISTINCT pool)=1 AND count(DISTINCT source_field)=1
        AND count(*)=count(DISTINCT blueprint) AND count(*)=min(pool_size) AND count(*)=max(pool_size)
        AND count(chance)=count(*) AND min(chance)=max(chance) AND min(chance) BETWEEN 0 AND 1
        AND count(weight)=count(*) AND min(weight)>=0 AND sum(weight)>0
        THEN min(chance)/sum(weight) END AS factor FROM options
    )
    SELECT o.blueprint,coalesce(min(r.name),''),min(r.tier),min(o.weight)*min(odds.factor)
    FROM options o CROSS JOIN odds LEFT JOIN recipes r ON r.blueprint=o.blueprint
    GROUP BY o.blueprint ORDER BY 2 COLLATE NOCASE,1")?
        .query_map([id],|r|Ok(Reward{id:r.get(0)?,name:r.get(1)?,tier:r.get(2)?,probability:r.get(3)?}))?
        .collect::<Result<Vec<_>,_>>()?;
    Ok(Some(Info {
        hints: brief_hints(db, id).unwrap_or_default(),
        title,
        giver,
        brief,
        alternate_brief: false,
        rank,
        gain,
        ranks,
        rewards,
    }))
}

// Some descriptions point to a contractor's localized text pool. Require both the
// exact generator and the observed title, with one distinct paired description.
fn contractor_brief(
    db: &Connection,
    id: &str,
    title: &str,
) -> rusqlite::Result<Option<(String, Option<String>)>> {
    db.query_row(
        "SELECT min(d.value), CASE WHEN count(DISTINCT d.key)=1 THEN min(d.key) END FROM contracts c
        JOIN localizations t ON t.value=?2
        JOIN localizations d ON d.key=replace(t.key,'_Title_','_Desc_')
        WHERE c.id=?1 AND c.generator LIKE 'ContractGenerator.%'
        AND t.key GLOB substr(c.generator,length('ContractGenerator.')+1)||'_*_Title_*'
        AND d.key<>t.key AND d.value<>''
        HAVING count(DISTINCT d.value)=1",
        rusqlite::params![id, title],
        |row| Ok((row.get(0)?,row.get(1)?)),
    )
    .optional()
}

// Optional, read-only companion text. It never replaces the game's title,
// objective templates, rank, rewards or other data in the extracted catalogue.
fn brief_cache(channel: Channel, version: &str) -> Option<Connection> {
    if version.is_empty() || !version.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let file = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("SC Flight Companion")
        .join("briefs")
        .join(channel.name())
        .join(version)
        .join("texts.sqlite");
    if !file.is_file() {
        return None;
    }
    Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()
}

pub(crate) fn brief_due(channel: Channel, version: &str) -> bool {
    let Some(db) = brief_cache(channel, version) else {
        return false;
    };
    db.query_row(
        "SELECT json_extract(data,'$.enabled')=1 AND json_extract(data,'$.auto')=1
         AND (unixepoch() - coalesce(json_extract(data,'$.checked'),0) NOT BETWEEN 0 AND 3599)
         FROM settings WHERE id=1",
        [],
        |row| row.get(0),
    )
    .unwrap_or(false)
}

// Load once per build / translation revision. Journal events and tracked
// objectives remain in their original language for matching and deduplication.
fn objective_index(db: &Connection) -> Option<serde_json::Value> {
    let json: String = db
        .query_row(
            "SELECT o.data FROM objectives o JOIN settings s ON s.id=o.id
             WHERE o.id=1 AND json_extract(s.data,'$.enabled')=1
             AND json_extract(s.data,'$.objective_index')=1",
            [],
            |row| row.get(0),
        )
        .ok()?;
    serde_json::from_str(&json).ok()
}

#[tauri::command]
pub async fn objective_texts(channel: Channel, expected: String) -> Option<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(move || {
        if catalog::build(channel)? != expected {
            return None;
        }
        objective_index(&brief_cache(channel, &expected)?)
    })
    .await
    .ok()?
}

fn alternate(cache: &Connection, key: &str) -> Option<String> {
    cache
        .query_row(
            "SELECT value FROM briefs WHERE key=lower(ltrim(?1,'@'))
        AND length(value) BETWEEN 1 AND 160000 AND trim(value)<>''
        AND EXISTS(SELECT 1 FROM settings WHERE id=1 AND json_extract(data,'$.enabled')=1)",
            [key],
            |r| r.get(0),
        )
        .ok()
}

fn direct_key(db: &Connection, id: &str) -> Option<String> {
    db.query_row("SELECT min(description_key) FROM mission_briefs
        WHERE contract_id=?1 HAVING count(DISTINCT description_key)=1 AND count(DISTINCT description)=1",
        [id],|row|row.get(0)).ok()
}

fn read(
    channel: Channel,
    expected: &str,
    id: &str,
    preview: Option<&str>,
    observed: Option<&str>,
) -> Result<Option<Info>, &'static str> {
    let (dir, build) = catalog::active(channel).ok_or("Catalogue unavailable")?;
    if build != expected {
        return Err("Build mismatch");
    }
    let db =
        Connection::open_with_flags(dir.join("catalog.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "Cannot open catalogue")?;
    let key = if let Some(example) = preview {
        let name = match example {
            "ambush" => "EckhartSecurity_ShipAmbush_Nyx_Intro",
            "cargo" => "EchhartSecurity_Nyx_VeryEasy_RecoverCargo",
            _ => return Err("Unknown example"),
        };
        db.query_row(
            "SELECT min(id) FROM contracts WHERE internal_name=?1 HAVING count(*)=1",
            [name],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(|_| "Example unavailable")?
        .unwrap_or_default()
    } else {
        id.trim().trim_matches(['{', '}']).to_ascii_lowercase()
    };
    if key.is_empty() {
        return Ok(None);
    }
    let mut info = lookup(&db, &key).map_err(|_| "Contract unavailable")?;
    if let Some(item) = &mut info {
        let cache = brief_cache(channel, expected);
        let description_key = if item.brief.as_deref().is_some_and(|s| {
            s.starts_with("~mission(Contractor|")
                && s.ends_with(')')
                && s.matches("~mission(").count() == 1
        }) {
            let found =
                observed.and_then(|title| contractor_brief(&db, &key, title).ok().flatten());
            let (text, id) = found.map_or((None, None), |(text, id)| (Some(text), id));
            item.brief = text;
            id
        } else if cache.is_some() {
            direct_key(&db, &key)
        } else {
            None
        };
        if let (Some(db), Some(id)) = (cache, description_key) {
            if let Some(text) = alternate(&db, &id) {
                item.brief = Some(text);
                item.alternate_brief = true;
            }
        }
    }
    Ok(info)
}

#[tauri::command]
pub async fn mission_info(
    channel: Channel,
    expected: String,
    id: String,
    preview: Option<String>,
    observed: Option<String>,
) -> Result<Option<Info>, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        read(
            channel,
            &expected,
            &id,
            preview.as_deref(),
            observed.as_deref(),
        )
    })
    .await
    .map_err(|_| "Contract lookup interrupted")?
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_telemetry_proto::v1::{ContractDetails, ContractObjective};
    #[test]
    fn require_unique_contractor_description() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE contracts(id,generator);CREATE TABLE localizations(key,value);
            INSERT INTO contracts VALUES('a','ContractGenerator.Test');
            INSERT INTO localizations VALUES('Test_Intro_Title_001','Job'),('Test_Intro_Desc_001','Brief'),
            ('Other_Intro_Title_001','Job'),('Other_Intro_Desc_001','Unrelated');").unwrap();
        assert_eq!(
            contractor_brief(&db, "a", "Job").unwrap(),
            Some(("Brief".into(), Some("Test_Intro_Desc_001".into())))
        );
        assert!(contractor_brief(&db, "a", "Wrong").unwrap().is_none());
        db.execute_batch("INSERT INTO localizations VALUES('Test_Extra_Title_002','Job'),('Test_Extra_Desc_002','Different');").unwrap();
        assert!(contractor_brief(&db, "a", "Job").unwrap().is_none());
    }
    #[test]
    fn companion_description_is_opt_in_and_requires_an_exact_key() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE mission_briefs(contract_id,description_key,description);
            CREATE TABLE settings(id,data);
            CREATE TABLE briefs(key PRIMARY KEY,value);
            INSERT INTO mission_briefs VALUES('a','@Board_Desc','Text'),('b','@Other','Text');
            INSERT INTO briefs VALUES('board_desc','Nom : ~mission(TargetName)');
            INSERT INTO settings VALUES(1,'{}');",
        )
        .unwrap();
        let key = direct_key(&db, "a").unwrap();
        assert_eq!(key, "@Board_Desc");
        assert!(alternate(&db, &key).is_none());
        db.execute("UPDATE settings SET data=json_object('enabled',1)", [])
            .unwrap();
        assert_eq!(
            alternate(&db, &key).as_deref(),
            Some("Nom : ~mission(TargetName)")
        );
        assert!(alternate(&db, &direct_key(&db, "b").unwrap()).is_none());
        db.execute("INSERT INTO mission_briefs VALUES('a','@Other','Text')", [])
            .unwrap();
        assert!(direct_key(&db, "a").is_none());
    }
    #[test]
    fn objectives_require_the_enabled_cache_and_current_format() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE settings(id,data);
             INSERT INTO settings VALUES(1,json_object('enabled',1));",
        )
        .unwrap();
        assert!(objective_index(&db).is_none());
        db.execute_batch(
            "CREATE TABLE objectives(id,data);
             INSERT INTO objectives VALUES(1,'{\"pairs\":[[\"test\",\"Wait\",\"Attendre\"]]}');",
        )
        .unwrap();
        assert!(objective_index(&db).is_none());
        db.execute(
            "UPDATE settings SET data=json_set(data,'$.objective_index',1)",
            [],
        )
        .unwrap();
        assert_eq!(objective_index(&db).unwrap()["pairs"][0][2], "Attendre");
        db.execute("UPDATE settings SET data=json_set(data,'$.enabled',0)", [])
            .unwrap();
        assert!(objective_index(&db).is_none());
    }
    fn event(revision: u32, id: &str, n: u32, total: u32, text: &str) -> ActorContract {
        ActorContract {
            revision,
            details: Some(ContractDetails {
                contract_id: id.to_owned(),
                objectives_completed: n,
                objectives_total: total,
                current_objective: (!text.is_empty())
                    .then(|| ContractObjective { text: text.into() }),
                ..Default::default()
            }),
        }
    }
    #[test]
    fn fuel_prices_follow_the_exact_template_and_request() {
        use serde_json::json;
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE contracts(id,template,generator,source_field);
            CREATE TABLE localizations(key,value);
            CREATE TABLE raw_records(domain,record,body);
            CREATE TABLE variants(parent_id,overrides);
            INSERT INTO contracts VALUES('a','ContractTemplate.ShipRefueling','Board','groups[0].contracts[0]');
            INSERT INTO localizations VALUES('RefuelRequest_Both','~mission(FuelRate) H + ~mission(QTFuelRate) QT'),
                ('RefuelRequest_Hydrogen','~mission(FuelRate) H'),('FuelType_Both','~mission(HydrogenFuel) + ~mission(QTFuel)');").unwrap();
        let number = |name, amount, variation| json!({"extendedTextToken":name,"value":{
            "_":"MissionPropertyValue_Integer","options":[{"weighting":1,"value":amount,"variation":variation}]}}
        );
        let label = |name, key| json!({"extendedTextToken":name,"value":{
            "_":"MissionPropertyValue_StringHash","options":[{"weighting":1,"textId":key}]}}
        );
        let base = json!({"data":{"contractProperties":[number("FuelRate",960,0),
            number("QTFuelRate",2160,0),label("RefuelRequest","@RefuelRequest_Both")]}});
        db.execute("INSERT INTO raw_records VALUES('contracts','ContractTemplate.ShipRefueling',?1)",
            [base.to_string()]).unwrap();
        let lookup = |props: serde_json::Value| {
            let board = json!({"data":{"groups":[{"contracts":[{"paramOverrides":{
                "propertyOverrides":props}}]}]}});
            db.execute("DELETE FROM raw_records WHERE record='Board'", []).unwrap();
            db.execute("INSERT INTO raw_records VALUES('contracts','Board',?1)", [board.to_string()]).unwrap();
            brief_hints(&db,"a").unwrap()
        };
        let both = lookup(json!([label("FuelType","@FuelType_Both"),
            number("HydrogenFuel",45,0),number("QTFuel",27,0)]));
        assert_eq!(both.requested_fuel.as_deref(), Some("Both"));
        let prices = both.constants;
        assert_eq!(prices["refuelrequest"], "960 H + 2160 QT");
        assert_eq!(prices["fueltype"], "45 + 27");
        assert_eq!(prices["fuelrate"], "960");
        assert_eq!(prices["qtfuelrate"], "2160");
        let single = lookup(json!([label("RefuelRequest","@RefuelRequest_Hydrogen"),
            number("FuelRate",420,0)]));
        assert_eq!(single.requested_fuel.as_deref(), Some("Hydrogen"));
        assert_eq!(single.constants["refuelrequest"], "420 H");
        assert!(!single.constants.contains_key("qtfuelrate"));
        let qt = lookup(json!([label("RefuelRequest","@RefuelRequest_Quantum")]));
        assert_eq!(qt.requested_fuel.as_deref(), Some("Quantum"));
        assert!(!qt.constants.contains_key("fuelrate"));
        let unknown = lookup(json!([label("RefuelRequest","@LOC_UNINITIALIZED")]));
        assert!(unknown.requested_fuel.is_none());
        let random = lookup(json!([number("FuelRate",420,100)]));
        assert_eq!(random.requested_fuel.as_deref(), Some("Both"));
        assert!(!random.constants.contains_key("fuelrate"));
        db.execute("INSERT INTO variants VALUES('a',?1)",
            [json!({"propertyOverrides":[number("QTFuelRate",5,0)]}).to_string()]).unwrap();
        let variant = lookup(json!([]));
        assert_eq!(variant.constants["refuelrequest"], "960 H + — QT");
    }

    #[test]
    fn bounty_parameters_are_bound_to_one_definition_and_one_option() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE contracts(id,template,generator,source_field);
            CREATE TABLE localizations(key,value);
            CREATE TABLE raw_records(domain,record,body);
            CREATE TABLE variants(parent_id,overrides);
            INSERT INTO contracts VALUES('a','ContractTemplate.Bounty','Board','groups[0].contracts[0]');
            INSERT INTO localizations VALUES('system_a','System A'),('risk_a','Low risk'),
                ('TravelObjective_Short,P','Go to ~mission(Location)'),
                ('bounty_obj_short_01','Locate ~mission(TargetName)'),
                ('ShipAmbush_obj_test','Find ~mission(AmbushTarget)');").unwrap();
        let prop = |token, key| {
            serde_json::json!({"extendedTextToken":token, "value":{
            "_":"MissionPropertyValue_StringHash","options":[{"weighting":1.0,"textId":key}]}})
        };
        let mut properties = serde_json::json!([
            prop("System", "@system_a"),
            prop("Danger", "@risk_a"),
            prop("TargetName", "@system_a")
        ]);
        let insert = |props: &serde_json::Value| {
            let body = serde_json::json!({"data":{"groups":[{"contracts":[{"paramOverrides":{
                "propertyOverrides":props}}]}]}});
            db.execute("DELETE FROM raw_records", []).unwrap();
            db.execute(
                "INSERT INTO raw_records VALUES('contracts','Board',?1)",
                [body.to_string()],
            )
            .unwrap();
        };
        insert(&properties);
        let hints = brief_hints(&db, "a").unwrap();
        assert_eq!(hints.constants["system"], "System A");
        assert_eq!(hints.constants["danger"], "Low risk");
        assert_eq!(hints.constants.len(), 2);
        assert!(hints
            .objectives
            .iter()
            .any(|t| t == "Go to ~mission(Location)"));
        assert!(hints
            .objectives
            .iter()
            .any(|t| t == "Locate ~mission(TargetName)"));
        assert_eq!(hints.objectives.len(), 2);
        properties[0]["value"]["options"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"weighting":1.0,"textId":"@other"}));
        insert(&properties);
        assert!(!brief_hints(&db, "a")
            .unwrap()
            .constants
            .contains_key("system"));
        db.execute(
            "INSERT INTO variants VALUES('a',?1)",
            [r#"{"stringParamOverrides":[{"param":"Title"}]}"#],
        )
        .unwrap();
        assert_eq!(brief_hints(&db, "a").unwrap().constants["danger"], "Low risk");
        db.execute(
            "INSERT INTO variants VALUES('a',?1)",
            [r#"{"propertyOverrides":[{"extendedTextToken":"DANGER"}]}"#],
        )
        .unwrap();
        assert!(brief_hints(&db, "a").unwrap().constants.is_empty());

        db.execute("UPDATE contracts SET template='ContractTemplate.Other'", [])
            .unwrap();
        insert(&serde_json::json!([
            prop("Objects", "@risk_a"),
            prop("System", "@system_a"),
            prop("Danger", "@risk_a")
        ]));
        let hints = brief_hints(&db, "a").unwrap();
        assert_eq!(hints.constants["objects"], "Low risk");
        assert_eq!(hints.constants["system"], "System A");
        assert!(!hints.constants.contains_key("danger"));
    }
    #[test]
    fn wave_contracts_use_shared_travel_without_assuming_a_site() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE contracts(id,template,generator,source_field);
             CREATE TABLE localizations(key,value);
             INSERT INTO contracts VALUES
                 ('training','ContractTemplate.ShipWaveAttack','Board',''),
                 ('intersec','ContractTemplate.ShipWaveAttack_NonTraining','Board','');
             INSERT INTO localizations VALUES
                 ('TravelObjective_Short,P','Go to ~mission(Location)'),
                 ('TravelObjective_Long,P','Go to ~mission(Location)'),
                 ('bounty_obj_short','Locate ~mission(TargetName)');",
        )
        .unwrap();
        for id in ["training", "intersec"] {
            let hints = brief_hints(&db, id).unwrap();
            assert_eq!(hints.objectives, ["Go to ~mission(Location)"]);
            assert!(hints.constants.is_empty());
        }
    }

    #[test]
    fn different_targets_do_not_share_travel_history() {
        let mut feed = Tracker::default();
        let mut first = event(1, "shared", 0, 1, "Go to station");
        first.details.as_mut().unwrap().title = "Bounty A".into();
        feed.receive(Some(&first));
        let mut second = event(2, "shared", 1, 2, "Neutralize B");
        second.details.as_mut().unwrap().title = "Bounty B".into();
        feed.receive(Some(&second));
        assert!(feed.snapshot().unwrap().history.is_empty());
    }
    #[test]
    fn sparse_details_and_transitions() {
        let mut feed = Tracker::default();
        feed.receive(Some(&event(12, "a", 0, 1, "Fly")));
        feed.receive(Some(&ActorContract {
            revision: 12,
            details: None,
        }));
        assert_eq!(feed.snapshot().unwrap().current, "Fly");
        feed.receive(Some(&ActorContract {
            revision: 13,
            details: None,
        }));
        assert!(feed.snapshot().is_none());
        feed.receive(Some(&event(13, "a", 1, 1, "")));
        feed.receive(Some(&event(14, "a", 1, 2, "Collect")));
        assert_eq!(feed.snapshot().unwrap().history, ["Fly"]);
        feed.receive(Some(&event(15, "a", 1, 2, "Collect 2/4")));
        assert_eq!(feed.snapshot().unwrap().history, ["Fly"]);
        feed.receive(Some(&event(16, "b", 0, 2, "Other")));
        feed.receive(Some(&event(17, "b", 1, 2, "Other")));
        assert!(feed.snapshot().unwrap().history.is_empty());
        feed.receive(None);
        assert!(feed.snapshot().is_none());
    }
    #[test]
    #[ignore = "requires local LIVE and PTU catalogues"]
    fn local_catalogues_missions() {
        for c in [Channel::Ptu, Channel::Live] {
            let version = catalog::build(c).unwrap();
            let (dir, _) = catalog::active(c).unwrap();
            let db = Connection::open_with_flags(
                dir.join("catalog.sqlite"),
                OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .unwrap();
            let id: String = db
                .query_row(
                    "SELECT id FROM contracts WHERE internal_name='Eckhart_Nyx_VLRT_DefendShip'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            let rescue = lookup(&db, &id).unwrap().unwrap();
            assert!(rescue.brief.unwrap().contains("~mission(Location|Address)"));
            assert!(rescue
                .hints
                .objectives
                .iter()
                .any(|s| s == "Go to ~mission(Location)"));
            let ambush = read(c, &version, "", Some("ambush"), None)
                .unwrap()
                .unwrap();
            assert!(ambush
                .hints
                .objectives
                .iter()
                .any(|s| s == "Ambush ~mission(AmbushTarget)"));
            assert!(ambush
                .hints
                .objectives
                .iter()
                .any(|s| s == "Go to ~mission(Location)"));
            assert!(!ambush.hints.constants.contains_key("approvalcode"));
            assert!(!ambush.hints.constants.contains_key("ambushtarget"));
            assert_eq!(ambush.rewards.len(), 5);
            assert_eq!(ambush.gain, Some(100));
            assert!(ambush
                .ranks
                .iter()
                .all(|r| r.runs == (r.threshold + 99) / 100));
            assert!(!ambush.ranks.is_empty());
            assert!(ambush
                .rewards
                .iter()
                .any(|r| r.id.ends_with("_SonicLite_SCItem") && !r.name.is_empty()));
            assert!(ambush.rewards.iter().all(|r| r.probability == Some(0.2)));
            let cargo = read(c, &version, "", Some("cargo"), None).unwrap().unwrap();
            assert_eq!(
                cargo
                    .hints
                    .constants
                    .get("missionmaxscusize")
                    .map(String::as_str),
                Some("32 SCU")
            );
            assert!(cargo.rewards.is_empty());
            assert!(cargo.brief.unwrap().to_lowercase().contains("tractor beam"));
            assert!(read(c, &version, "unknown", None, None).unwrap().is_none());
            assert!(read(c, "0", "", Some("cargo"), None).is_err());
        }
    }
}
