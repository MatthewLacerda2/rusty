//! Display-side: the wall clock the call log reads never reaches the sim.
//! stored-format: `saved/logs/mcp-<n>.jsonl`, the rolling log of the tool calls `session-mcp` served

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use serde_json::{json, Map, Value};

use crate::frame_log::now_ms;
use crate::frame_log::shared::{append, Spec};
use crate::frame_log::LOGS_DIR;

const SPEC: Spec = Spec {
    prefix: "mcp",
    files: 3,
    per_file: 30 * 1024 * 1024,
};

/// How much of a call's text result a record keeps; `result_bytes` says what it was.
const RESULT_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug)]
pub enum Mode {
    Headless,
    Attach,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Headless => "headless",
            Mode::Attach => "attach",
        }
    }
}

/// A failed write is warned once and never fails the call.
pub struct CallLog {
    spec: Spec,
    mode: &'static str,
    dir: Option<PathBuf>,
    off: bool,
    warned: std::cell::Cell<bool>,
}

pub struct Started(Option<(u64, Instant)>);

impl CallLog {
    pub fn new(mode: Mode) -> Self {
        Self::with(SPEC, mode.name(), None)
    }

    pub fn off() -> Self {
        Self {
            off: true,
            ..Self::with(SPEC, "", None)
        }
    }

    pub(super) fn with(spec: Spec, mode: &'static str, dir: Option<PathBuf>) -> Self {
        Self {
            spec,
            mode,
            dir,
            off: false,
            warned: std::cell::Cell::new(false),
        }
    }

    pub fn begin(&self) -> Started {
        Started((!self.off).then(|| (now_ms(), Instant::now())))
    }

    pub fn finish(&self, started: Started, params: &Value, outcome: &Result<Value, (i64, String)>) {
        let Some((t, clock)) = started.0 else {
            return;
        };
        let ms = clock.elapsed().as_secs_f64() * 1000.0;
        let line = record(self.mode, t, ms, params, outcome).to_string();
        let dir = self.dir.clone().unwrap_or_else(logs_dir);
        if let Err(err) = append(&dir, &self.spec, &line) {
            if !self.warned.replace(true) {
                log::warn!("[McpLog] writing {}: {err}", dir.display());
            }
        }
    }
}

/// The open project's logs, else the user's cache.
fn logs_dir() -> PathBuf {
    let root = rusty_core::project::root();
    if rusty_core::project::is_project(&root) {
        return root.join(LOGS_DIR);
    }
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let home = std::env::var_os("HOME")?;
            Some(Path::new(&home).join(".cache"))
        })
        .unwrap_or_else(std::env::temp_dir);
    cache.join("rusty/logs")
}

/// One id per process, so two sessions writing a project's log tell apart.
fn session() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| format!("{}-{:x}", std::process::id(), now_ms()))
}

fn record(
    mode: &str,
    t: u64,
    ms: f64,
    params: &Value,
    outcome: &Result<Value, (i64, String)>,
) -> Value {
    let mut out = Map::new();
    out.insert("t".into(), json!(t));
    out.insert("ms".into(), json!((ms * 1000.0).round() / 1000.0));
    let tool = params.get("name").and_then(Value::as_str).unwrap_or("");
    out.insert("tool".into(), json!(tool));
    out.insert(
        "params".into(),
        params.get("arguments").cloned().unwrap_or(Value::Null),
    );
    match outcome {
        Err((_, message)) => {
            out.insert("ok".into(), json!(false));
            out.insert("error".into(), json!(message));
        }
        Ok(result) => {
            let text = content_text(result);
            let failed = result["isError"].as_bool().unwrap_or(false);
            out.insert("ok".into(), json!(!failed));
            if failed {
                out.insert("error".into(), json!(first_block(result)));
            }
            out.insert("result".into(), json!(truncated(&text)));
            out.insert("result_bytes".into(), json!(text.len()));
        }
    }
    out.insert("session".into(), json!(session()));
    out.insert("mode".into(), json!(mode));
    Value::Object(out)
}

fn first_block(result: &Value) -> String {
    let first = result["content"].get(0).filter(|b| b["type"] == "text");
    first
        .and_then(|b| b["text"].as_str())
        .unwrap_or("")
        .to_string()
}

/// The text blocks joined; any other block is named by its kind and size, never inlined.
fn content_text(result: &Value) -> String {
    let blocks = result["content"].as_array().map_or(&[][..], Vec::as_slice);
    let parts: Vec<String> = blocks
        .iter()
        .map(|block| match block["text"].as_str() {
            Some(text) if block["type"] == "text" => text.to_string(),
            _ => {
                let kind = block["type"].as_str().unwrap_or("unknown");
                let size = block["data"]
                    .as_str()
                    .map_or_else(|| block.to_string().len(), str::len);
                format!("[{kind}, {size} bytes]")
            }
        })
        .collect();
    parts.join("\n")
}

fn truncated(text: &str) -> &str {
    let mut end = text.len().min(RESULT_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
#[path = "call_log_tests.rs"]
mod tests;
