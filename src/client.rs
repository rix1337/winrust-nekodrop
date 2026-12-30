//! The thread that talks to NekoDrop, through the `nekodrop-mcp.exe` it installs: NekoDrop answers no other program.
use crate::{proto::{self, Arrived, Do, View}, win};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, channel},
    time::{Duration, Instant},
};

const NO_WINDOW: u32 = 0x0800_0000;
const PATIENCE: Duration = Duration::from_secs(8); // reading a large clipboard takes a moment
const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{6C1F2E7A-4B8E-4E57-9C61-5E2B1D0A9F31}_is1";

/// What the window asks of the thread.
pub enum Ask {
    Do(Do),
    Open(bool), // the panel is open: look more often
    Now,
}

/// NekoDrop's folder: `own` from the settings, where its setup says it is, or the usual place.
pub fn folder(own: &str) -> Option<PathBuf> {
    let there = |p: PathBuf| (p.join("nekodrop.exe").is_file() || p.join("nekodrop-mcp.exe").is_file()).then_some(p);
    if !own.is_empty() {
        return there(own.into());
    }
    win::machine_text(UNINSTALL, "InstallLocation").and_then(|p| there(p.into())).or_else(|| there(PathBuf::from(std::env::var_os("ProgramFiles")?).join("nekodrop")))
}

struct Bridge {
    child: Child,
    lines: Receiver<String>,
    next: u64,
}

impl Bridge {
    fn start(exe: &Path) -> Option<Bridge> {
        let mut child = Command::new(exe).arg("--stdio").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().ok()?;
        let out = BufReader::new(child.stdout.take()?);
        let (tx, lines) = channel();
        std::thread::spawn(move || out.lines().map_while(Result::ok).try_for_each(|l| tx.send(l)));
        let mut b = Bridge { child, lines, next: 0 };
        b.say(proto::hello(1), 1)?.ok()?;
        b.next = 1;
        writeln!(b.child.stdin.as_mut()?, "{}", json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).ok()?;
        Some(b)
    }

    /// `None`: the bridge is gone or hangs.
    fn say(&mut self, message: Value, id: u64) -> Option<Result<Value, String>> {
        let to = self.child.stdin.as_mut()?;
        writeln!(to, "{message}").ok()?;
        to.flush().ok()?;
        let until = Instant::now() + PATIENCE;
        loop {
            let line = self.lines.recv_timeout(until.saturating_duration_since(Instant::now())).ok()?;
            if let Some(a) = proto::answer(&line, id) { return Some(a); }
        }
    }

    fn call(&mut self, tool: &str, args: Value) -> Option<Result<Value, String>> {
        self.next += 1;
        let id = self.next;
        self.say(proto::request(id, tool, args), id)
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
    }
}

pub struct Client {
    own: String,
    bridge: Option<Bridge>,
}

impl Client {
    pub fn new(own: String) -> Client { Client { own, bridge: None } }

    fn call(&mut self, tool: &str, args: Value) -> Result<Value, View> {
        let dir = folder(&self.own).ok_or(View::Missing)?;
        let exe = dir.join("nekodrop-mcp.exe");
        if !exe.is_file() {
            self.bridge = None;
            return Err(View::NoBridge);
        }
        let running = self.running();
        if !running {
            self.bridge = None; // and with it the file its setup would want to replace
            return Err(View::Closed);
        }
        self.bridge.take_if(|b| !matches!(b.child.try_wait(), Ok(None))); // it has ended by itself
        if self.bridge.is_none() { self.bridge = Bridge::start(&exe); }
        let Some(answer) = self.bridge.as_mut().and_then(|b| b.call(tool, args)) else {
            self.bridge = None;
            return Err(View::Off);
        };
        answer.map_err(|e| proto::view(Err(e), running))
    }

    /// A folder from the settings may hold a stand-in without a NekoDrop, for tests.
    fn running(&self) -> bool {
        !winrust_common::proc::pids("nekodrop.exe").is_empty() || (!self.own.is_empty() && !Path::new(&self.own).join("nekodrop.exe").is_file())
    }

    pub fn look(&mut self) -> View {
        self.call("devices_list", json!({})).map_or_else(|v| v, |v| proto::view(Ok(v), true))
    }

    /// Everything in NekoDrop's history that came in. `None`: it did not say.
    fn arrived(&mut self) -> Option<Vec<Arrived>> {
        self.call("history_list", json!({"query": ""})).ok().map(|v| proto::arrived(&v))
    }

    /// `Err`: why it did not work, when NekoDrop said so.
    pub fn act(&mut self, what: &Do) -> Result<(), Option<String>> {
        let (tool, args) = what.call();
        self.call(tool, args).map(|_| ()).map_err(|v| if let View::Failed(e) = v { Some(e) } else { None })
    }
}

/// Runs until the window is gone. The others pass on every new view, what has arrived since, and how each `Do` went.
pub fn run(own: String, asks: Receiver<Ask>, view: impl Fn(View), news: impl Fn(Arrived), done: impl Fn(Result<(), Option<String>>)) {
    let mut c = Client::new(own);
    let (mut last, mut open) = (None, false);
    let mut known: Option<Vec<String>> = None; // what had arrived already
    loop {
        let v = c.look();
        // also for what NekoDrop accepts without asking, or what is through before the next look
        if matches!(v, View::Devices(_)) && let Some(all) = c.arrived() {
            if let Some(known) = &known {
                all.iter().filter(|a| !known.contains(&a.id)).for_each(|a| news(a.clone()));
            }
            known = Some(all.into_iter().map(|a| a.id).collect());
        }
        // with nothing to talk to, once in 5 s is enough; a request should show at once
        let wait = match (&v, open) { (View::Devices(_), true) => 700, (_, true) => 1500, (View::Devices(_), false) => 2000, _ => 5000 };
        if last.as_ref() != Some(&v) {
            view(v.clone());
            last = Some(v);
        }
        match asks.recv_timeout(Duration::from_millis(wait)) {
            Ok(Ask::Do(d)) => done(c.act(&d)),
            Ok(Ask::Open(o)) => open = o,
            Ok(Ask::Now) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
