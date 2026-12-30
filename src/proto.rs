//! What NekoDrop says about the devices around, and what can be asked of it: the tools of its `nekodrop-mcp.exe`,
//! one JSON-RPC message per line. Nothing in here touches Windows.
use serde_json::{Value, json};

/// NekoDrop takes this many files at once, and paths of this length.
pub const MAX_FILES: usize = 16;
const MAX_PATH: usize = 512;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub status: String, // in NekoDrop's language: "Sending 42 %", "Declined"
    pub progress: f32,
    pub busy: bool, // something is on its way to it and can be cancelled
    pub available: bool,
    pub favorite: bool,
    pub ask: Option<Ask>,
}

/// A device that wants to send something here, or is sending it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    pub id: String,
    pub wants: String, // "wants to send 3 photos"
    pub status: String,
    pub progress: f32,
    pub receiving: bool,
}

/// Something that has arrived.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arrived {
    pub id: String, // in NekoDrop's history
    pub name: String,
    pub peer: String,
    pub link: bool, // an address, not a file
}

/// What the panel shows.
#[derive(Clone, Debug, PartialEq)]
pub enum View {
    Looking,
    /// NekoDrop is not on this PC.
    Missing,
    /// It is, but without the part this program talks to.
    NoBridge,
    /// It is not running.
    Closed,
    /// It runs with its "AI assistant (MCP)" switched off.
    Off,
    /// "Allow changes" is off, so it tells nothing about the devices.
    ReadOnly,
    /// Something else is wrong, in NekoDrop's words.
    Failed(String),
    Devices(Vec<Device>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Files { device: String, paths: Vec<String> },
    Clipboard { device: String },
    Answer { request: String, accept: bool },
    Cancel { device: String },
    /// Shows a file in its folder, or opens a link.
    Reveal(Arrived),
}

impl Do {
    /// The tool and its arguments. NekoDrop refuses a call with one missing or one too many.
    pub fn call(&self) -> (&'static str, Value) {
        match self {
            Do::Files { device, paths } => ("send_files", json!({"device": device, "paths": paths})),
            Do::Clipboard { device } => ("send_clipboard", json!({"device": device})),
            Do::Answer { request, accept } => ("receive_answer", json!({"request": request, "accept": accept})),
            Do::Cancel { device } => ("transfer_cancel", json!({"device": device})),
            Do::Reveal(a) => ("history_item", json!({"id": a.id, "operation": if a.link { "open" } else { "locate" }})),
        }
    }
}

pub fn hello(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "nekodrop-bar", "version": env!("CARGO_PKG_VERSION")}}})
}

pub fn request(id: u64, tool: &str, arguments: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": tool, "arguments": arguments}})
}

/// The answer to call `id` in a line of the bridge: what the tool returned, or its error text. `None`: the line is about something else.
pub fn answer(line: &str, id: u64) -> Option<Result<Value, String>> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v["id"] != id {
        return None;
    }
    if let Some(e) = v["error"]["message"].as_str() {
        return Some(Err(e.into()));
    }
    let r = &v["result"];
    let Some(text) = r["content"][0]["text"].as_str() else { return Some(Ok(r.clone())) };
    Some(if r["isError"] == true { Err(text.into()) } else { serde_json::from_str(text).map_err(|e| e.to_string()) })
}

/// The view for an answer to `devices_list`. `running`: there is a NekoDrop process.
pub fn view(answer: Result<Value, String>, running: bool) -> View {
    match answer {
        Ok(v) => View::Devices(devices(&v)),
        // the bridge's own sentences, the only thing that tells these cases apart
        Err(e) if e.starts_with("Read only") => View::ReadOnly,
        Err(_) if !running => View::Closed,
        Err(e) if e.starts_with("Open nekodrop") || e.starts_with("Request rejected") => View::Off,
        Err(e) => View::Failed(e),
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn part(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0).clamp(0.0, 1.0) as f32
}

/// Requests first, then the favourites, then the others in NekoDrop's order.
fn devices(v: &Value) -> Vec<Device> {
    let mut all: Vec<Device> = v["devices"].as_array().into_iter().flatten().filter(|d| d["id"].is_string()).map(|d| {
        let r = &d["request"];
        Device {
            id: text(&d["id"]),
            name: text(&d["name"]),
            protocol: protocol(d["protocol"].as_str().unwrap_or_default()),
            status: text(&d["status"]),
            progress: part(&d["progress"]),
            busy: d["canCancel"] == true,
            available: d["available"] == true,
            favorite: d["isDefault"] == true,
            ask: r["id"].is_string().then(|| Ask { id: text(&r["id"]), wants: text(&r["wants"]), status: text(&r["status"]), progress: part(&r["progress"]), receiving: r["receiving"] == true }),
        }
    }).collect();
    all.sort_by_key(|d| (d.ask.is_none(), !d.favorite));
    all
}

/// What came in, from an answer to `history_list`, in its order.
pub fn arrived(v: &Value) -> Vec<Arrived> {
    v["items"].as_array().into_iter().flatten().filter(|r| r["direction"] == "received" && r["status"] == "done").map(|r| Arrived {
        id: text(&r["id"]),
        name: text(&r["name"]),
        peer: text(&r["peer"]),
        link: r["paths"].as_array().is_none_or(|p| p.is_empty()),
    }).collect()
}

/// The protocol's name as its own system shows it.
fn protocol(id: &str) -> String {
    match id {
        "airdrop" => "AirDrop",
        "localsend" => "LocalSend",
        "quickshare" => "Quick Share",
        "xiaomi" | "xiaomi-lyra" => "Xiaomi",
        "huaweishare" => "Huawei Share",
        "mta" | "mta2" => "MTA",
        _ => id.strip_prefix("plugin:").unwrap_or(id),
    }.into()
}

#[derive(Debug, PartialEq)]
pub enum Refused { TooMany, Folder, Path }

/// Why NekoDrop would not take these files, known without asking it.
pub fn check(paths: &[String], is_dir: impl Fn(&str) -> bool) -> Result<(), Refused> {
    if paths.len() > MAX_FILES { return Err(Refused::TooMany); }
    if paths.iter().any(|p| is_dir(p)) { return Err(Refused::Folder); }
    // only files on a drive: "C:\...", not "\\server\share"
    let on_drive = |p: &String| p.len() > 3 && p.as_bytes()[1] == b':' && p.chars().count() <= MAX_PATH;
    if paths.is_empty() || !paths.iter().all(on_drive) { Err(Refused::Path) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(id: u64, error: bool, text: &str) -> String {
        json!({"jsonrpc": "2.0", "id": id, "result": {"isError": error, "content": [{"type": "text", "text": text}]}}).to_string()
    }

    #[test]
    fn an_answer_belongs_to_its_call() {
        assert_eq!(answer(&tool(7, false, r#"{"status":"requested"}"#), 7), Some(Ok(json!({"status": "requested"}))));
        assert_eq!(answer(&tool(6, false, "{}"), 7), None);
        assert_eq!(answer("not json", 7), None);
        assert_eq!(answer(&tool(7, true, "Wait."), 7), Some(Err("Wait.".into())));
        assert_eq!(answer(r#"{"jsonrpc":"2.0","id":7,"error":{"code":-32600,"message":"Invalid Request"}}"#, 7), Some(Err("Invalid Request".into())));
        assert!(answer(r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}"#, 1).unwrap().is_ok());
    }

    #[test]
    fn the_bridges_errors_become_states() {
        let e = |t: &str, running| view(Err(t.into()), running);
        assert_eq!(e("Read only. Enable changes in nekodrop.", true), View::ReadOnly);
        assert_eq!(e("Open nekodrop → AI assistant → Enable MCP, then retry.", true), View::Off);
        assert_eq!(e("Open nekodrop → AI assistant → Enable MCP, then retry.", false), View::Closed);
        assert_eq!(e("Wait for transfers and radio changes to finish.", true), View::Failed("Wait for transfers and radio changes to finish.".into()));
    }

    #[test]
    fn devices_are_read_and_sorted() {
        let v = view(Ok(json!({"devices": [
            {"id": "a", "name": "Pixel", "protocol": "quickshare", "status": "", "progress": 0.0, "available": true, "request": {}},
            {"id": "b", "name": "iPad", "protocol": "airdrop", "isDefault": true, "status": "Sending 42 %", "progress": 0.42, "canCancel": true, "request": {}},
            {"id": "c", "name": "iPhone", "protocol": "airdrop", "request": {"id": "rx", "wants": "wants to send 3 photos", "receiving": false, "progress": 0}},
            {"name": "no id"},
        ], "busy": true})), true);
        let View::Devices(d) = v else { panic!("{v:?}") };
        assert_eq!(d.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["iPhone", "iPad", "Pixel"]);
        assert_eq!(d[0].ask.as_ref().unwrap().wants, "wants to send 3 photos");
        assert!(d[1].busy && d[1].progress == 0.42 && d[1].ask.is_none());
        assert_eq!((d[2].protocol.as_str(), d[2].available), ("Quick Share", true));
        assert_eq!(view(Ok(json!({})), true), View::Devices(vec![]));
    }

    #[test]
    fn only_what_really_arrived_counts() {
        let a = arrived(&json!({"items": [
            {"id": "1", "name": "IMG_1.jpg", "peer": "iPhone", "direction": "received", "status": "done", "paths": ["C:\\IMG_1.jpg"]},
            {"id": "2", "direction": "sent", "status": "done"}, {"id": "3", "direction": "received", "status": "failed"},
            {"id": "4", "name": "example.org", "peer": "Pixel", "direction": "received", "status": "done", "paths": []},
        ]}));
        assert_eq!(a.iter().map(|a| (a.id.as_str(), a.link)).collect::<Vec<_>>(), [("1", false), ("4", true)]);
        assert_eq!(Do::Reveal(a[0].clone()).call(), ("history_item", json!({"id": "1", "operation": "locate"})));
        assert!(arrived(&json!({})).is_empty());
    }

    #[test]
    fn files_nekodrop_refuses_are_caught_before() {
        let dir = |p: &str| p.ends_with("folder");
        let f = |n: usize| (0..n).map(|i| format!(r"C:\a\{i}.jpg")).collect::<Vec<_>>();
        assert_eq!(check(&f(16), dir), Ok(()));
        assert_eq!(check(&f(17), dir), Err(Refused::TooMany));
        assert_eq!(check(&[r"C:\a\folder".into()], dir), Err(Refused::Folder));
        assert_eq!(check(&[r"\\nas\a.jpg".into()], dir), Err(Refused::Path));
        assert_eq!(check(&[], dir), Err(Refused::Path));
    }

    #[test]
    fn calls_carry_exactly_their_arguments() {
        assert_eq!(Do::Files { device: "a".into(), paths: vec!["C:\\x".into()] }.call(), ("send_files", json!({"device": "a", "paths": ["C:\\x"]})));
        assert_eq!(Do::Answer { request: "rx".into(), accept: false }.call(), ("receive_answer", json!({"request": "rx", "accept": false})));
    }
}
