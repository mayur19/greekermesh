//! Every task ID mentioned anywhere in the repository must exist in
//! docs/TASKS.md.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("repo root")
}

fn ids_in(text: &str) -> BTreeSet<String> {
    let b = text.as_bytes();
    let mut out = BTreeSet::new();
    for i in 0..b.len().saturating_sub(5) {
        if &b[i..i + 3] == b"GM-" && b[i + 3..i + 6].iter().all(|c| c.is_ascii_digit()) {
            let next_is_digit = b.get(i + 6).is_some_and(|c| c.is_ascii_digit());
            let prev_is_word = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
            if !next_is_digit && !prev_is_word {
                out.insert(String::from_utf8_lossy(&b[i..i + 6]).into_owned());
            }
        }
    }
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if matches!(name, "target" | "data" | "node_modules" | ".git" | "build") {
            continue;
        }
        if p.is_dir() {
            walk(&p, out);
        } else if matches!(p.extension().and_then(|x| x.to_str()), Some("rs" | "py" | "ts" | "js" | "sh" | "json" | "md" | "html" | "cpp" | "h" | "txt" | "css")) {
            out.push(p);
        }
    }
}

#[test]
fn every_referenced_task_exists() {
    let root = repo();
    let tasks = std::fs::read_to_string(root.join("docs/TASKS.md")).expect("TASKS.md");
    let defined: BTreeSet<String> = tasks.lines().filter_map(|l| l.strip_prefix("| GM-")).map(|rest| format!("GM-{}", &rest[..3])).collect();
    assert!(defined.len() >= 150, "TASKS.md should list at least 150 tasks, found {}", defined.len());
    let mut files = Vec::new();
    walk(&root, &mut files);
    let mut missing = Vec::new();
    for f in files {
        if f.ends_with("docs/TASKS.md") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        for id in ids_in(&text) {
            if !defined.contains(&id) {
                missing.push(format!("{id} in {}", f.strip_prefix(&root).unwrap_or(&f).display()));
            }
        }
    }
    assert!(missing.is_empty(), "task IDs not in docs/TASKS.md:\n{}", missing.join("\n"));
}

#[test]
fn scanner_finds_ids() {
    let ids = ids_in("x GM-101, (GM-202) GM-3031 aGM-404");
    assert_eq!(ids.into_iter().collect::<Vec<_>>(), vec!["GM-101".to_string(), "GM-202".to_string()]);
}
