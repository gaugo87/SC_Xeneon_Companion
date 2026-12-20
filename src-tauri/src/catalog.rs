use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum Channel {
    Live,
    Ptu,
}
impl Channel {
    pub fn name(self) -> &'static str {
        match self {
            Self::Live => "LIVE",
            Self::Ptu => "PTU",
        }
    }
    pub fn root(self) -> Option<PathBuf> {
        Some(
            PathBuf::from(env::var_os("LOCALAPPDATA")?)
                .join("SC Flight Companion")
                .join("catalogs")
                .join(self.name()),
        )
    }
}

#[derive(Deserialize)]
struct Pointer {
    generation: String,
    database: String,
}

fn generation(path: &str) -> Option<&str> {
    let (build, uid) = path.split_once('/')?;
    (!build.is_empty()
        && build.bytes().all(|c| c.is_ascii_digit())
        && uid.len() == 32
        && uid.bytes().all(|c| c.is_ascii_hexdigit()))
    .then_some(build)
}
pub(crate) fn active(ch: Channel) -> Option<(PathBuf, String)> {
    let dir = ch.root()?;
    let ptr: Pointer = serde_json::from_slice(&fs::read(dir.join("current.json")).ok()?).ok()?;
    if ptr.database != "catalog.sqlite" {
        return None;
    }
    let build = generation(&ptr.generation)?.to_owned();
    Some((dir.join(&ptr.generation), build))
}
pub fn build(ch: Channel) -> Option<String> {
    active(ch).map(|p| p.1)
}
fn png(path: &Path) -> Option<String> {
    if fs::metadata(path).ok()?.len() > 6_000_000 {
        return None;
    }
    let buf = fs::read(path).ok()?;
    buf.starts_with(b"\x89PNG\r\n\x1a\n")
        .then(|| format!("data:image/png;base64,{}", STANDARD.encode(buf)))
}

#[derive(Serialize, Deserialize)]
struct CrimeIcons {
    viewbox: String,
    fill: String,
    outline: String,
    levels: [String; 6],
}

fn crime_icons(dir: &Path) -> Option<CrimeIcons> {
    let path = dir.join("crimestat.json");
    if fs::metadata(&path).ok()?.len() > 32768 {
        return None;
    }
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn model_image(dir: &Path, path: &str) -> Option<String> {
    let hash = path.strip_prefix("visuals/")?.strip_suffix(".png")?;
    if hash.is_empty() || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    png(&dir.join(path))
}

#[derive(Serialize)]
struct SeatVisual {
    name: String,
    image: String,
}

// Driver, passenger and gunner seats can be shared. Resolve exact loadout
// references, preferring the base model and retaining distinct alternatives.
fn seat_candidates(db: &Connection, seat: &str) -> rusqlite::Result<Vec<(String, String)>> {
    let mut stmt = db.prepare(
        "SELECT DISTINCT s.class_name, s.name, s.image
         FROM ships s JOIN loadouts l ON l.parent=s.record
         WHERE l.class_name=?1 COLLATE NOCASE AND coalesce(s.image,'')<>''
         ORDER BY instr(lower(?1),lower(s.class_name)||'_')=1 DESC,
                  length(s.class_name),s.class_name",
    )?;
    let rows = stmt.query_map([seat], |r| {
        let name: String = r.get(1)?;
        Ok((
            name.trim().trim_end_matches("\\n").trim().to_owned(),
            r.get::<_, String>(2)?,
        ))
    })?;
    let mut seen = std::collections::HashSet::new();
    let mut choices = Vec::new();
    for row in rows {
        let row = row?;
        if seen.insert(row.clone()) {
            choices.push(row);
        }
    }
    Ok(choices)
}

#[derive(Serialize)]
pub struct Model {
    seat_visuals: Vec<SeatVisual>,
    crime_icons: Option<CrimeIcons>,
    build: String,
    name: String,
    role: String,
    image: Option<String>,
    flares: Option<u32>,
    noise: Option<u32>,
    ships: u32,
    visuals: u32,
    contracts: u32,
    recipes: u32,
}

#[tauri::command]
pub async fn ship_stats(channel: Channel, expected: String) -> Result<serde_json::Value, &'static str> {
    let (dir, build) = active(channel).ok_or("Catalogue unavailable")?;
    if build != expected {
        return Err("Build mismatch");
    }
    let path = dir.join("ship-stats.json");
    let error = "Rebuild the catalogue for ship data";
    if fs::metadata(&path).map_err(|_| error)?.len() > 8_000_000 {
        return Err(error);
    }
    let stats: serde_json::Value = serde_json::from_slice(&fs::read(path).map_err(|_| error)?)
        .map_err(|_| error)?;
    if stats["schema"] != 2 || stats["build"] != build || stats["channel"] != channel.name()
        || !stats["ships"].is_array() || !stats["guns"].is_object() {
        return Err(error);
    }
    Ok(stats)
}

#[tauri::command]
pub async fn model(
    channel: Channel,
    class_name: String,
    seat_class: Option<String>,
    expected: Option<String>,
) -> Result<Model, &'static str> {
    let (dir, build) = active(channel).ok_or("Catalogue unavailable")?;
    if expected.as_ref().is_some_and(|s| *s != build) {
        return Err("Build mismatch");
    }
    let db =
        Connection::open_with_flags(dir.join("catalog.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "Cannot open catalogue")?;
    let (ships,visuals,contracts,recipes)=db.query_row("SELECT count(*),count(DISTINCT NULLIF(image,'')),(SELECT count(*) FROM contracts),(SELECT count(*) FROM recipes) FROM ships",[],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?))).map_err(|_|"Catalogue incompatible")?;
    let mut m = Model {
        seat_visuals: Vec::new(),
        crime_icons: crime_icons(&dir),
        build,
        name: String::new(),
        role: String::new(),
        image: None,
        flares: None,
        noise: None,
        ships,
        visuals,
        contracts,
        recipes,
    };
    if class_name.is_empty() {
        if let Some(seat) = seat_class.filter(|s| !s.is_empty()) {
            let candidates = seat_candidates(&db, &seat).map_err(|_| "Ship index missing")?;
            for (name, path) in candidates {
                if let Some(image) = model_image(&dir, &path) {
                    m.seat_visuals.push(SeatVisual { name, image });
                }
            }
        } else {
            m.image = png(&dir.join("pilot.png"));
        }
        return Ok(m);
    }
    let ship: Option<(String,String,String)> = db.query_row(
        "SELECT coalesce(s.name,''),coalesce(s.image,''),coalesce(v.role,'') FROM ships s LEFT JOIN vehicle_profiles v USING(record) WHERE s.class_name=?1 COLLATE NOCASE ORDER BY s.skipped LIMIT 1",
        [&class_name],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).optional().map_err(|_|"Ship index missing")?;
    if let Some((name, path, role)) = ship {
        m.name = name;
        m.role = role;
        m.image = model_image(&dir, &path);
        let mut stmt=db.prepare("SELECT lower(ammo),max_count FROM factory_ammo WHERE class_name=?1 COLLATE NOCASE AND port LIKE '%countermeasure%'").map_err(|_|"Countermeasure index missing")?;
        let rows = stmt
            .query_map([class_name], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?))
            })
            .map_err(|_| "Countermeasure lookup failed")?;
        for (ammo, n) in rows.flatten() {
            if ammo.contains("flare") || ammo.contains("decoy") {
                *m.flares.get_or_insert(0) += n
            }
            if ammo.contains("chaff") || ammo.contains("noise") {
                *m.noise.get_or_insert(0) += n
            }
        }
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seat_matching_is_exact_and_preserves_shared_models() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE ships(record, class_name, name, image);
            CREATE TABLE loadouts(parent, class_name);
            INSERT INTO ships VALUES (1,'RSI_Ursa_Medivac','Medivac','b'),
            (2,'RSI_Ursa_Rover','Ursa','a'),(3,'RSI_Ursa_Rover_NPC','Ursa','a'),
            (4,'TMBL_Cyclone_AA','Cyclone AA','c');
            INSERT INTO loadouts VALUES (1,'RSI_Ursa_Rover_SCItem_Seat_Pilot'),
            (2,'RSI_Ursa_Rover_SCItem_Seat_Pilot'),(3,'RSI_Ursa_Rover_SCItem_Seat_Pilot'),
            (4,'TMBL_Cyclone_SCItem_Seat_Driver_AA');",
        )
        .unwrap();
        assert_eq!(
            seat_candidates(&db, "rsi_ursa_rover_scitem_seat_pilot").unwrap(),
            vec![
                ("Ursa".to_owned(), "a".to_owned()),
                ("Medivac".to_owned(), "b".to_owned())
            ]
        );
        assert!(seat_candidates(&db, "TMBL_Cyclone_SCItem_Seat_Driver")
            .unwrap()
            .is_empty());
        assert_eq!(
            seat_candidates(&db, "TMBL_Cyclone_SCItem_Seat_Driver_AA")
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn allow_only_generated_directories() {
        assert_eq!(
            generation("123/0123456789abcdef0123456789abcdef"),
            Some("123")
        );
        for bad in [
            "../dir",
            "1/../../outside",
            "/root",
            "x/0123456789abcdef0123456789abcdef",
            "1/../../db",
        ] {
            assert_eq!(generation(bad), None);
        }
    }
    #[tokio::test]
    #[ignore = "uses the LIVE catalogue with ground vehicles"]
    async fn live_ground_visuals() {
        let c = Channel::Live;
        let seat = Some("RSI_Ursa_Rover_SCItem_Seat_Pilot".to_owned());
        let rover = model(c, String::new(), seat.clone(), build(c))
            .await
            .unwrap();
        assert!(rover.image.is_none());
        assert!(rover.seat_visuals.first().unwrap().name.contains("Ursa"));
        let named = model(c, "RSI_Ursa_Medivac".into(), seat, build(c))
            .await
            .unwrap();
        assert!(named.image.is_some() && named.seat_visuals.is_empty());
        let suit = model(
            c,
            String::new(),
            Some("ARGO_ATLS_IKTI_SCItem_Seat_Driver".into()),
            build(c),
        )
        .await
        .unwrap();
        let first = suit.seat_visuals.first().unwrap();
        assert!(first.name.to_uppercase().ends_with("ATLS IKTI"));
        assert!(first.image.starts_with("data:image/png;base64,"));
    }
    #[tokio::test]
    #[ignore = "uses the two local extracted catalogues"]
    async fn local_catalogues() {
        for c in [Channel::Live, Channel::Ptu] {
            let m = model(c, "CRUS_Starfighter_Inferno".into(), None, build(c))
                .await
                .unwrap();
            assert!(m.image.is_some() && m.ships > 0 && m.recipes > 0 && m.contracts > 0);
            assert_eq!((m.flares, m.noise), (Some(48), Some(5)));
            assert!(model(c, "".into(), None, Some("0".into())).await.is_err());
        }
    }
}
