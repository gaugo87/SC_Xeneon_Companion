//! Read only the player's local HUD notifications and mission markers.
//! Instance IDs identify a run. Definition IDs identify catalogue records.
use crate::catalog::{self, Channel};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::Serialize;
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, SyncSender},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type ResultBox<T> = Result<T, Box<dyn std::error::Error>>;

#[path = "journal_activity.rs"]
mod activity;
#[path = "journal_source.rs"]
mod source;
use source::Mode;

#[derive(Debug, PartialEq)]
struct Line<'a> {
    kind: &'static str,
    mission: &'a str,
    title: &'a str,
}
fn field<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    Some(s.split_once(key)?.1.split_once(']')?.0)
}
fn guid(s: &str) -> Option<&str> {
    let s = s.trim_matches(['{', '}']);
    (s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
        && s.bytes().any(|c| c != b'0' && c != b'-'))
    .then_some(s)
}
fn parse(s: &str) -> Option<Line<'_>> {
    if let Some(msg) = s.strip_prefix("<SHUDEvent_OnNotification> Added notification \"") {
        // A mission title can itself contain quoted names and colons.
        let label = msg.rsplit_once("\" [")?.0.trim_end();
        let label = label.strip_suffix(':').unwrap_or(label).trim_end();
        let (prefix, title) = label.split_once(':')?;
        let title = title.trim();
        if title.is_empty() || title.len() > 1024 || title.contains('\0') {
            return None;
        }
        let kind = match prefix {
            "Contract Accepted" => "accepted",
            "New Objective" => "objective",
            "Received Blueprint" => "blueprint",
            "Contract Complete" => "completed",
            "Contract Failed" => "failed",
            "Contract Abandoned" => "abandoned",
            _ => return None,
        };
        let mission = if kind == "blueprint" {
            ""
        } else {
            guid(field(msg, "MissionId: [")?)?
        };
        return Some(Line {
            kind,
            mission,
            title,
        });
    }
    if s.starts_with("<CLocalMissionPhaseMarker::CreateMarker>") {
        return Some(Line {
            kind: "definition",
            mission: guid(field(s, "missionId [")?)?,
            title: guid(field(s, "contractDefinitionId[")?)?,
        });
    }
    let (mission, kind) = if s.starts_with("<EndMission>") {
        (
            guid(field(s, "MissionId[")?)?,
            match field(s, "CompletionType[")? {
                "Complete" => "completed",
                "Abandon" => "abandoned",
                "Fail" => "failed",
                _ => return None,
            },
        )
    } else if s.starts_with("<MissionEnded>") {
        (
            guid(s.split_once("mission_id ")?.1.split_whitespace().next()?)?,
            match s
                .split_once("mission_state MISSION_STATE_")?
                .1
                .split_whitespace()
                .next()?
            {
                "COMPLETED" => "completed",
                "ABANDONED" => "abandoned",
                "FAILED" => "failed",
                "ENDED" => "ended",
                _ => return None,
            },
        )
    } else {
        return None;
    };
    Some(Line {
        kind,
        mission,
        title: "",
    })
}

fn stamp(line: &[u8]) -> Option<&str> {
    if line.first() != Some(&b'<') || line.get(25) != Some(&b'>') {
        return None;
    }
    let ts = std::str::from_utf8(line.get(1..25)?).ok()?;
    ts.bytes()
        .zip(b"0000-00-00T00:00:00.000Z")
        .all(|(a, &b)| {
            if b == b'0' {
                a.is_ascii_digit()
            } else {
                a == b
            }
        })
        .then_some(ts)
}
fn directory(ch: Channel) -> Option<PathBuf> {
    Some(ch.root()?.parent()?.parent()?.join("journal"))
}
fn open(dir: &Path, ch: Channel) -> ResultBox<Connection> {
    fs::create_dir_all(dir)?;
    let mut db = Connection::open(dir.join(format!("{}.sqlite", ch.name())))?;
    db.execute_batch("PRAGMA journal_mode=WAL;
    PRAGMA synchronous=NORMAL;
    CREATE TABLE IF NOT EXISTS events (
      seq INTEGER PRIMARY KEY, at TEXT NOT NULL, session TEXT NOT NULL, build TEXT NOT NULL,
      kind TEXT NOT NULL, mission TEXT NOT NULL, title TEXT NOT NULL, delta INTEGER,
      UNIQUE(at,kind,mission,title));
    CREATE UNIQUE INDEX IF NOT EXISTS definitions ON events(mission,title,build) WHERE kind='definition';
    CREATE TABLE IF NOT EXISTS refinery_done (
      at TEXT NOT NULL, station TEXT NOT NULL, n INTEGER NOT NULL, PRIMARY KEY(at,station));
    CREATE TABLE IF NOT EXISTS files (
      file TEXT PRIMARY KEY, length INTEGER NOT NULL, modified INTEGER NOT NULL,
      session TEXT NOT NULL, cursor INTEGER NOT NULL);
    CREATE TABLE IF NOT EXISTS hotfix_sessions (session TEXT PRIMARY KEY);
    CREATE TABLE IF NOT EXISTS excluded_sessions (session TEXT PRIMARY KEY);
    CREATE INDEX IF NOT EXISTS events_session ON events(session);
    -- Older installs kept completion notifications separately. Link them to
    -- the most recent indexed session that had started at notification time.
    INSERT OR IGNORE INTO events(at,session,build,kind,mission,title)
      SELECT d.at,f.session,coalesce((SELECT build FROM events WHERE session=f.session LIMIT 1),''),
             'refinery','',d.station
      FROM refinery_done d JOIN files f ON f.session=(SELECT max(session) FROM files WHERE session<=d.at)
      WHERE NOT EXISTS (SELECT 1 FROM events e WHERE e.at=d.at AND e.kind='refinery'
                         AND e.mission='' AND e.title=d.station);")?;
    // Revisit old logs once for HUD types and to tag HOTFIX builds played
    // from LIVE. Never discard historical events when a log has rotated.
    let tx = db.transaction()?;
    let version = tx.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))?;
    if version < 3 {
        tx.execute("UPDATE files SET modified=-1, cursor=0", [])?;
    }
    if version < 2 {
        // Remove only the player's own channel transitions from earlier indexes.
        tx.execute(
            "DELETE FROM events WHERE kind IN ('channel_joined', 'channel_left')",
            [],
        )?;
    }
    if version < 3 {
        tx.pragma_update(None, "user_version", 3)?;
    }
    tx.commit()?;
    Ok(db)
}

#[derive(Clone, Default, PartialEq, Debug)]
struct Session {
    started: String,
    build: String,
}

#[derive(Clone, Copy)]
struct Source {
    channel: Channel,
    folder: &'static str,
}

impl Source {
    fn new(channel: Channel, folder: &'static str) -> Self {
        Self { channel, folder }
    }
    fn key(self, path: &Path) -> String {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        if self.folder == self.channel.name() {
            file.into_owned()
        } else {
            format!("{}/{file}", self.folder)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Active,
    Secondary,
    Archive,
}

#[cfg(test)]
fn import(db: &mut Connection, path: &Path, current: bool) -> ResultBox<Session> {
    ingest(db, path, current, &mut Default::default()).map(|(session, _)| session)
}
#[cfg(test)]
fn ingest(
    db: &mut Connection,
    path: &Path,
    current: bool,
    injuries: &mut crate::injuries::Injuries,
) -> ResultBox<(Session, Option<i64>)> {
    read_log(
        db,
        path,
        Source::new(Channel::Live, "LIVE"),
        if current { Role::Active } else { Role::Archive },
        injuries,
    )
}

fn read_log(
    db: &mut Connection,
    path: &Path,
    source: Source,
    role: Role,
    injuries: &mut crate::injuries::Injuries,
) -> ResultBox<(Session, Option<i64>)> {
    // A secondary Game.log may grow, but it must never change the active
    // session, trigger a contract view or supply the player's current injuries.
    let growing = role != Role::Archive;
    let current = role == Role::Active;
    let meta = path.metadata()?;
    let size = meta.len();
    let modified = meta.modified()?.duration_since(UNIX_EPOCH)?.as_micros() as i64;
    let key = source.key(path);
    let saved = db
        .query_row(
            "SELECT length,modified,session,cursor FROM files WHERE file=?1",
            [&key],
            |r| {
                Ok((
                    r.get::<_, u64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, u64>(3)?,
                ))
            },
        )
        .optional()?;
    if !growing
        && saved
            .as_ref()
            .is_some_and(|p| p.0 == size && p.1 == modified)
    {
        return Ok((Session::default(), None));
    }
    let mut file = BufReader::with_capacity(128 * 1024, File::open(path)?.take(size));
    let mut line = Vec::new();
    file.read_until(b'\n', &mut line)?;
    let Some(start) = stamp(&line) else {
        return Ok((Session::default(), None));
    };
    let build = std::str::from_utf8(&line)
        .ok()
        .and_then(|item| item.split_once(" Build(")?.1.split_once(')'))
        .map(|pair| pair.0)
        .filter(|s| s.len() <= 16 && s.bytes().all(|b| b.is_ascii_digit()))
        .unwrap_or("");
    let session = Session {
        started: start.into(),
        build: build.into(),
    };
    let mut cursor = line.len() as u64;
    // Replay the active log on first use after restarting, even if its events
    // are already indexed. Never import injuries from an archived log.
    let saved = saved.filter(|_| !current || injuries.session == session.started);
    if saved
        .as_ref()
        .is_some_and(|(len, modified_at, started, _)| {
            *len == size && *modified_at == modified && *started == session.started
        })
    {
        return Ok((session, None));
    }
    let header = file.fill_buf()?;
    let Some(mode) = source::classify(&header[..header.len().min(64 * 1024)]) else {
        return Ok((Session::default(), None));
    };
    if mode.channel() != source.channel {
        // Older versions trusted the folder. Quarantine previously indexed
        // foreign rows without erasing any historical data.
        db.execute(
            "INSERT OR IGNORE INTO excluded_sessions(session)
             SELECT ?1 WHERE EXISTS (SELECT 1 FROM events WHERE session=?1)",
            [&session.started],
        )?;
        return Ok((Session::default(), None));
    }
    let mut resumed = false;
    if let Some((old_size, _, first, offset)) = saved {
        if growing && first == session.started && size > old_size && offset <= size {
            let mut handle = file.into_inner().into_inner();
            handle.seek(SeekFrom::Start(offset))?;
            file = BufReader::with_capacity(128 * 1024, handle.take(size - offset));
            cursor = offset;
            resumed = true;
        }
    }
    if current && !resumed {
        injuries.session.clone_from(&session.started);
        injuries.tiers = [0; 6];
    }
    let tx = db.transaction()?;
    if mode == Mode::Hotfix {
        tx.execute(
            "INSERT OR IGNORE INTO hotfix_sessions(session) VALUES(?1)",
            [&session.started],
        )?;
    }
    let mut accepted = None;
    {
        let mut save = tx.prepare_cached(
            "INSERT OR IGNORE INTO events(at,session,build,kind,mission,title)
                    VALUES(?1,?2,?3,?4,lower(?5),?6)",
        )?;
        let mut notices = activity::Reader::default();
        loop {
            line.clear();
            let n = file.read_until(b'\n', &mut line)?;
            if n == 0 || (growing && !line.ends_with(b"\n")) {
                // A notification can be split across writes, even after a newline.
                if growing {
                    if let Some(start) = notices.pending_offset() {
                        cursor = start;
                    }
                }
                break;
            }
            cursor += n as u64;
            if let Some((at, kind, title)) = notices.read(&line, cursor - n as u64) {
                save.execute(params![at, session.started, session.build, kind, "", title])?;
                continue;
            }
            let Some(payload) = line.get(26..).and_then(|s| s.strip_prefix(b" [Notice] <")) else {
                continue;
            };
            if payload.starts_with(b"SHUDEvent_OnNotification>")
                || current
                    && (payload.starts_with(b"MED BED HEAL>")
                        || payload.starts_with(b"[EASpawn] ScheduleRespawn>")
                        || payload.starts_with(b"Join PU>"))
            {
                if let Ok(msg) = std::str::from_utf8(&line[36..]) {
                    if let (Some(at), Some((station, count))) = (stamp(&line), completed(msg)) {
                        tx.execute(
                            "INSERT OR IGNORE INTO refinery_done VALUES (?,?,?)",
                            params![at, station, count],
                        )?;
                        save.execute(params![
                            at,
                            session.started,
                            session.build,
                            "refinery",
                            "",
                            station
                        ])?;
                        continue;
                    }
                    if current {
                        injuries.observe(msg)
                    }
                }
            }
            if !matches!(payload.first(), Some(b'S' | b'E' | b'C' | b'M')) {
                continue;
            }
            let Some(item) = std::str::from_utf8(&line[36..]).ok().and_then(parse) else {
                continue;
            };
            if let Some(at) = stamp(&line) {
                let inserted = save.execute(params![
                    at,
                    session.started,
                    session.build,
                    item.kind,
                    item.mission,
                    item.title
                ])?;
                // Only newly appended notices in the running Game.log can open a view.
                // Initial scans, rotations, duplicate lines and archives stay silent.
                if current && resumed && inserted == 1 && item.kind == "accepted" {
                    accepted = Some(tx.last_insert_rowid());
                }
            }
        }
    }
    tx.execute(
        "INSERT OR REPLACE INTO files VALUES(?1,?2,?3,?4,?5)",
        params![key, size, modified, session.started, cursor],
    )?;
    tx.commit()?;
    Ok((session, accepted))
}

#[derive(Default, Clone)]
struct State {
    ready: bool,
    scanning: bool,
    missing: bool,
    partial: bool,
    failed: bool,
    current: Session,
    accepted_seq: i64,
    injuries: [u8; 6],
}
struct Log {
    state: Arc<Mutex<State>>,
    tx: SyncSender<Change>,
}
struct Change {
    when: f64,
    location: Option<String>,
    delta: Option<i64>,
}
fn worker(channel: Channel) -> &'static Log {
    static PTU: OnceLock<Log> = OnceLock::new();
    static LIVE: OnceLock<Log> = OnceLock::new();
    let cell = if channel == Channel::Ptu { &PTU } else { &LIVE };
    cell.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel(256);
        let state = Arc::new(Mutex::new(State {
            scanning: true,
            ..Default::default()
        }));
        let shared = Arc::clone(&state);
        std::thread::spawn(move || {
            if run(channel, &shared, rx).is_err() {
                shared.lock().unwrap().failed = true
            }
        });
        Log { state, tx }
    })
}
// A sequence marker is shared with the panel, so polling a snapshot never
// consumes an event or reads SQLite. The event itself stays in the Journal.
pub fn accepted_seq(ch: Channel, build: &str) -> Option<i64> {
    if ch != Channel::Live || !crate::startup::opens_contracts() || build.is_empty() {
        return None;
    }
    let state = worker(ch).state.lock().ok()?;
    (state.ready && !state.failed && !state.missing && state.current.build == build)
        .then_some(state.accepted_seq)
}

pub fn injury_tiers(ch: Channel, build: &str) -> Option<[u8; 6]> {
    let state = worker(ch).state.lock().ok()?;
    (state.ready
        && !state.failed
        && !state.missing
        && !build.is_empty()
        && state.current.build == build)
        .then_some(state.injuries)
}
fn backups(root: &Path) -> std::io::Result<Vec<((SystemTime, u64), PathBuf)>> {
    let dir = root.join("logbackups");
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.starts_with("game") && name.ends_with(".log") && entry.file_type()?.is_file() {
            let meta = entry.metadata()?;
            files.push(((meta.modified()?, meta.len()), entry.path()))
        }
    }
    files.sort_unstable_by_key(|file| std::cmp::Reverse(file.0));
    Ok(files)
}
const FOLDERS: [&str; 3] = ["LIVE", "HOTFIX", "PTU"];

fn library_root(ch: Channel) -> Option<PathBuf> {
    let other = if ch == Channel::Live {
        Channel::Ptu
    } else {
        Channel::Live
    };
    [ch, other].into_iter().find_map(|c| {
        let (dir, build) = catalog::active(c)?;
        let install = crate::outfit::installation(&dir, c, &build).ok()?;
        Some(install.parent()?.to_owned())
    })
}

fn record(db: &Connection, s: &Session, c: Change) -> rusqlite::Result<()> {
    if s.started.is_empty() {
        return Ok(());
    }
    let mut insert = db.prepare_cached(
        "INSERT OR IGNORE INTO events(at,session,build,kind,mission,title,delta)
        VALUES(strftime('%Y-%m-%dT%H:%M:%fZ',?1,'unixepoch'),?2,?3,?4,'',?5,?6)",
    )?;
    if let Some(place) = c.location {
        insert.execute(params![
            c.when,
            s.started,
            s.build,
            "travel",
            place,
            None::<i64>
        ])?;
    }
    if let Some(delta) = c.delta {
        insert.execute(params![c.when, s.started, s.build, "wallet", "", delta])?;
    }
    Ok(())
}
fn run(ch: Channel, state: &Mutex<State>, rx: mpsc::Receiver<Change>) -> ResultBox<()> {
    let mut db = open(&directory(ch).ok_or("Missing directory")?, ch)?;
    let mut last = None;
    let mut last_scan = None::<Instant>;
    let mut injuries = crate::injuries::Injuries::default();
    let mut last_logs = Vec::new();
    let mut archive_errors = false;
    let mut checked = std::collections::HashMap::new();
    loop {
        let running = crate::live::journal_install(ch);
        let root = running
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_owned))
            .or_else(|| library_root(ch));
        let active = running
            .as_ref()
            .and_then(|p| p.file_name()?.to_str())
            .unwrap_or(ch.name());
        let mut current = Session::default();
        let mut accepted = None;
        let mut logs = Vec::new();
        let mut log_error = false;
        let mut folders = Vec::new();
        if let Some(root) = root {
            for folder in FOLDERS {
                let dir = root.join(folder);
                if !dir.is_dir() {
                    continue;
                }
                let source = Source::new(ch, folder);
                let path = dir.join("Game.log");
                folders.push((source, dir));
                if !path.is_file() {
                    continue;
                }
                let role = if folder.eq_ignore_ascii_case(active) {
                    Role::Active
                } else {
                    Role::Secondary
                };
                match read_log(&mut db, &path, source, role, &mut injuries) {
                    Ok((session, seq)) => {
                        logs.push((path, session.started.clone()));
                        if role == Role::Active {
                            current = session;
                            accepted = seq;
                        }
                    }
                    Err(_) => log_error = true,
                }
            }
        }
        let rotated = logs != last_logs;
        last_logs = logs;
        let change = last.as_ref() != Some(&current);
        if change {
            last = Some(current.clone())
        }
        let scan =
            change || rotated || last_scan.is_none_or(|t| t.elapsed() > Duration::from_secs(300));
        {
            let mut s = state.lock().unwrap();
            if change {
                s.accepted_seq = 0;
            }
            if let Some(seq) = accepted {
                s.accepted_seq = seq;
            }
            s.current = current.clone();
            s.injuries = injuries.tiers;
            s.missing = current.started.is_empty();
            s.ready = true;
            s.scanning = scan;
            s.partial = archive_errors || log_error;
        }
        if scan {
            archive_errors = false;
            // Duplicated libraries can contain hundreds of foreign backups.
            // Avoid reopening unchanged headers on each five-minute pass.
            let mut next_checked = std::collections::HashMap::new();
            for (source, dir) in folders {
                let Ok(paths) = backups(&dir) else {
                    archive_errors = true;
                    continue;
                };
                for (stamp, path) in paths {
                    if checked.get(&path) != Some(&stamp)
                        && read_log(&mut db, &path, source, Role::Archive, &mut injuries).is_err()
                    {
                        archive_errors = true;
                    } else {
                        next_checked.insert(path, stamp);
                    }
                    for c in rx.try_iter() {
                        record(&db, &current, c)?
                    }
                }
            }
            checked = next_checked;
            last_scan = Some(Instant::now());
            let mut s = state.lock().unwrap();
            s.scanning = false;
            s.partial = archive_errors || log_error;
        }
        let watch = ch == Channel::Live && crate::startup::opens_contracts();
        let next = Instant::now() + Duration::from_secs(if watch { 1 } else { 3 });
        while let Ok(c) = rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            record(&db, &current, c)?;
            if Instant::now() >= next {
                break;
            }
        }
    }
}

// Never store an absolute balance or compare frames across reconnects or players.
pub(crate) fn observe(
    ch: Channel,
    previous: Option<&sc_telemetry_proto::v1::TelemetryStreamResponse>,
    next: &sc_telemetry_proto::v1::TelemetryStreamResponse,
) {
    use crate::controls;
    fn place(s: &sc_telemetry_proto::v1::ActorState) -> Option<&str> {
        let path = &s.location.as_ref()?.hierarchy;
        path.last()
            .filter(|_| path.len() > 1)
            .map(|p| p.display_name.trim())
            .filter(|p| !p.is_empty() && p.len() <= 256)
    }
    if !controls::active(next) {
        return;
    }
    let Some(new) = next.actor.as_ref().and_then(|a| a.state.as_ref()) else {
        return;
    };
    let Some(old) = previous
        .filter(|f| controls::active(f))
        .and_then(|f| f.actor.as_ref()?.state.as_ref())
        .filter(|s| !s.player_name.is_empty() && s.player_name == new.player_name)
    else {
        return;
    };
    let location = place(new)
        .filter(|p| Some(*p) != place(old))
        .map(str::to_owned);
    let delta = new
        .uec_balance
        .checked_sub(old.uec_balance)
        .filter(|d| *d != 0 && old.uec_balance >= 0 && new.uec_balance >= 0);
    if location.is_none() && delta.is_none() {
        return;
    }
    let when = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64();
    let _ = worker(ch).tx.try_send(Change {
        when,
        location,
        delta,
    });
}

#[derive(Serialize)]
struct Event {
    seq: i64,
    at: String,
    session: String,
    build: String,
    kind: String,
    mission: String,
    title: String,
    delta: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    order_count: Option<usize>,
}
#[derive(Serialize)]
pub struct History {
    current: String,
    scanning: bool,
    missing: bool,
    partial: bool,
    events: Vec<Event>,
    hotfix_sessions: Vec<String>,
    excluded_sessions: Vec<String>,
}
fn history(ch: Channel, after: i64) -> ResultBox<History> {
    let s = worker(ch).state.lock().unwrap().clone();
    if s.failed {
        return Err("Journal unavailable".into());
    }
    let mut out = History {
        current: s.current.started,
        scanning: s.scanning,
        missing: s.missing,
        partial: s.partial,
        events: vec![],
        hotfix_sessions: vec![],
        excluded_sessions: vec![],
    };
    if !s.ready {
        return Ok(out);
    }
    let db = Connection::open_with_flags(
        directory(ch)
            .ok_or("Missing directory")?
            .join(format!("{}.sqlite", ch.name())),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    // Session tags may arrive after previously indexed rows during backfill.
    // Report them separately so those rows update even with no new event IDs.
    if ch == Channel::Live {
        out.hotfix_sessions = db
            .prepare("SELECT session FROM hotfix_sessions")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
    }
    out.excluded_sessions = db
        .prepare("SELECT session FROM excluded_sessions")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    out.events=db.prepare("SELECT e.seq,e.at,e.session,e.build,e.kind,e.mission,e.title,e.delta,d.n
        FROM events e LEFT JOIN refinery_done d ON e.kind='refinery' AND d.at=e.at AND d.station=e.title
        WHERE e.seq>?1 AND e.session NOT IN (SELECT session FROM excluded_sessions) ORDER BY e.seq")?
        .query_map([after],|r|Ok(Event{seq:r.get(0)?,at:r.get(1)?,session:r.get(2)?,build:r.get(3)?,
            kind:r.get(4)?,mission:r.get(5)?,title:r.get(6)?,delta:r.get(7)?,order_count:r.get(8)?}))?.collect::<rusqlite::Result<_>>()?;
    Ok(out)
}

#[tauri::command]
pub async fn journal(channel: Channel, after: i64) -> Result<History, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        history(channel, after).map_err(|_| "Cannot read local journal")
    })
    .await
    .map_err(|_| "Journal lookup interrupted")?
}

fn completed(msg: &str) -> Option<(&str, usize)> {
    let text = msg
        .strip_prefix("<SHUDEvent_OnNotification> Added notification \"")?
        .split_once("\" [")?
        .0;
    let (n, place) = if let Some(place) =
        text.strip_prefix("A Refinery Work Order has been Completed at ")
    {
        (1, place)
    } else {
        let (number, place) = text.split_once(" Refinery Work Orders have been Completed at ")?;
        (number.parse().ok()?, place)
    };
    let station = place.trim().trim_end_matches(':').trim();
    (n > 0 && !station.is_empty() && station.len() <= 128).then_some((station, n))
}

#[tauri::command]
pub async fn refinery_events(
    channel: Channel,
) -> Result<Vec<(String, String, usize)>, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        worker(channel);
        let file = directory(channel)
            .ok_or("Missing directory")?
            .join(format!("{}.sqlite", channel.name()));
        let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "Journal not ready")?;
        let mut stmt = db
            .prepare("SELECT at,station,n FROM refinery_done ORDER BY at DESC LIMIT 50")
            .map_err(|_| "Journal not ready")?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|_| "Journal unavailable")?;
        rows.collect::<rusqlite::Result<_>>()
            .map_err(|_| "Cannot read refinery events")
    })
    .await
    .map_err(|_| "Journal lookup interrupted")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refinery_notifications() {
        let msg = "<SHUDEvent_OnNotification> Added notification \"A Refinery Work Order has been Completed at Levski: \" [3] to queue.";
        assert_eq!(completed(msg), Some(("Levski", 1)));
        assert_eq!(
            completed(&msg.replace("A Refinery Work Order has", "3 Refinery Work Orders have")),
            Some(("Levski", 3))
        );
        assert_eq!(
            completed(&msg.replace("Added notification", "UpdateNotificationItem")),
            None
        );
    }
    use std::io::Write;
    fn import_hotfix(db: &mut Connection, path: &Path, growing: bool) -> ResultBox<Session> {
        read_log(
            db,
            path,
            Source::new(Channel::Live, "HOTFIX"),
            if growing {
                Role::Secondary
            } else {
                Role::Archive
            },
            &mut Default::default(),
        )
        .map(|r| r.0)
    }

    #[test]
    fn moved_logs_follow_the_original_environment_in_all_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("Game.log");
        for channel in [Channel::Ptu, Channel::Live] {
            let mut db = open(tmp.path(), channel).unwrap();
            for folder in FOLDERS {
                for (env, plan, at) in [
                    ("ptu", "Test", "<2026-01-02T03:04:05.001Z>"),
                    ("pub", "Real", "<2026-01-02T03:05:06.001Z>"),
                ] {
                    fs::write(&path,format!("{at} Build(1)\n{at} [Notice] <Init> Process sc-client started (Local: id. Env: {env}-sc-alpha-1).\n{at} Branch: sc-alpha-4.8.0\n{at} [Notice] <SHUDEvent_OnNotification> Added notification \"Received Blueprint: {plan}\" [3] to queue.\n")).unwrap();
                    let session = read_log(
                        &mut db,
                        &path,
                        Source::new(channel, folder),
                        Role::Secondary,
                        &mut Default::default(),
                    )
                    .unwrap()
                    .0;
                    assert_eq!(
                        !session.started.is_empty(),
                        (channel == Channel::Ptu) == (env == "ptu")
                    );
                }
            }
            assert_eq!(
                db.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, usize>(0))
                    .unwrap(),
                1
            );
            let name: String = db
                .query_row("SELECT title FROM events", [], |r| r.get(0))
                .unwrap();
            assert_eq!(
                name,
                if channel == Channel::Ptu {
                    "Test"
                } else {
                    "Real"
                }
            );
        }
    }

    #[test]
    fn hotfix_cursors_are_independent_and_receipts_survive_rotation_once() {
        let tmp = tempfile::tempdir().unwrap();
        let live = tmp.path().join("LIVE");
        let hotfix = tmp.path().join("HOTFIX");
        fs::create_dir_all(&live).unwrap();
        fs::create_dir_all(&hotfix).unwrap();
        let mut db = open(tmp.path(), Channel::Live).unwrap();
        let primary = live.join("Game.log");
        let extra = hotfix.join("Game.log");
        let at = "<2026-01-02T03:04:05.001Z>";
        let hud = "[Notice] <SHUDEvent_OnNotification> Added notification";
        fs::write(&primary, format!("{at} Build(1)\n{at} Executable: D:\\SC\\LIVE\\Bin64\\StarCitizen.exe\n{at} Branch: sc-alpha-4.8.0\n{at} {hud} \"Received Blueprint: One\" [2] to queue.\n")).unwrap();
        import(&mut db, &primary, true).unwrap();
        let later = "<2026-01-02T13:04:05.001Z>";
        let mut file = File::create(&extra).unwrap();
        writeln!(file,"{later} Build(2)\n{later} Executable: D:\\SC\\HOTFIX\\Bin64\\StarCitizen.exe\n{later} Branch: sc-alpha-4.8.0-hotfix").unwrap();
        write!(
            file,
            "{later} {hud} \"Received Blueprint: Two\" [2] to queue."
        )
        .unwrap();
        let session = import_hotfix(&mut db, &extra, true).unwrap();
        let receipts = |db: &Connection| {
            db.query_row(
                "SELECT count(*) FROM events WHERE kind='blueprint'",
                [],
                |r| r.get::<_, usize>(0),
            )
            .unwrap()
        };
        assert_eq!(receipts(&db), 1);
        writeln!(
            file,
            "\n{later} {hud} \"Contract Accepted: Test\" [3] to queue. MissionId: [{ID}]"
        )
        .unwrap();
        let mut health = crate::injuries::Injuries::default();
        health.session = "live".into();
        let (updated, opened) = read_log(
            &mut db,
            &extra,
            Source::new(Channel::Live, "HOTFIX"),
            Role::Secondary,
            &mut health,
        )
        .unwrap();
        assert_eq!(session, updated);
        assert_eq!(opened, None);
        assert_eq!(health.session, "live");
        assert_eq!(import_hotfix(&mut db, &extra, true).unwrap(), session);
        assert_eq!(receipts(&db), 2);
        assert_eq!(
            db.query_row("SELECT count(*) FROM files", [], |r| r.get::<_, usize>(0))
                .unwrap(),
            2
        );
        let backup = hotfix.join("Game Build(2).log");
        fs::copy(&extra, &backup).unwrap();
        import_hotfix(&mut db, &backup, false).unwrap();
        import_hotfix(&mut db, &backup, false).unwrap();
        assert_eq!(receipts(&db), 2);
        assert_eq!(
            db.query_row("SELECT session FROM hotfix_sessions", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            session.started
        );
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM events WHERE kind='accepted'",
                [],
                |r| r.get::<_, usize>(0)
            )
            .unwrap(),
            1
        );
    }

    #[test]
    fn previously_indexed_live_hotfix_build_gets_a_label_without_duplicate_receipts() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("Game Build(1234).log");
        let at = "<2026-01-02T03:04:05.001Z>";
        fs::write(&path, format!("{at} Build(1234)\n{at} Executable: D:\\SC\\LIVE\\Bin64\\StarCitizen.exe\n{at} Branch: sc-alpha-4.10.0-hotfix\r\n{at} [Notice] <SHUDEvent_OnNotification> Added notification \"Received Blueprint: Sample\" [2] to queue.\r\n")).unwrap();
        let mut db = open(tmp.path(), Channel::Live).unwrap();
        import(&mut db, &path, false).unwrap();
        db.execute_batch("DELETE FROM hotfix_sessions; PRAGMA user_version=2;")
            .unwrap();
        drop(db);
        let mut db = open(tmp.path(), Channel::Live).unwrap();
        import(&mut db, &path, false).unwrap();
        assert_eq!(db.query_row("SELECT count(*) FROM events JOIN hotfix_sessions USING(session) WHERE title='Sample'", [], |r|r.get::<_,usize>(0)).unwrap(),1);
    }

    #[test]
    fn channel_cleanup_preserves_member_and_party_events() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(tmp.path(), Channel::Live).unwrap();
        let kinds = [
            "channel_joined",
            "channel_left",
            "channel_member_joined",
            "channel_member_left",
            "member_left",
            "party_left",
        ];
        for kind in kinds {
            db.execute(
                "INSERT INTO events(at,session,build,kind,mission,title)
                 VALUES('2026-01-01T10:00:00.000Z','s','1',?1,'','Crew')",
                [kind],
            )
            .unwrap();
        }
        db.pragma_update(None, "user_version", 1).unwrap();
        drop(db);
        let db = open(tmp.path(), Channel::Live).unwrap();
        let remaining = db
            .prepare("SELECT kind FROM events ORDER BY seq")
            .unwrap()
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(remaining, &kinds[2..]);
    }

    #[test]
    fn activity_reindexes_once_and_resumes_a_split_notice() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let path = dir.join("Game.log");
        let mut file = File::create(&path).unwrap();
        let hud =
            "<2026-01-01T10:00:01.000Z> [Notice] <SHUDEvent_OnNotification> Added notification";
        writeln!(file, "<2026-01-01T10:00:00.000Z> Build(1)\n<2026-01-01T10:00:00.000Z> Executable: D:\\SC\\LIVE\\Bin64\\StarCitizen.exe\n<2026-01-01T10:00:00.000Z> Branch: sc-alpha-4.8.0").unwrap();
        for label in [
            "Fined 20000 UEC",
            "Fined 20000 UEC",
            "Pilot committed Grievous Bodily Harm against you",
            "Pilot committed Homicide against you",
        ] {
            writeln!(file, "{hud} \"{label}: \" [1] to queue.").unwrap();
        }
        let mut db = open(dir, Channel::Live).unwrap();
        import(&mut db, &path, false).unwrap();
        // Simulate an older index with this file fully consumed and a wallet entry.
        db.execute_batch(
            "DELETE FROM events;
            INSERT INTO events VALUES(1,'2026-01-01T10:00:00.000Z','s','1','wallet','','',50);
            PRAGMA user_version=0;",
        )
        .unwrap();
        drop(db);
        let mut db = open(dir, Channel::Live).unwrap();
        import(&mut db, &path, false).unwrap();
        drop(db);
        let mut db = open(dir, Channel::Live).unwrap();
        let cursor: u64 = db
            .query_row("SELECT cursor FROM files", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cursor, file.metadata().unwrap().len());
        let mut injuries = crate::injuries::Injuries::default();
        writeln!(file, "{hud} \"Party:").unwrap();
        assert_eq!(ingest(&mut db, &path, true, &mut injuries).unwrap().1, None);
        writeln!(
            file,
            "<2026-01-01T10:00:01.002Z> Pilot connected\" [2] to queue."
        )
        .unwrap();
        assert_eq!(ingest(&mut db, &path, true, &mut injuries).unwrap().1, None);
        let counts: (i64, i64, i64) = db
            .query_row(
                "SELECT count(*),sum(delta),sum(kind='party_online' AND title='Pilot'
              AND at='2026-01-01T10:00:01.000Z') FROM events",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(counts, (5, 50, 1));
    }

    const ID: &str = "11111111-2222-3333-4444-555555555555";
    const DEF: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
    #[test]
    fn exact_markers_and_notifications() {
        let marker=format!("<CLocalMissionPhaseMarker::CreateMarker> Creating objective marker: missionId [{ID}], contract [Internal], contractDefinitionId[{DEF}], ...");
        let notification=format!("<SHUDEvent_OnNotification> Added notification \"Contract Accepted:  Find: \\\"Test\\\": \" [1] to queue. MissionId: [{ID}]");
        let item = parse(&notification).unwrap();
        assert_eq!(
            (item.kind, item.mission, item.title),
            ("accepted", ID, "Find: \\\"Test\\\"")
        );
        assert_eq!(
            parse(&marker),
            Some(Line {
                kind: "definition",
                mission: ID,
                title: DEF
            })
        );
        assert!(parse(&notification.replace("Accepted", "Shared")).is_none());
        assert!(parse(&notification.replace(ID, "")).is_none());
        assert!(parse(&marker.replace("contractDefinitionId", "ContractId")).is_none());
        assert!(parse(&format!(
            "<ObjectiveComplete> mission_id {ID} - state MISSION_OBJECTIVE_STATE_COMPLETED"
        ))
        .is_none());
        assert_eq!(
            parse(&format!(
                "<EndMission> MissionId[{ID}] CompletionType[Abandon]"
            ))
            .unwrap()
            .kind,
            "abandoned"
        );
        assert_eq!(
            parse(&format!(
                "<MissionEnded> mission_id {ID} - mission_state MISSION_STATE_FAILED"
            ))
            .unwrap()
            .kind,
            "failed"
        );
    }
    #[test]
    fn incremental_and_rotated() {
        let dir = std::env::temp_dir().join(format!(
            "scfc-journal-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let mut db = open(&dir, Channel::Ptu).unwrap();
        let path = dir.join("Game.log");
        let mut file = File::create(&path).unwrap();
        writeln!(
            file,
            "<2026-01-01T10:00:00.000Z> BackupNameAttachment=\" Build(1234) ...\"\n<2026-01-01T10:00:00.000Z> Executable: D:\\SC\\LIVE\\Bin64\\StarCitizen.exe\n<2026-01-01T10:00:00.000Z> Branch: sc-alpha-4.8.0"
        )
        .unwrap();
        write!(file,"<2026-01-01T10:00:01.123Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Contract Accepted:  Sample: \" [1] to queue. MissionId: [{ID}]").unwrap();
        let count = |db: &Connection| {
            db.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, usize>(0))
                .unwrap()
        };
        let mut injuries = crate::injuries::Injuries::default();
        let (s, first) = ingest(&mut db, &path, true, &mut injuries).unwrap();
        assert_eq!(first, None);
        assert_eq!(s.build, "1234");
        assert_eq!(count(&db), 0);
        writeln!(file).unwrap();
        writeln!(file,"<2026-01-01T10:01:00.500Z> [Notice] <EndMission> MissionId[{ID}] CompletionType[Complete]").unwrap();
        for _ in 0..2 {
            writeln!(file,"<2026-01-01T10:01:01.500Z> [Notice] <SHUDEvent_OnNotification> Added notification \"A Refinery Work Order has been Completed at Levski: \" [3] to queue.").unwrap();
        }
        drop(file);
        let (_, accepted) = ingest(&mut db, &path, true, &mut injuries).unwrap();
        assert_eq!(accepted, Some(1));
        let complete: i64 = db
            .query_row(
                "SELECT SUM(n) FROM refinery_done WHERE station='Levski'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(complete, 1);
        let (_, unchanged) = ingest(&mut db, &path, true, &mut injuries).unwrap();
        assert_eq!(unchanged, None);
        let mut restarted = crate::injuries::Injuries::default();
        assert_eq!(
            ingest(&mut db, &path, true, &mut restarted).unwrap().1,
            None
        );
        let archive = dir.join("Game Build(1234).log");
        fs::copy(&path, &archive).unwrap();
        import(&mut db, &archive, false).unwrap();
        import(&mut db, &archive, false).unwrap();
        assert_eq!(count(&db), 3);
        let rows = |db: &Connection| {
            db.query_row(
            "SELECT count(*) FROM events e JOIN refinery_done d ON d.at=e.at AND d.station=e.title
             WHERE e.kind='refinery' AND e.mission='' AND e.delta IS NULL AND e.session=? AND d.n=1",
            [&s.started], |r|r.get::<_,usize>(0)).unwrap()
        };
        assert_eq!(rows(&db), 1);
        // A restart backfills old recorded notices without creating duplicates.
        db.execute("DELETE FROM events WHERE kind='refinery'", [])
            .unwrap();
        drop(db);
        let mut db = open(&dir, Channel::Ptu).unwrap();
        assert_eq!(rows(&db), 1);
        let other = dir.join("Game Older.log");
        fs::write(&other,"<2025-12-01T10:00:00.000Z> Build(1234)\n<2025-12-01T10:00:00.000Z> Executable: D:\\SC\\LIVE\\Bin64\\StarCitizen.exe\n<2025-12-01T10:00:00.000Z> Branch: sc-alpha-4.8.0\n<2025-12-01T10:01:00.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \"3 Refinery Work Orders have been Completed at Levski: \" [3] to queue.\n").unwrap();
        import(&mut db, &other, false).unwrap();
        import(&mut db, &other, false).unwrap();
        assert_eq!(count(&db), 4);
        assert_eq!(
            db.query_row(
                "SELECT n FROM refinery_done WHERE at LIKE '2025-%'",
                [],
                |r| r.get::<_, usize>(0)
            )
            .unwrap(),
            3
        );
        record(
            &db,
            &s,
            Change {
                when: 1767261660.8,
                location: None,
                delta: Some(50),
            },
        )
        .unwrap();
        assert_eq!(count(&db), 5);
        assert_eq!(count(&open(&dir, Channel::Live).unwrap()), 0);
        drop(db);
        fs::remove_dir_all(&dir).unwrap()
    }
}
