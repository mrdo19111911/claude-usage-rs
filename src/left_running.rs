// Chats whose background work (commands, agents) a Claude Desktop switch ended, though they
// had given their answer: Claude Desktop does not mark these (docs/specs/continue-cut.md).
// Read only: Claude Code's list of running sessions and the sessions' own records.

use crate::*;
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};

// Records grow to hundreds of MB; what is still running was started near the end.
const TAIL: u64 = 64 * 1024 * 1024;

/// A Claude Desktop session with its Claude Code running just before a switch.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Live {
    // Its card's file name in Claude Desktop's folder.
    pub(crate) card: String,
    cli_id: String,
    // Its process: the id, and when it started (FILETIME).
    process: (u32, u64),
    started: i64,
    // At work on an answer, or its agents are. Commands alone leave it "idle".
    busy: bool,
    // The switch: when it began, and when it was over (Claude Desktop is back).
    at: i64,
    pub(crate) over: i64,
}

/// `running`: whether this process, started at this time (FILETIME), still runs. A session
/// whose process was killed leaves its file behind.
pub(crate) fn live(claude_dir: &Path, at: i64, running: impl Fn(u32, u64) -> bool) -> Vec<Live> {
    let files = fs::read_dir(claude_dir.join("sessions")).into_iter().flatten().flatten();
    files.map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).filter_map(|p| one(&p, at, &running)).collect()
}

fn one(file: &Path, at: i64, running: &impl Fn(u32, u64) -> bool) -> Option<Live> {
    let v: Value = serde_json::from_str(&fs::read_to_string(file).ok()?).ok()?;
    let text = |k: &str| v[k].as_str();
    // "waiting": for an answer or a permission only a person can give.
    if text("entrypoint") != Some("claude-desktop") || text("status") == Some("waiting") {
        return None;
    }
    let process = (v["pid"].as_u64()? as u32, text("procStart")?.parse().ok()?);
    if !running(process.0, process.1) {
        return None;
    }
    Some(Live {
        card: format!("{}.json", text("hostSessionId")?),
        cli_id: text("sessionId").filter(|s| desktop::valid_account_id(s))?.into(),
        process,
        started: v["startedAt"].as_i64()?,
        busy: text("status") == Some("busy"),
        at,
        over: i64::MAX,
    })
}

/// The cards of those whose background work the switch ended and that have not gone on since.
/// One whose process still runs was not closed: the switch failed before that.
pub(crate) fn left(claude_dir: &Path, live: &[Live], running: impl Fn(u32, u64) -> bool) -> HashSet<String> {
    let folders: Vec<PathBuf> = fs::read_dir(claude_dir.join("projects")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    let was_left = |l: &&Live| {
        let name = format!("{}.jsonl", l.cli_id);
        folders.iter().map(|d| d.join(&name)).find(|p| p.is_file()).and_then(|p| tail(&p)).is_some_and(|r| work_ended(r, l))
    };
    live.iter().filter(|l| !running(l.process.0, l.process.1)).filter(was_left).map(|l| l.card.clone()).collect()
}

fn tail(p: &Path) -> Option<impl BufRead> {
    let mut f = fs::File::open(p).ok()?;
    let skip = f.metadata().ok()?.len().saturating_sub(TAIL);
    f.seek(SeekFrom::Start(skip)).ok()?;
    let mut r = BufReader::with_capacity(1 << 20, f.take(TAIL));
    if skip > 0 {
        r.read_until(b'\n', &mut vec![]).ok()?; // the rest of a line cut in two
    }
    Some(r)
}

// What every line is read for. The rest of it (up to some MB of text) is taken apart only
// where one of TELLS is in it.
#[derive(Deserialize)]
struct Head {
    #[serde(rename = "type", default)]
    kind: String,
    timestamp: Option<String>,
    // Only that it is one, as `Line` asks.
    #[allow(dead_code)]
    message: Option<Shape>,
}

#[derive(Deserialize)]
struct Shape {}

// A start (`started`) or an end (`ended`) of background work.
const TELLS: [&str; 6] = ["backgroundTaskId", "taskId", "agentId", "resumedAgentId", "task_id", "<task-notification>"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    #[serde(default)]
    tool_use_result: Value,
    #[serde(default)]
    content: Value,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: Value,
}

fn work_ended(mut r: impl BufRead, l: &Live) -> bool {
    let (mut commands, mut agents) = (HashSet::<String>::new(), HashSet::<String>::new());
    let mut buf = vec![];
    while { buf.clear(); r.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) } {
        let Ok(s) = std::str::from_utf8(&buf) else { continue };
        // Most of a record is none of these: not worth taking apart.
        if !["\"type\":\"assistant\"", "\"type\":\"user\"", "<task-notification>"].iter().any(|k| s.contains(k)) {
            continue;
        }
        let Ok(head) = serde_json::from_str::<Head>(s) else { continue };
        let Some(t) = head.timestamp.as_deref().and_then(parse_iso) else { continue };
        if t > l.over && matches!(head.kind.as_str(), "assistant" | "user") {
            return false; // it went on
        }
        if !TELLS.iter().any(|k| s.contains(k)) {
            continue;
        }
        let Ok(line) = serde_json::from_str::<Line>(s) else { continue };
        if t >= l.started {
            started(&line.tool_use_result, &mut commands, &mut agents);
        }
        let message = line.message.map(|m| m.content).unwrap_or_default();
        for text in [&line.content, &message].into_iter().filter_map(Value::as_str) {
            // Told when it ends. "killed" and "stopped" from the switch on: the switch did it.
            if ended(text).is_some_and(|how| t < l.at || matches!(how, "completed" | "failed")) {
                for id in tags(text, "task-id") {
                    commands.remove(id);
                    agents.remove(id);
                }
            }
        }
    }
    // An agent's end is not always told, so it takes a session at work as well.
    !commands.is_empty() || (l.busy && !agents.is_empty())
}

fn started(r: &Value, commands: &mut HashSet<String>, agents: &mut HashSet<String>) {
    let id = |k: &str| r[k].as_str().map(str::to_string);
    commands.extend(id("backgroundTaskId"));
    if r["timeoutMs"].is_number() {
        commands.extend(id("taskId")); // a Monitor
    }
    if r["isAsync"] == true {
        agents.extend(id("agentId"));
    }
    agents.extend(id("resumedAgentId"));
    if let Some(gone) = id("task_id") {
        commands.remove(&gone); // stopped by Claude
        agents.remove(&gone);
    }
}

// How it ended; None: it only reports something.
fn ended(text: &str) -> Option<&str> {
    if !text.contains("<task-notification>") {
        return None;
    }
    // A Monitor's time was up: the one end told without a status.
    tags(text, "status").next().or(text.contains("[Monitor expired").then_some("completed"))
}

fn tags<'a>(text: &'a str, tag: &str) -> impl Iterator<Item = &'a str> {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut rest = text;
    std::iter::from_fn(move || {
        let from = rest.find(&open)? + open.len();
        let to = from + rest[from..].find(&close)?;
        let found = &rest[from..to];
        rest = &rest[to..];
        Some(found)
    })
}

#[cfg(test)]
#[path = "left_running_tests.rs"]
mod tests;
