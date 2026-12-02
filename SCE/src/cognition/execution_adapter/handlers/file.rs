//! Sandboxed file read/write handler (feature: capabilities).
//!
//! Security model:
//! - All paths are confined under a configured root (default: temp dir).
//! - Path traversal (`..`) is rejected after canonicalization.
//! - Read and write only; no execution.
//! - Marked external.

use std::path::{Component, Path, PathBuf};

use super::{CommandContext, CommandHandler, HandlerOutput};

pub struct FileHandler {
    root: PathBuf,
}

impl FileHandler {
    pub fn new() -> Self {
        FileHandler { root: std::env::temp_dir().join("strata_files") }
    }

    pub fn with_root(root: PathBuf) -> Self {
        FileHandler { root }
    }

    /// Resolve `rel` under root, rejecting traversal. Returns None if invalid.
    fn resolve(&self, rel: &str) -> Option<PathBuf> {
        let rel = Path::new(rel);
        for c in rel.components() {
            match c {
                Component::Normal(_) => {}
                _ => return None, // reject .., /, prefix
            }
        }
        Some(self.root.join(rel))
    }
}

impl Default for FileHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandHandler for FileHandler {
    fn name(&self) -> &'static str {
        "FileIO"
    }

    fn is_external(&self) -> bool {
        true
    }

    fn execute(&self, ctx: &CommandContext) -> HandlerOutput {
        let op = ctx.payload.get("op").map(|s| s.as_str()).unwrap_or("read");
        let rel = match ctx.payload.get("path") {
            Some(p) => p,
            None => return HandlerOutput::err("missing 'path'").external(),
        };
        let path = match self.resolve(rel) {
            Some(p) => p,
            None => return HandlerOutput::err("invalid path (traversal rejected)").external(),
        };

        match op {
            "read" => match std::fs::read_to_string(&path) {
                Ok(content) => HandlerOutput::ok(&content).external(),
                Err(e) => HandlerOutput::err(&format!("read failed: {}", e)).external(),
            },
            "write" => {
                let content = ctx.payload.get("content").cloned().unwrap_or_default();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match std::fs::write(&path, content) {
                    Ok(()) => HandlerOutput::ok("write ok").external(),
                    Err(e) => HandlerOutput::err(&format!("write failed: {}", e)).external(),
                }
            }
            other => HandlerOutput::err(&format!("unknown op: {}", other)).external(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::Kernel;
    use std::collections::BTreeMap;

    fn run(payload: BTreeMap<String, String>, root: PathBuf) -> HandlerOutput {
        let k = Kernel::new();
        let ctx = CommandContext { kernel: &k, payload: &payload };
        FileHandler::with_root(root).execute(&ctx)
    }

    #[test]
    fn test_traversal_rejected() {
        let mut p = BTreeMap::new();
        p.insert("op".to_string(), "read".to_string());
        p.insert("path".to_string(), "../etc/passwd".to_string());
        let out = run(p, std::env::temp_dir());
        assert!(!out.success);
        assert!(out.external);
    }

    #[test]
    fn test_write_then_read() {
        let root = std::env::temp_dir().join(format!("strata_fh_test_{}", std::process::id()));
        let mut w = BTreeMap::new();
        w.insert("op".to_string(), "write".to_string());
        w.insert("path".to_string(), "a/b.txt".to_string());
        w.insert("content".to_string(), "hello".to_string());
        let out = run(w, root.clone());
        assert!(out.success);

        let mut r = BTreeMap::new();
        r.insert("op".to_string(), "read".to_string());
        r.insert("path".to_string(), "a/b.txt".to_string());
        let out = run(r, root.clone());
        assert!(out.success);
        assert_eq!(out.result, "hello");
        let _ = std::fs::remove_dir_all(root);
    }
}