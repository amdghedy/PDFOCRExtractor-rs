use std::fs;
use std::path::{Path, PathBuf};

/// Case-insensitive wildcard match supporting '*' and '?'.
pub fn wildcard_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let s: Vec<char> = name.to_lowercase().chars().collect();

    let (mut pi, mut si) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;

    while si < s.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == s[si]) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = si;
            pi += 1;
        } else if let Some(st) = star {
            pi = st + 1;
            mark += 1;
            si = mark;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Collect matching files under root, sorted.
pub fn collect_files(
    root: &Path,
    prefix: &str,
    filter: &str,
    recursive: bool,
) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let prefix_lower = prefix.to_lowercase();
    let pattern = if filter.is_empty() {
        "*.pdf".to_string()
    } else if filter.contains('*') || filter.contains('?') {
        filter.to_string()
    } else {
        format!("*{filter}")
    };

    walk(root, &prefix_lower, &pattern, recursive, &mut out)?;
    out.sort();
    Ok(out)
}

fn walk(
    dir: &Path,
    prefix_lower: &str,
    pattern: &str,
    recursive: bool,
    out: &mut Vec<PathBuf>,
) -> std::io::Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if recursive {
                let _ = walk(&path, prefix_lower, pattern, recursive, out);
            }
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !prefix_lower.is_empty() && !name.to_lowercase().starts_with(prefix_lower) {
            continue;
        }
        if !wildcard_match(pattern, &name) {
            continue;
        }
        out.push(path);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::wildcard_match;

    #[test]
    fn wildcard_basics() {
        assert!(wildcard_match("*.pdf", "RFI-001.pdf"));
        assert!(wildcard_match("*.PDF", "rfi-001.pdf"));
        assert!(!wildcard_match("*.pdf", "rfi-001.docx"));
        assert!(wildcard_match("SYS-???.pdf", "SYS-123.pdf"));
        assert!(!wildcard_match("SYS-???.pdf", "SYS-12.pdf"));
        assert!(wildcard_match("*", "anything"));
    }
}
