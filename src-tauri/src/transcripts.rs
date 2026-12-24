//! Read-only access to the Claude Code transcripts folder.

use memchr::memmem::Finder;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader},
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};
use tauri::ipc::Response;

#[derive(Serialize)]
pub struct Entry {
    path: String,
    size: u64,
    mtime: u64,
}

/// The part of a transcript line that the page needs. Everything else (prompts,
/// answers, tool output) stays out of the webview.
#[derive(Serialize, Deserialize)]
struct Line<'a> {
    #[serde(rename = "type", borrow)]
    kind: &'a RawValue,
    #[serde(borrow, skip_serializing_if = "Option::is_none")]
    timestamp: Option<&'a RawValue>,
    #[serde(borrow, skip_serializing_if = "Option::is_none")]
    cwd: Option<&'a RawValue>,
    #[serde(rename = "sessionId", borrow, skip_serializing_if = "Option::is_none")]
    session_id: Option<&'a RawValue>,
    #[serde(borrow, skip_serializing_if = "Option::is_none")]
    uuid: Option<&'a RawValue>,
    #[serde(borrow)]
    message: Message<'a>,
}

#[derive(Serialize, Deserialize)]
struct Message<'a> {
    #[serde(borrow, skip_serializing_if = "Option::is_none")]
    id: Option<&'a RawValue>,
    #[serde(borrow, skip_serializing_if = "Option::is_none")]
    model: Option<&'a RawValue>,
    #[serde(borrow, skip_serializing_if = "Option::is_none")]
    speed: Option<&'a RawValue>,
    #[serde(borrow)]
    usage: &'a RawValue,
}

fn projects_dir() -> Result<PathBuf, String> {
    let config = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|h| h.join(".claude")))
        .ok_or("home folder not found")?;
    Ok(config.join("projects"))
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<Entry>) -> io::Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let kind = item.file_type()?;
        let path = item.path();
        if kind.is_dir() {
            // one unreadable subfolder must not hide the others
            let _ = collect(root, &path, out);
        } else if kind.is_file() && path.extension().is_some_and(|e| e == "jsonl") {
            let Ok(meta) = item.metadata() else { continue };
            let Ok(rel) = path.strip_prefix(root) else { continue };
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis() as u64);
            out.push(Entry {
                path: rel.to_string_lossy().replace('\\', "/"),
                size: meta.len(),
                mtime,
            });
        }
    }
    Ok(())
}

/// Accepts only a relative path to a .jsonl file below `root`.
fn resolve(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel = Path::new(rel);
    let inside = rel.components().all(|c| matches!(c, Component::Normal(_)));
    if !inside || rel.extension().is_none_or(|e| e != "jsonl") {
        return Err("invalid path".into());
    }
    Ok(root.join(rel))
}

/// Newline-delimited JSON with one reduced record per assistant answer.
fn usage_lines(file: &Path) -> io::Result<Vec<u8>> {
    let mut reader = BufReader::with_capacity(1 << 18, File::open(file)?);
    let mut out = Vec::new();
    let mut buf = Vec::new();
    let assistant = Finder::new(br#""type":"assistant""#);
    let usage = Finder::new(br#""usage""#);
    loop {
        buf.clear();
        if reader.read_until(b'\n', &mut buf)? == 0 {
            return Ok(out);
        }
        if assistant.find(&buf).is_none() || usage.find(&buf).is_none() {
            continue;
        }
        // a half-written last line does not parse and is read on the next scan
        let Ok(line) = serde_json::from_slice::<Line>(&buf) else { continue };
        if line.kind.get() != r#""assistant""# {
            continue;
        }
        serde_json::to_writer(&mut out, &line)?;
        out.push(b'\n');
    }
}

#[tauri::command]
pub fn transcripts_dir() -> Result<String, String> {
    Ok(projects_dir()?.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn list_transcripts() -> Result<Vec<Entry>, String> {
    let root = projects_dir()?;
    let mut out = Vec::new();
    collect(&root, &root, &mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

#[tauri::command(async)]
pub fn read_usage(path: String) -> Result<Response, String> {
    let file = resolve(&projects_dir()?, &path)?;
    usage_lines(&file).map(Response::new).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_usage_fields_of_assistant_lines() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.jsonl");
        fs::write(
            &file,
            concat!(
                r#"{"type":"user","message":{"content":"about \"type\":\"assistant\" and \"usage\""}}"#, "\n",
                r#"{"type":"assistant","timestamp":"2026-10-01T10:00:00Z","cwd":"D:\\x","sessionId":"s","message":{"id":"m1","model":"claude-opus-5-6","content":[{"text":"secret"}],"usage":{"input_tokens":3,"output_tokens":7}}}"#, "\n",
                r#"{"type":"assistant","message":{"id":"m2","usage":{"inp"#
            ),
        )
        .unwrap();
        let out = String::from_utf8(usage_lines(&file).unwrap()).unwrap();
        assert_eq!(out.lines().count(), 1);
        assert!(!out.contains("secret"));
        let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!(v["message"]["usage"]["output_tokens"], 7);
        assert_eq!(v["cwd"], "D:\\x");
        assert!(out.contains(r#""type":"assistant""#));
    }

    #[test]
    fn lists_nested_jsonl_with_forward_slashes() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("p/s/subagents")).unwrap();
        fs::write(dir.path().join("p/s/subagents/x.jsonl"), "abc").unwrap();
        fs::write(dir.path().join("p/note.md"), "").unwrap();
        let mut out = Vec::new();
        collect(dir.path(), dir.path(), &mut out).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].path.as_str(), out[0].size), ("p/s/subagents/x.jsonl", 3));
    }

    #[test]
    fn rejects_paths_outside_the_folder() {
        let root = Path::new("root");
        for bad in ["../a.jsonl", "p/../../a.jsonl", "C:/a.jsonl", "/a.jsonl", "p/settings.json", ""] {
            assert!(resolve(root, bad).is_err(), "{bad}");
        }
        assert!(resolve(root, "p/a.jsonl").is_ok());
    }
}
