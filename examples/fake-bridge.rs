//! A stand-in for NekoDrop's `nekodrop-mcp.exe`, for the tests: made-up devices, and transfers that take a few seconds.
//! It reads what to play from `state.txt` beside it ("devices", "asking", "nobody", "readonly", "off", "many") and writes
//! every call except the regular looks to `calls.txt`.
use serde_json::{Value, json};
use std::{io::{BufRead, Write}, time::Instant};

struct Fake { sending: Option<(String, Instant)>, asked: Option<bool>, since: Option<Instant> }

impl Fake {
    /// An accepted request takes a few seconds.
    fn through(&self) -> bool { self.since.is_some_and(|s| s.elapsed().as_secs() >= 4) }

    fn devices(&mut self, state: &str) -> Value {
        let mut list: Vec<Value> = [("a", "Mia's iPhone", "airdrop", true), ("b", "Pixel 11", "quickshare", false), ("c", "Living room PC", "localsend", false)].into_iter()
            .map(|(id, name, protocol, favorite)| json!({"id": id, "name": name, "protocol": protocol, "isDefault": favorite, "status": "", "progress": 0.0, "available": true, "request": {}})).collect();
        if state == "nobody" { list.clear(); }
        if state == "many" { list.extend((0..9).map(|i| json!({"id": format!("m{i}"), "name": format!("Tablet {i}"), "protocol": "localsend", "available": i % 3 != 0, "request": {}}))); }
        if let Some((id, since)) = &self.sending {
            let part = (since.elapsed().as_secs_f64() / 8.0).min(1.0);
            if let Some(d) = list.iter_mut().find(|d| d["id"] == *id) {
                d["progress"] = json!(part);
                d["canCancel"] = json!(part < 1.0);
                d["available"] = json!(part >= 1.0);
                d["status"] = json!(if part < 1.0 { format!("Sending {} % · 48 MB/s", (part * 100.0) as i32) } else { "Sent".into() });
            }
        }
        if state == "asking" && self.asked != Some(false) && !self.through() {
            let on = self.asked == Some(true);
            list.push(json!({"id": "d", "name": "Leo's iPad", "protocol": "airdrop", "available": false,
                "request": {"id": "rx", "wants": "Wants to send 3 photos", "status": "Receiving 60 % · 46 MB/s", "progress": 0.6, "receiving": on}}));
        }
        json!({"devices": list, "groups": [], "busy": false, "protocols": []})
    }

    fn call(&mut self, state: &str, name: &str, a: &Value) -> Result<Value, &'static str> {
        match state {
            "readonly" => return Err("Read only. Enable changes in nekodrop."),
            "off" => return Err("Open nekodrop → AI assistant → Enable MCP, then retry."),
            _ => {}
        }
        match name {
            "devices_list" => return Ok(self.devices(state)),
            "send_files" | "send_clipboard" => self.sending = Some((a["device"].as_str().unwrap().into(), Instant::now())),
            "transfer_cancel" => self.sending = None,
            "receive_answer" => {
                self.asked = a["accept"].as_bool();
                if self.asked == Some(true) { self.since = Some(Instant::now()); }
            }
            "history_list" => {
                let item = |id, name| json!({"id": id, "name": name, "peer": "Leo's iPad", "direction": "received", "status": "done", "bytes": 9, "when": "", "paths": ["C:\\x.jpg"]});
                let mut items = vec![item("old", "IMG_0001.jpg")];
                if self.through() { items.insert(0, item("new", "IMG_0042.jpg")); }
                return Ok(json!({"items": items}));
            }
            "history_item" => {}
            _ => return Err("Unknown tool"),
        }
        Ok(json!({"status": "requested", "verified": false}))
    }
}

fn main() {
    let dir = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let mut fake = Fake { sending: None, asked: None, since: None };
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(req) = serde_json::from_str::<Value>(&line) else { continue };
        let result = match req["method"].as_str() {
            Some("initialize") => json!({"protocolVersion": "2025-06-18", "capabilities": {}, "serverInfo": {"name": "fake", "version": "0"}}),
            Some("tools/call") => {
                let state = std::fs::read_to_string(dir.join("state.txt")).unwrap_or_default();
                let (name, args) = (req["params"]["name"].as_str().unwrap_or_default(), &req["params"]["arguments"]);
                if !name.ends_with("_list") {
                    let mut f = std::fs::File::options().create(true).append(true).open(dir.join("calls.txt")).unwrap();
                    _ = writeln!(f, "{name} {args}");
                }
                let r = fake.call(state.trim(), name, args);
                let text = r.as_ref().map_or_else(|e| e.to_string(), Value::to_string);
                json!({"isError": r.is_err(), "content": [{"type": "text", "text": text}]})
            }
            _ => continue,
        };
        println!("{}", json!({"jsonrpc": "2.0", "id": req["id"], "result": result}));
    }
}
