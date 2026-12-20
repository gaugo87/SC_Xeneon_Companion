//! Local, same-owner Windows named pipe. One request per connection. Never binds a TCP port.
use crate::{live, panel};
use prost::Message;
use prost_reflect::{DescriptorPool, DynamicMessage, SerializeOptions};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex, OnceLock,
};
use tauri::{AppHandle, Manager, WebviewWindow};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::{NamedPipeServer, ServerOptions},
    sync::oneshot,
    time::{timeout, Duration},
};
type Result<T> = std::result::Result<T, &'static str>;
type Pending = Option<(u64, oneshot::Sender<Value>, Value)>;
static NAV: Mutex<Pending> = Mutex::new(None);
static SERIAL: AtomicU64 = AtomicU64::new(0);
const VIEWS: &[&str] = &[
    "journal",
    "contracts",
    "accepted",
    "brief",
    "objectives",
    "reputation",
    "rewards",
    "blueprints",
    "new_blueprints",
    "ships",
    "mining",
    "uex",
    "prices",
    "routes",
    "equipment",
    "settings",
];
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Request {
    op: String,
    name: String,
    query: String,
    to: String,
    expand: bool,
    confirm: String,
    budget: Option<u64>,
    scu: Option<u32>,
    buy: bool,
    ship: String,
    category: String,
    family: String,
    grade: String,
    system: String,
    shops: bool,
}
fn listen() -> std::io::Result<NamedPipeServer> {
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
            },
            SECURITY_ATTRIBUTES,
        },
    };
    // Reject LAN clients. Grant access only to the object owner, never Everyone.
    unsafe {
        let mut sd = std::ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            windows_sys::w!("D:P(A;;GA;;;OW)"),
            SDDL_REVISION_1,
            &mut sd,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        let mut attr = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd,
            bInheritHandle: 0,
        };
        let result = ServerOptions::new()
            .first_pipe_instance(true)
            .max_instances(1)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(
                format!(r"\\.\pipe\SCXeneon.{}", std::process::id()),
                (&mut attr as *mut SECURITY_ATTRIBUTES).cast(),
            );
        LocalFree(sd);
        result
    }
}
async fn open_pipe() -> NamedPipeServer {
    // Windows may still be completing I/O on the previous instance when it
    // drops. Retry only the exclusive bind, never a request or a game action.
    let mut delay = Duration::from_millis(1);
    loop {
        if let Ok(pipe) = listen() {
            return pipe;
        }
        tokio::time::sleep(delay).await;
        delay = (delay * 2).min(Duration::from_secs(2));
    }
}
pub async fn serve(app: AppHandle) {
    loop {
        let mut pipe = open_pipe().await;
        if pipe.connect().await.is_err() {
            continue;
        }
        let result = match timeout(Duration::from_secs(2), read(&mut pipe)).await {
            Ok(Ok(req)) => {
                let mut extra = [0u8];
                let (cancel, rx) = oneshot::channel();
                // Client disconnect cancels a held action. Once sent, always complete cleanup.
                let task = dispatch(&app, req, rx);
                tokio::pin!(task);
                tokio::select! {
                    res=&mut task=>res,
                    _=pipe.read(&mut extra)=>{let _=cancel.send(());task.await}
                }
            }
            _ => Err("Invalid or incomplete request"),
        };
        let mut reply = match result {
            Ok(v) => json!({"ok":true,"data":v}),
            Err(reason) => json!({"ok":false,"error":reason}),
        }
        .to_string()
        .into_bytes();
        reply.push(b'\n');
        let _ = timeout(Duration::from_secs(2), async {
            pipe.write_all(&reply).await?;
            pipe.flush().await
        })
        .await;
    }
}
async fn read(pipe: &mut NamedPipeServer) -> Result<Request> {
    let mut buffer = Vec::new();
    let mut chunk = [0; 1024];
    while buffer.len() < 8192 {
        let n = pipe.read(&mut chunk).await.map_err(|_| "Disconnected")?;
        if n == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..n]);
        if buffer.contains(&b'\n') {
            return serde_json::from_slice(&buffer).map_err(|_| "Invalid request");
        }
    }
    Err("Invalid message length")
}
fn frame(raw: sc_telemetry_proto::v1::TelemetryStreamResponse) -> Result<Value> {
    static POOL: OnceLock<DescriptorPool> = OnceLock::new();
    let desc = POOL
        .get_or_init(|| {
            DescriptorPool::decode(include_bytes!("../telemetry.pb").as_ref())
                .expect("Embedded schema")
        })
        .get_message_by_name("sc.game.telemetry.v1.TelemetryStreamResponse")
        .ok_or("Unknown SDK frame")?;
    let message = DynamicMessage::decode(desc, raw.encode_to_vec().as_slice())
        .map_err(|_| "Malformed telemetry")?;
    message
        .serialize_with_options(
            serde_json::value::Serializer,
            &SerializeOptions::new()
                .use_proto_field_name(true)
                .skip_default_fields(false)
                .use_enum_numbers(true),
        )
        .map_err(|_| "Invalid frame")
}
fn lookup(v: Value, path: &str) -> Result<Value> {
    if path.is_empty() {
        return Ok(v);
    }
    let mut value = &v;
    for key in path.split('.') {
        value = if value.is_array() {
            key.parse::<usize>().ok().and_then(|i| value.get(i))
        } else {
            value.get(key)
        }
        .ok_or("Field absent from this frame")?
    }
    Ok(value.clone())
}
async fn dispatch(app: &AppHandle, r: Request, cancel: oneshot::Receiver<()>) -> Result<Value> {
    if r.name.len() > 256 || r.query.len() > 180 || r.to.len() > 180 || r.ship.len() > 180 {
        return Err("Parameter too long");
    }
    match r.op.as_str() {
        "views" => Ok(json!(VIEWS)),
        "read" => lookup(
            frame(live::api_frame().ok_or("No fresh telemetry")?)?,
            &r.name,
        ),
        "status" => lookup(
            serde_json::to_value(live::snapshot()).map_err(|_| "Snapshot unavailable")?,
            &r.name,
        ),
        "actions" => Ok(live::api_actions()),
        "action" => {
            let window = app.get_webview_window("main").ok_or("Panel unavailable")?;
            live::api_action(&window, &r.name, &r.confirm, cancel).await?;
            Ok(json!({"accepted":true,"action":r.name}))
        }
        "show" | "inputs" | "tap" | "type" | "key" | "scroll"
            if r.op != "show" || VIEWS.contains(&r.name.as_str()) =>
        {
            // Only an explicit navigation request may wake a sleeping panel.
            // Wait for the deferred scripts before sending the request once.
            if r.op == "show" && !panel::ready() {
                crate::startup::restore_panel();
                timeout(Duration::from_secs(12), async {
                    while !panel::ready() {
                        tokio::time::sleep(Duration::from_millis(25)).await;
                    }
                })
                .await
                .map_err(|_| "Panel startup timed out")?;
            }
            let window = app.get_webview_window("main").ok_or("Panel unavailable")?;
            let id = SERIAL.fetch_add(1, Ordering::Relaxed) + 1;
            let data = json!({"id":id,"name":r.name,"query":r.query,"to":r.to,"expand":r.expand,
                "op":r.op,"category":r.category,"family":r.family,"grade":r.grade,"shops":r.shops,
                "system":r.system,"budget":r.budget,"scu":r.scu,"buy":r.buy,"ship":r.ship});
            let (tx, rx) = oneshot::channel();
            *NAV.lock().unwrap() = Some((id, tx, data));
            // Only our integer acknowledgement ID goes into the fixed script.
            let result = if window
                .eval(format!("window.companionNavigate?.({id})"))
                .is_ok()
            {
                timeout(Duration::from_secs(6), rx)
                    .await
                    .ok()
                    .and_then(|v| v.ok())
            } else {
                None
            };
            *NAV.lock().unwrap() = None;
            let reply = result.ok_or("Navigation not acknowledged")?;
            if reply["shown"] != true {
                return Err("View or selection unavailable");
            }
            if r.op == "show" {
                panel::visibility(true);
            }
            Ok(reply)
        }
        _ => Err("Unknown operation or view"),
    }
}
#[tauri::command]
pub fn navigation_request(window: WebviewWindow, id: u64) -> Option<Value> {
    if window.label() != "main" {
        return None;
    }
    NAV.lock()
        .unwrap()
        .as_ref()
        .filter(|(k, _, _)| *k == id)
        .map(|(_, _, d)| d.clone())
}
#[tauri::command]
pub fn navigation_result(window: WebviewWindow, id: u64, result: Value) {
    if window.label() != "main" {
        return;
    }
    let mut pending = NAV.lock().unwrap();
    if pending.as_ref().is_some_and(|(key, _, _)| *key == id) {
        if let Some((_, tx, _)) = pending.take() {
            let _ = tx.send(result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn exclusive_pipe_recovers_promptly_after_release() {
        let previous = listen().unwrap();
        let next = open_pipe();
        tokio::pin!(next);
        // Keep the first instance alive through at least one bind attempt.
        assert!(timeout(Duration::from_millis(12), &mut next).await.is_err());
        drop(previous);
        let _bound = timeout(Duration::from_millis(500), next)
            .await
            .expect("short overlap must not incur a two-second stall");
    }
    #[test]
    fn full_frame_supports_nested_fields() {
        let value = frame(crate::controls::fixture(false)).unwrap();
        assert!(lookup(value.clone(), "vehicle.state.class_name").is_ok());
        assert!(lookup(value, "vehicle.made_up").is_err());
        assert_eq!(lookup(json!({"a":[3,6]}), "a.1").unwrap(), 6);
    }
    #[test]
    fn strict_protocol() {
        assert!(
            serde_json::from_str::<Request>(r#"{"op":"show","name":"mining","extra":1}"#).is_err()
        );
        assert!(!VIEWS.contains(&"script"));
    }
}
