use crate::{
    catalog::{self, Channel},
    controls::{self, Available, Control},
    windows_host::{self as host, Game},
    wire,
};
use sc_telemetry_client::{service_client, Bearer, Link as Client, Passphrase};
use sc_telemetry_proto::v1::{
    ListTriggerableActionsRequest, TelemetryStreamRequest, TelemetryStreamResponse as Frame,
    TriggerGameActionRequest,
};
use serde::Serialize;
use std::{
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tokio::time::{sleep, timeout};
use tonic::{
    transport::{Channel as Conn, Endpoint},
    Status,
};
const MAX_AGE: Duration = Duration::from_millis(1100);
const COOLDOWN: Duration = Duration::from_millis(440);
fn client(conn: Conn, key: &str) -> Result<Client, Status> {
    let secret = Passphrase::parse(key)
        .ok()
        .flatten()
        .ok_or_else(|| Status::unauthenticated("invalid"))?;
    Ok(Client::new(conn, Bearer::new(Some(&secret))))
}
async fn actions(c: &Client) -> Result<Available, Status> {
    let res = service_client(c)
        .list_triggerable_actions(ListTriggerableActionsRequest {})
        .await?;
    Ok(res
        .into_inner()
        .actions
        .into_iter()
        .map(|a| a.action_name)
        .collect())
}
// Only retry the read-only discovery RPC. Never put a gameplay request here.
async fn available_actions(c: &Client, initial_delay: Duration) -> Result<Available, &'static str> {
    let mut pause = initial_delay;
    loop {
        match timeout(Duration::from_secs(2), actions(c)).await {
            Ok(Ok(list)) if !list.is_empty() => return Ok(list),
            Ok(Err(e)) if e.code() == tonic::Code::Unauthenticated => {
                return Err("Check passphrase")
            }
            _ => {}
        }
        sleep(pause).await;
        pause = (pause * 2).min(Duration::from_secs(30));
    }
}
fn needs_discovery(previous: Option<&Frame>, frame: &Frame) -> bool {
    if !controls::active(frame) {
        return false;
    }
    let Some(old) = previous else { return true };
    let (a, b, c, _) = controls::seat(old);
    let (d, e, f, _) = controls::seat(frame);
    (a, b, c) != (d, e, f) || old.game.as_ref().is_none_or(|g| g.state != 3)
}
async fn frames(c: &Client) -> Result<tonic::Streaming<Frame>, Status> {
    Ok(service_client(c)
        .telemetry_stream(TelemetryStreamRequest {})
        .await?
        .into_inner())
}
async fn send(c: &Client, name: &str) -> Result<(), &'static str> {
    // Local confirmation is a UI guard, never a repeated action or a remote hold.
    let req = TriggerGameActionRequest {
        action_name: name.to_owned(),
        hold_ms: None,
    };
    let status = service_client(c)
        .trigger_game_action(req)
        .await
        .map_err(error)?
        .into_inner()
        .status;
    match status {
        1 => Ok(()),
        2 => Err("Unknown command"),
        3 => Err("Unavailable in this mode"),
        4 => Err("Rate limited"),
        6 => Err("Hold unsupported"),
        7 => Err("Action blocked by game"),
        _ => Err("Game declined the command"),
    }
}
fn error(e: Status) -> &'static str {
    match e.code() {
        tonic::Code::Unauthenticated | tonic::Code::PermissionDenied => "Check passphrase",
        tonic::Code::Unimplemented => "Unsupported game version",
        _ => "Telemetry unavailable",
    }
}

struct Sample {
    when: Instant,
    seated: Instant,
    systems_seen_on: bool,
    frame: Frame,
}
struct Holding {
    when: Instant,
    action: &'static str,
    token: u64,
    focus: bool,
}
#[derive(Default)]
struct Link {
    game: Option<Game>,
    status: &'static str,
    sample: Option<Sample>,
    missions: crate::mission::Tracker,
    controls: Available,
    connection: Option<Client>,
    last: Option<Instant>,
    rev: u64,
    context: u64,
    outfit_actor: String,
    outfit_epoch: u64,
    saved: [bool; 2],
    builds: [Option<String>; 2],
    holding: Option<Holding>,
    serial: u64,
    inflight: bool,
}
static LINK: std::sync::LazyLock<Mutex<Link>> = std::sync::LazyLock::new(|| {
    Mutex::new(Link {
        status: "Detecting game",
        ..Default::default()
    })
});
fn lock() -> MutexGuard<'static, Link> {
    LINK.lock().unwrap_or_else(|e| e.into_inner())
}
pub(crate) fn journal_install(channel: Channel) -> Option<std::path::PathBuf> {
    let link = lock();
    let game = link.game.as_ref()?;
    (game.channel == channel).then(|| game.root.clone())
}
// Do not block or re-enter the telemetry lock from a native window message.
pub(crate) fn game_foreground() -> Option<bool> {
    let pid = LINK.try_lock().ok()?.game.as_ref().map(|g| g.pid);
    Some(pid.is_some_and(host::foreground))
}
pub(crate) fn scan_context(mining: bool) -> Option<(Game, String)> {
    let link = lock();
    let game = link.game.as_ref()?;
    if !host::foreground(game.pid) {
        return None;
    }
    let class = if mining {
        let frame = link.latest()?;
        if !controls::active(frame) || frame.actor.as_ref()?.state.as_ref()?.locomotion != 3 {
            return None;
        }
        let vehicle = frame.vehicle.as_ref()?.state.as_ref()?;
        if vehicle.r#type != 1 || vehicle.class_name.is_empty() {
            return None;
        }
        vehicle.class_name.clone()
    } else {
        String::new()
    };
    Some((game.clone(), class))
}
impl Link {
    fn clear(&mut self, reason: &'static str) {
        self.status = reason;
        self.sample = None;
        self.outfit_actor.clear();
        self.outfit_epoch += 1;
        self.missions = Default::default();
        self.connection = None;
        self.controls.clear();
        self.context += 1;
        self.holding = None;
        self.inflight = false;
    }
    fn latest(&self) -> Option<&Frame> {
        self.sample
            .as_ref()
            .filter(|s| s.when.elapsed() < MAX_AGE)
            .map(|s| &s.frame)
    }
    fn receive(&mut self, frame: Frame) -> bool {
        if let Some(old) = &self.sample {
            if let (Some(a), Some(b)) = (&old.frame.header, &frame.header) {
                if b.sequence <= a.sequence {
                    return false;
                }
            }
        }
        let changed = self.latest().is_none_or(|old| {
            controls::seat(old) != controls::seat(&frame)
                || controls::active(old) != controls::active(&frame)
        });
        if changed {
            self.context += 1;
            self.holding = None
        }
        let actor = frame.actor.as_ref().and_then(|a| a.state.as_ref());
        if self
            .sample
            .as_ref()
            .and_then(|s| s.frame.actor.as_ref()?.state.as_ref())
            .map(|s| &s.player_name)
            != actor.map(|s| &s.player_name)
        {
            self.missions = Default::default();
        }
        // Some frames lack an actor while leaving a seat. Keep the last known
        // owner for this connection until a different player identifies.
        if let Some(name) = actor
            .map(|a| a.player_name.as_str())
            .filter(|name| !name.is_empty())
        {
            if self.outfit_actor != name {
                self.outfit_actor = name.to_owned();
                self.outfit_epoch += 1;
            }
        }
        if let Some(game) = &self.game {
            crate::journal::observe(game.channel, self.latest(), &frame);
        }
        self.missions
            .receive(actor.and_then(|s| s.tracked_contract.as_ref()));
        let when = Instant::now();
        let same_seat = self.sample.as_ref().filter(|old| {
            let (r1, ship1, seat1, _) = controls::seat(&old.frame);
            let (r2, ship2, seat2, _) = controls::seat(&frame);
            when.duration_since(old.when) < MAX_AGE
                && (r1, ship1, seat1) == (r2, ship2, seat2)
                && old.frame.game.as_ref().is_some_and(|g| g.state == 3)
                && old
                    .frame
                    .vehicle
                    .as_ref()
                    .and_then(|v| v.state.as_ref())
                    .is_some_and(|s| s.power.is_some())
        });
        let seated = same_seat.map_or(when, |s| s.seated);
        // Keep this evidence only for a continuous occupation of this seat.
        let systems_seen_on = same_seat.is_some_and(|s| s.systems_seen_on)
            || frame
                .vehicle
                .as_ref()
                .and_then(|v| v.state.as_ref())
                .and_then(|s| s.power.as_ref())
                .is_some_and(|p| {
                    p.sensors || p.engines || p.weapons || p.shield_generators || p.shield_emitters
                });
        self.sample = Some(Sample {
            when,
            seated,
            systems_seen_on,
            frame,
        });
        self.status = "Connected";
        true
    }
    fn ready(&self) -> bool {
        !self.inflight
            && self.last.is_none_or(|t| t.elapsed() >= COOLDOWN)
            && self.latest().is_some_and(controls::active)
    }
    // A deliberate dashboard press can start with the game in either state.
    // Never carry a confirmation across a focus change or a stale frame.
    fn panel_ready(&mut self, focus: bool) -> bool {
        let ready = self.ready();
        if self.holding.as_ref().is_some_and(|h| {
            !ready || h.focus != focus || h.when.elapsed() >= Duration::from_secs(7)
        }) {
            self.holding = None;
        }
        ready
    }
    fn choices(&self) -> Vec<Control> {
        let Some(f) = self.latest() else {
            return Vec::new();
        };
        let mut items = controls::controls(f, &self.controls);
        // On a parked ship the generators and PWR indicator can both be nominal
        // before startup. Require independent off indicators and no powered systems.
        // Never allow a toggle or shutdown on this inferred state.
        if self.sample.as_ref().is_some_and(|s| !s.systems_seen_on)
            && f.vehicle
                .as_ref()
                .and_then(|v| v.state.as_ref())
                .is_some_and(|s| {
                    s.power.as_ref().is_some_and(|p| p.powerplants)
                        && s.flight
                            .as_ref()
                            .and_then(|f| f.state.as_ref())
                            .is_some_and(|state| state.is_landed)
                        && s.annunciators
                            .as_ref()
                            .is_some_and(|a| a.pwr == 1 && a.radr == 2 && a.thr == 2 && a.shld == 2)
                })
        {
            if let Some(power) = items.iter_mut().find(|c| c.label == "Power") {
                power.lit = false;
                power.state = "OFF";
                power.action = self
                    .controls
                    .contains("v_power_set_on")
                    .then_some("v_power_set_on");
                power.confirm_ms = 0;
            }
        }
        let mut items = crate::shortcuts::apply(f, Some(&self.controls), items);
        // Wait for a fresh seated frame before offering a shutdown. Time passing
        // alone cannot turn the very first reading into a confirmed ON state.
        if self
            .sample
            .as_ref()
            .is_some_and(|s| s.when.duration_since(s.seated) < Duration::from_millis(650))
        {
            if let Some(p) = items.iter_mut().find(|c| c.label == "Power" && c.lit) {
                p.lit = false;
                p.state = "—";
                p.action = None;
                p.confirm_ms = 0;
            }
        }
        items
    }
    fn resolve(&self, key: &Intent) -> Result<Control, &'static str> {
        if self.context != key.session || !self.ready() {
            return Err("Control unavailable");
        }
        self.choices()
            .into_iter()
            .find(|c| c.action == Some(&key.action) && c.label == key.label && c.state == key.state)
            .ok_or("State changed · Tap again")
    }
    fn arm(&mut self, key: &Intent) -> Result<u64, &'static str> {
        let c = self.resolve(key)?;
        if c.confirm_ms == 0 {
            return Err("No hold required");
        }
        self.serial += 1;
        self.holding = Some(Holding {
            when: Instant::now(),
            action: c.action.ok_or("Not available")?,
            token: self.serial,
            focus: key.focus,
        });
        Ok(self.serial)
    }
    fn release(&mut self, key: &Intent, token: Option<u64>) -> Result<&'static str, &'static str> {
        let c = self.resolve(key)?;
        let name = c.action.ok_or("Control unavailable")?;
        let hold = self.holding.take();
        if c.confirm_ms > 0 {
            let valid = hold.is_some_and(|h| {
                Some(h.token) == token
                    && h.action == name
                    && h.focus == key.focus
                    && (Duration::from_millis(c.confirm_ms)..Duration::from_secs(7))
                        .contains(&h.when.elapsed())
            });
            if !valid {
                return Err(if c.confirm_ms == 1000 {
                    "Hold for 1 second and release"
                } else {
                    "Hold for 2 seconds and release"
                });
            }
        } else if token.is_some() {
            return Err("State changed");
        }
        self.last = Some(Instant::now());
        self.inflight = true;
        Ok(name)
    }
}
// Match only the local actor. A player handle never leaves the Rust process.
pub(crate) fn log_actor(
    channel: Channel,
    allow_single: bool,
) -> Result<Option<String>, &'static str> {
    let state = lock();
    let Some(game) = &state.game else {
        return Ok(None);
    };
    if game.channel != channel {
        return Err("Channel changed");
    }
    let actor = state
        .latest()
        .and_then(|f| f.actor.as_ref()?.state.as_ref())
        .map(|s| s.player_name.clone())
        .filter(|s| !s.is_empty());
    if actor.is_none() && !allow_single {
        return Err("Waiting for player");
    }
    Ok(actor)
}

pub(crate) fn shortcuts_changed() {
    let mut x = lock();
    x.holding = None;
    x.context += 1;
}

pub fn retry() {
    let mut x = lock();
    x.rev += 1;
    x.clear("Checking connection")
}

#[derive(Serialize)]
pub struct View {
    hotfix: bool,
    injuries: Option<[u8; 6]>,
    language: &'static str,
    qwerty: bool,
    demo_mode: bool,
    accepted_seq: Option<i64>,
    shortcut_revision: u64,
    brief_revision: u64,
    outfit_epoch: u64,
    channel: Option<Channel>,
    game_build: Option<String>,
    status: &'static str,
    frame: Option<serde_json::Value>,
    contract: Option<crate::mission::Tracked>,
    age: Option<u128>,
    ready: bool,
    focus: bool,
    saved: [bool; 2],
    builds: [Option<String>; 2],
    session: u64,
    role: &'static str,
    controls: Vec<Control>,
    refreshing: bool,
}
#[tauri::command]
pub fn snapshot() -> View {
    let mut x = lock();
    let focus = x.game.as_ref().is_some_and(|v| host::foreground(v.pid));
    let ready = x.panel_ready(focus);
    let g = x.game.as_ref();
    View {
        language: crate::startup::locale(),
        qwerty: crate::startup::uses_qwerty(),
        demo_mode: crate::startup::demo_enabled(),
        accepted_seq: g
            .and_then(|game| crate::journal::accepted_seq(game.channel, game.build.as_deref()?)),
        shortcut_revision: crate::shortcuts::revision(),
        brief_revision: crate::maintenance::brief_revision(),
        outfit_epoch: x.outfit_epoch,
        channel: g.map(|v| v.channel),
        hotfix: g.is_some_and(|v| v.hotfix),
        game_build: g.and_then(|v| v.build.clone()),
        status: if x.sample.is_some() && x.latest().is_none() {
            "Signal lost"
        } else {
            x.status
        },
        injuries: g.and_then(|game| {
            x.latest()?.actor.as_ref()?.state.as_ref()?;
            crate::journal::injury_tiers(game.channel, game.build.as_deref()?)
        }),
        frame: x.latest().map(wire::display),
        contract: x.latest().and_then(|_| x.missions.snapshot()),
        age: x.sample.as_ref().map(|s| s.when.elapsed().as_millis()),
        ready,
        focus,
        saved: x.saved,
        builds: x.builds.clone(),
        session: x.context,
        controls: x.choices(),
        refreshing: x.controls.is_empty() && x.latest().is_some_and(controls::active),
        role: x.latest().map_or("Standby", controls::role),
    }
}

#[derive(serde::Deserialize)]
pub struct Intent {
    session: u64,
    focus: bool,
    label: String,
    state: String,
    action: String,
}
fn panel_game(window: &tauri::WebviewWindow) -> Result<Game, &'static str> {
    if window.label() != "main" {
        return Err("Panel only");
    }
    let current = host::detect()?.ok_or("Game closed")?;
    if !host::owns_endpoint(current.pid, 2942) {
        return Err("Endpoint unavailable");
    }
    Ok(current)
}
// Voice and the local API still require the game to be in the foreground.
fn foreground_game(window: &tauri::WebviewWindow) -> Result<Game, &'static str> {
    let current = panel_game(window)?;
    if !host::foreground(current.pid) {
        return Err("Game focus required");
    }
    Ok(current)
}
#[tauri::command]
pub fn begin_hold(window: tauri::WebviewWindow, key: Intent) -> Result<u64, &'static str> {
    let current = panel_game(&window)?;
    let mut x = lock();
    if x.game.as_ref() != Some(&current) || host::foreground(current.pid) != key.focus {
        return Err("Game changed");
    }
    x.arm(&key)
}
#[tauri::command]
pub async fn perform(
    window: tauri::WebviewWindow,
    key: Intent,
    token: Option<u64>,
) -> Result<(), &'static str> {
    let current = panel_game(&window)?;
    let (client, name, rev) = {
        let mut x = lock();
        if x.game.as_ref() != Some(&current) || host::foreground(current.pid) != key.focus {
            return Err("Game changed");
        }
        let client = x.connection.clone().ok_or("Offline")?;
        let name = x.release(&key, token)?;
        (client, name, x.rev)
    };
    let res = timeout(Duration::from_millis(1500), send(&client, name))
        .await
        .unwrap_or(Err("No confirmation"));
    let mut x = lock();
    if x.rev == rev {
        x.inflight = false
    }
    res
}
fn refresh() -> Result<Option<Game>, &'static str> {
    let detected = host::detect();
    if let Ok(game) = &detected {
        crate::startup::detected(game.is_some());
    }
    let ch = [Channel::Live, Channel::Ptu];
    let saved = ch.map(|c| host::read(c).is_some());
    let builds = ch.map(catalog::build);
    let mut x = lock();
    x.saved = saved;
    x.builds = builds;
    let found = detected.as_ref().ok().cloned().flatten();
    if found != x.game {
        x.rev += 1;
        x.game = found;
        x.clear("Connecting")
    }
    detected
}
async fn session(game: &Game, rev: u64) -> Result<(), &'static str> {
    // HOTFIX shares LIVE history, never send a passphrase to a different install.
    if !game
        .root
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(game.channel.name()))
    {
        return Err("Journal only");
    }
    let key = host::read(game.channel).ok_or("Passphrase required")?;
    if !host::owns_endpoint(game.pid, 2942) {
        return Err("Waiting for telemetry");
    }
    let endpoint =
        Endpoint::from_static("http://127.0.0.1:2942").connect_timeout(Duration::from_secs(2));
    let conn = endpoint
        .connect()
        .await
        .map_err(|_| "Telemetry unavailable")?;
    let client = client(conn, &key).map_err(error)?;
    drop(key);
    let mut stream = timeout(Duration::from_secs(4), frames(&client))
        .await
        .map_err(|_| "Waiting for data")?
        .map_err(error)?;
    let mut check = tokio::time::interval(Duration::from_secs(1));
    let mut last = Instant::now();
    let mut loading = false;
    let mut lookup = Box::pin(available_actions(&client, Duration::from_secs(2)));
    loop {
        tokio::select! {
            _=check.tick()=>{
                if refresh()?.as_ref()!=Some(game) || lock().rev!=rev{return Ok(())}
                if last.elapsed()>Duration::from_secs(3){return Err("Signal lost")}
            },
            result=&mut lookup, if loading=>{
                let list=result?;
                let mut x=lock();
                if x.rev!=rev{return Ok(())}
                x.controls=list;
                loading=false;
            },
            result=stream.message()=>{
                let frame=result.map_err(error)?.ok_or("Stream ended")?;
                let mut x=lock();
                if x.rev!=rev{return Ok(())}
                if x.connection.is_none(){x.connection=Some(client.clone())}
                // Wait for a playable frame. Keep consuming telemetry even
                // while the game is still preparing its list of actions.
                let discover=needs_discovery(x.latest(),&frame)||
                    (controls::active(&frame)&&!loading&&x.controls.is_empty());
                if x.receive(frame){
                    last=Instant::now();
                    if discover{
                        x.controls.clear();
                        lookup=Box::pin(available_actions(&client,Duration::from_secs(2)));
                        loading=true;
                    }
                }
            }
        }
    }
}
pub async fn monitor() {
    loop {
        let detection = refresh();
        let rev = lock().rev;
        let reason = match detection {
            Ok(None) => "Game closed",
            Err(e) => e,
            Ok(Some(game)) => match session(&game, rev).await {
                Ok(()) => continue,
                Err(e) => e,
            },
        };
        let waiting = {
            let mut x = lock();
            if x.rev != rev {
                continue;
            }
            if x.sample.is_some() || x.status != reason {
                x.rev += 1;
                x.clear(reason)
            }
            x.rev
        };
        // After an authentication failure wait for a deliberate reconnect,
        // new credentials, or a new game process. No retries with a stale key.
        loop {
            for _ in 0..10 {
                sleep(Duration::from_millis(150)).await;
                if lock().rev != waiting {
                    break;
                }
            }
            if reason != "Check passphrase" || lock().rev != waiting {
                break;
            }
            let _ = refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prost::Message;
    use sc_telemetry_proto::v1::FrameHeader;
    fn setup() -> Link {
        let mut x = Link::default();
        x.controls
            .extend(["v_eject", "v_lights_on", "v_lights_off", "v_atc_request"].map(String::from));
        x.receive(controls::fixture(false));
        x
    }
    #[test]
    fn outfit_epoch_survives_seat_transition_but_not_player_change() {
        let mut link = Link::default();
        let mut frame = controls::fixture(false);
        frame
            .actor
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .player_name = "pilot A".into();
        link.receive(frame.clone());
        let initial = link.outfit_epoch;
        let mut transition = frame.clone();
        transition.actor = None;
        link.receive(transition);
        frame
            .actor
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .locomotion = 1;
        link.receive(frame.clone());
        assert_eq!(initial, link.outfit_epoch);
        frame
            .actor
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .player_name = "pilot B".into();
        link.receive(frame);
        assert!(link.outfit_epoch > initial);
        let before = link.outfit_epoch;
        link.clear("Disconnected");
        assert!(link.outfit_epoch > before && link.outfit_actor.is_empty());
    }
    fn intent(x: &Link, label: &str) -> Intent {
        let c = x.choices().into_iter().find(|c| c.label == label).unwrap();
        Intent {
            session: x.context,
            focus: true,
            label: c.label.into(),
            state: c.state.into(),
            action: c.action.unwrap().into(),
        }
    }
    #[test]
    fn background_panel_respects_menu_freshness_and_focus_changes() {
        let mut x = setup();
        assert!(x.panel_ready(false));
        let mut key = intent(&x, "Lights");
        key.focus = false;
        assert_eq!(x.release(&key, None), Ok("v_lights_on"));
        assert!(!x.panel_ready(false));
        let mut x = setup();
        let mut key = intent(&x, "Eject");
        key.focus = false;
        let token = x.arm(&key).unwrap();
        assert!(x.panel_ready(false) && x.holding.is_some());
        assert!(x.panel_ready(true) && x.holding.is_none());
        assert!(x.release(&key, Some(token)).is_err());
        let token = x.arm(&key).unwrap();
        x.holding.as_mut().unwrap().when -= Duration::from_millis(2100);
        assert!(x.panel_ready(false));
        assert_eq!(x.release(&key, Some(token)), Ok("v_eject"));
        let mut x = setup();
        let mut f = controls::fixture(false);
        f.game.as_mut().unwrap().menu_open = true;
        x.receive(f);
        assert!(!x.panel_ready(false));
        x.receive(controls::fixture(false));
        assert!(x.panel_ready(false));
        x.sample.as_mut().unwrap().when -= Duration::from_secs(2);
        assert!(!x.panel_ready(false));
    }
    #[test]
    fn no_stale_or_arbitrary_command() {
        let mut x = setup();
        let mut key = intent(&x, "Lights");
        key.action = "v_eject".into();
        assert!(x.release(&key, None).is_err());
        let key = intent(&x, "Lights");
        x.sample.as_mut().unwrap().when = Instant::now() - Duration::from_secs(2);
        assert!(x.release(&key, None).is_err());
        assert!(x.latest().is_none());
        x.receive(controls::fixture(false));
        assert!(x.release(&key, None).is_err());
        let key = intent(&x, "Lights");
        let mut f = controls::fixture(false);
        f.vehicle
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .lights_enabled = true;
        x.receive(f);
        assert!(x.release(&key, None).is_err());
        let key = intent(&x, "Lights");
        assert_eq!(x.release(&key, None), Ok("v_lights_off"));
        assert!(x.release(&key, None).is_err());
    }
    #[test]
    fn landed_gladius_startup_and_subsequent_power_cycles() {
        use sc_telemetry_proto::v1::{VehicleAnnunciator, VehiclePowerState};
        let mut link = Link::default();
        link.controls
            .extend(["v_power_toggle", "v_power_set_off"].map(String::from));
        let mut cold = controls::fixture(false);
        let s = cold.vehicle.as_mut().unwrap().state.as_mut().unwrap();
        s.flight.as_mut().unwrap().state.as_mut().unwrap().is_landed = true;
        s.power = Some(VehiclePowerState {
            powerplants: true,
            life_support: true,
            coolers: true,
            ..Default::default()
        });
        s.annunciators = Some(VehicleAnnunciator {
            pwr: 1,
            radr: 2,
            thr: 2,
            shld: 2,
            wpn: 1,
            ..Default::default()
        });
        link.receive(cold.clone());
        assert_eq!(
            (link.choices()[0].state, link.choices()[0].action),
            ("OFF", None)
        );
        link.controls.insert("v_power_set_on".into());
        link.sample.as_mut().unwrap().seated -= Duration::from_secs(2);
        link.receive(cold.clone());
        let initial = intent(&link, "Power");
        assert_eq!(initial.action, "v_power_set_on");
        let mut on = cold.clone();
        let s = on.vehicle.as_mut().unwrap().state.as_mut().unwrap();
        let p = s.power.as_mut().unwrap();
        p.sensors = true;
        p.weapons = true;
        p.shield_generators = true;
        p.shield_emitters = true;
        s.annunciators.as_mut().unwrap().radr = 1;
        link.receive(on.clone());
        assert!(link.resolve(&initial).is_err());
        let button = &link.choices()[0];
        assert_eq!(
            (button.state, button.action, button.confirm_ms),
            ("ON", Some("v_power_set_off"), 1000)
        );
        link.receive(cold.clone());
        assert_eq!(link.choices()[0].state, "ON");
        let mut off = cold.clone();
        off.vehicle
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .power
            .as_mut()
            .unwrap()
            .powerplants = false;
        link.receive(off);
        assert_eq!(link.choices()[0].state, "OFF");
        link.receive(on);
        assert_eq!(link.choices()[0].state, "ON");
        link.receive(controls::fixture(true));
        link.receive(cold.clone());
        assert_eq!(link.choices()[0].state, "OFF");
        let mut flight = cold;
        flight
            .vehicle
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .flight
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .is_landed = false;
        link.sample.as_mut().unwrap().seated -= Duration::from_secs(2);
        link.receive(flight);
        assert_eq!(link.choices()[0].state, "ON");
    }
    #[test]
    fn first_power_sample_and_mode_transitions() {
        let mut x = setup();
        x.controls
            .extend(["v_power_set_off", "v_jettison_volatile_cargo"].map(String::from));
        let first = &x.choices()[0];
        assert_eq!((first.state, first.action), ("—", None));
        x.sample.as_mut().unwrap().seated -= Duration::from_secs(1);
        let mut f = controls::fixture(false);
        f.actor
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .operator_mode = Some(7);
        x.receive(f.clone());
        assert_eq!(x.choices()[0].state, "ON");
        let hold = intent(&x, "Jettison");
        let token = x.arm(&hold).unwrap();
        f.actor
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .operator_mode = Some(11);
        x.receive(f.clone());
        assert!(x.release(&hold, Some(token)).is_err());
        assert_eq!(x.choices()[0].state, "ON");
        x.receive(controls::fixture(true));
        x.receive(f);
        assert_eq!(x.choices()[0].state, "—");
    }
    #[test]
    fn only_power_and_engines_use_one_second() {
        for (name, off, on) in [
            ("Power", "v_power_set_off", "v_power_set_on"),
            (
                "Engines",
                "v_power_set_thrusters_off",
                "v_power_set_thrusters_on",
            ),
        ] {
            let mut x = setup();
            x.sample.as_mut().unwrap().seated -= Duration::from_secs(1);
            x.controls.extend([off.to_owned(), on.to_owned()]);
            let key = intent(&x, name);
            let token = x.arm(&key).unwrap();
            x.holding.as_mut().unwrap().when -= Duration::from_millis(650);
            assert!(x.release(&key, Some(token)).is_err());
            let token = x.arm(&key).unwrap();
            x.holding.as_mut().unwrap().when -= Duration::from_millis(1090);
            assert_eq!(x.release(&key, Some(token)), Ok(off));
            let mut x = setup();
            x.controls.insert(on.to_owned());
            let power = x
                .sample
                .as_mut()
                .unwrap()
                .frame
                .vehicle
                .as_mut()
                .unwrap()
                .state
                .as_mut()
                .unwrap()
                .power
                .as_mut()
                .unwrap();
            power.powerplants = false;
            power.engines = false;
            let key = intent(&x, name);
            assert_eq!(x.release(&key, None), Ok(on));
        }
        let mut x = setup();
        let key = intent(&x, "Eject");
        let token = x.arm(&key).unwrap();
        x.holding.as_mut().unwrap().when -= Duration::from_millis(1090);
        assert!(x.release(&key, Some(token)).is_err());
    }
    #[test]
    fn discovery_waits_for_play_and_refreshes_when_seated() {
        let foot = controls::fixture(true);
        let pilot = controls::fixture(false);
        let mut menu = pilot.clone();
        menu.game.as_mut().unwrap().state = 1;
        assert!(!needs_discovery(None, &menu));
        assert!(needs_discovery(Some(&menu), &foot));
        assert!(needs_discovery(Some(&foot), &pilot));
        assert!(!needs_discovery(Some(&pilot), &pilot));
        assert!(needs_discovery(Some(&pilot), &foot));
    }
    #[test]
    fn requires_explicit_hold() {
        let mut x = setup();
        let key = intent(&x, "Eject");
        assert!(x.release(&key, None).is_err());
        let token = x.arm(&key).unwrap();
        assert!(x.release(&key, Some(token)).is_err());
        let token = x.arm(&key).unwrap();
        x.holding.as_mut().unwrap().when -= Duration::from_millis(2100);
        assert_eq!(x.release(&key, Some(token)), Ok("v_eject"));
        assert!(x.holding.is_none())
    }
    #[test]
    fn rejects_changed_role_and_frozen_stream() {
        let mut x = setup();
        let key = intent(&x, "Eject");
        let token = x.arm(&key).unwrap();
        let mut f = controls::fixture(true);
        f.header = Some(FrameHeader {
            sequence: 42,
            ..Default::default()
        });
        assert!(x.receive(f.clone()));
        assert!(!x.receive(f));
        assert!(x.holding.is_none());
        assert!(x.release(&key, Some(token)).is_err());
        x.clear("Disconnected");
        assert!(!x.ready());
    }
    #[test]
    fn sdk_projection() {
        let mut f = controls::fixture(false);
        f.actor
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .player_name = "Private fixture".into();
        let mut bytes = f.encode_to_vec();
        bytes.extend([0x7a, 1, 7]);
        let decoded = Frame::decode(bytes.as_slice()).unwrap();
        let ui = wire::display(&decoded);
        assert!(!ui.to_string().contains("Private fixture"));
        assert!(ui["vehicle"]["state"]["health"].is_null());
        assert_eq!(ui["vehicle"]["state"]["class_name"], "Preview");
    }
    #[tokio::test]
    #[ignore = "requires a test stub running on an ephemeral loopback port"]
    async fn grpc_stub() {
        let port = std::env::var("SCFC_STUB_PORT")
            .unwrap()
            .parse::<u16>()
            .unwrap();
        assert!(port > 1024 && port != 2942);
        let token = std::env::var("SCFC_STUB_TOKEN").unwrap();
        let endpoint = Endpoint::from_shared(format!("http://127.0.0.1:{port}")).unwrap();
        let conn = endpoint.connect().await.unwrap();
        assert!(actions(&client(conn.clone(), "invalid").unwrap())
            .await
            .is_err());
        let c = client(conn, &token).unwrap();
        let ids = timeout(
            Duration::from_secs(3),
            available_actions(&c, Duration::from_millis(10)),
        )
        .await
        .unwrap()
        .unwrap();
        let mut stream = frames(&c).await.unwrap();
        let pilot = stream.message().await.unwrap().unwrap();
        assert_eq!(
            pilot.weapons.as_ref().unwrap().countermeasures[0].amount,
            48
        );
        let choices = controls::controls(&pilot, &ids);
        for id in ["v_lights_on", "v_atc_request", "v_deploy_landing_system"] {
            let command = choices.iter().find(|c| c.action == Some(id)).unwrap();
            assert!(send(&c, command.action.unwrap()).await.is_ok());
        }
        let foot = stream.message().await.unwrap().unwrap();
        assert!(controls::controls(&foot, &ids).is_empty());
        assert!(stream.message().await.unwrap().is_none());
    }
}

// The local interface never receives the gRPC client or its credentials.
pub(crate) fn api_frame() -> Option<Frame> {
    lock().latest().cloned()
}
pub(crate) fn api_actions() -> serde_json::Value {
    let x = lock();
    let mut names: Vec<_> = x.controls.iter().collect();
    names.sort();
    serde_json::json!({"available":names,"buttons":x.choices(),"status":x.status,
        "ready":x.ready()&&x.game.as_ref().is_some_and(|g|host::foreground(g.pid))})
}
// Voice may address SDK actions without a visible shortcut. Snapshot the
// current session once per turn, then validate the exact ID again on dispatch.
pub(crate) fn voice_actions(session: u64) -> Vec<String> {
    let x = lock();
    if x.context != session
        || !x.ready()
        || !x
            .game
            .as_ref()
            .is_some_and(|g| g.channel == Channel::Live && host::foreground(g.pid))
    {
        return Vec::new();
    }
    let mut ids: Vec<_> = x.controls.iter().cloned().collect();
    ids.sort_unstable();
    ids
}

#[derive(PartialEq)]
struct Plan {
    session: u64,
    button: Option<Control>,
    // Local command-line clients must confirm unmapped SDK actions.
    wait: u64,
}
impl Plan {
    fn confirmation_delay(
        &self,
        channel: Channel,
        voice_session: Option<u64>,
    ) -> Result<u64, &'static str> {
        match voice_session {
            // Only the native, opted-in voice handler supplies this session.
            Some(s) if channel == Channel::Live && s == self.session => Ok(0),
            Some(_) => Err("Action unavailable in this context"),
            None => Ok(self.wait),
        }
    }
}

#[cfg(test)]
#[test]
fn voice_permission_leaves_manual_and_local_api_holds_intact() {
    for wait in [0, 1000, 2000] {
        let p = Plan {
            session: 8,
            button: None,
            wait,
        };
        assert_eq!(p.confirmation_delay(Channel::Live, None), Ok(wait));
        assert_eq!(p.confirmation_delay(Channel::Live, Some(8)), Ok(0));
        assert!(p.confirmation_delay(Channel::Live, Some(9)).is_err());
        assert!(p.confirmation_delay(Channel::Ptu, Some(8)).is_err());
    }
}

impl Link {
    fn plan(&self, action: &str) -> Result<Plan, &'static str> {
        if !self.ready() || !self.controls.contains(action) || self.holding.is_some() {
            return Err("Action unavailable in this context");
        }
        let button = self
            .choices()
            .into_iter()
            .find(|c| c.action == Some(action));
        let wait = button.as_ref().map_or(2000, |c| c.confirm_ms);
        Ok(Plan {
            session: self.context,
            button,
            wait,
        })
    }
}
pub(crate) async fn api_action(
    window: &tauri::WebviewWindow,
    action: &str,
    confirm: &str,
    cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<(), &'static str> {
    api_action_for(window, action, confirm, cancel, None).await
}
pub(crate) async fn api_action_for(
    window: &tauri::WebviewWindow,
    action: &str,
    confirm: &str,
    mut cancel: tokio::sync::oneshot::Receiver<()>,
    voice_session: Option<u64>,
) -> Result<(), &'static str> {
    let current = foreground_game(window)?;
    let plan = {
        let x = lock();
        if x.game.as_ref() != Some(&current) {
            return Err("Game changed");
        }
        x.plan(action)?
    };
    let wait = plan.confirmation_delay(current.channel, voice_session)?;
    if wait > 0 {
        if action != confirm {
            return Err(
                "Explicit confirmation required: repeat the action name with -ConfirmAction",
            );
        }
        // The channel must stay connected and the original state must remain valid.
        for _ in 0..wait / 50 {
            tokio::select! { _=&mut cancel=>return Err("Client disconnected"),_=tokio::time::sleep(Duration::from_millis(50))=>() }
            if !host::foreground(current.pid) || lock().plan(action)? != plan {
                return Err("Action cancelled");
            }
        }
    }
    let final_game = foreground_game(window)?;
    let (client, rev) = {
        let mut x = lock();
        if final_game != current
            || x.game.as_ref() != Some(&current)
            || x.plan(action)? != plan
            || !host::foreground(current.pid)
        {
            return Err("State changed");
        }
        let client = x.connection.clone().ok_or("Offline")?;
        x.last = Some(Instant::now());
        x.inflight = true;
        (client, x.rev)
    };
    let res = timeout(Duration::from_millis(1500), send(&client, action))
        .await
        .unwrap_or(Err("No confirmation"));
    let mut x = lock();
    if x.rev == rev {
        x.inflight = false
    }
    res
}
